#!/usr/bin/env python3
"""从 Gitee / AtomGit Release 拉取更新文件到 c-nas.net 的 updates 目录。

部署在 c-nas.net 服务器上，由定时任务调用。只依赖 Python 3 标准库。
文件名沿用历史命名，实际已支持两个平台，用 --platform 切换。

前置：对应镜像平台上已有同步好的 Release（由 release.yml 产出）。
- Gitee：公开仓库可直接拉；私有仓库用 GITEE_TOKEN。
- AtomGit：公开仓库的元数据与附件均可匿名读取/下载（附件接口支持 Range）；
           只有私有仓库或匿名 API 被限流时才需要 ATOMGIT_TOKEN（个人访问令牌，read_api / read_repository）。

用法：
    # Gitee（默认）
    python3 sync_from_gitee.py --platform gitee --owner xxx --repo yyy --dest /var/www/c-nas.net/updates
    # AtomGit 公开仓库（gitcode 是兼容旧写法的别名，指向同一平台），同样无需 token
    python3 sync_from_gitee.py --platform atomgit --owner xxx --repo yyy --dest /var/www/c-nas.net/updates
    # 指定版本 / 只检查不写入
    python3 sync_from_gitee.py --platform atomgit --owner xxx --repo yyy --dest /path --tag v2.0.22 --dry-run

环境变量（命令行优先）：
    SYNC_PLATFORM=gitee|atomgit|gitcode
    GITEE_OWNER / GITEE_REPO / GITEE_TOKEN
    ATOMGIT_OWNER / ATOMGIT_REPO / ATOMGIT_TOKEN
    GITCODE_OWNER / GITCODE_REPO / GITCODE_TOKEN  # 旧名兼容，与 AtomGit 通用
    UPDATES_DIR
两平台的 owner/repo 也可统一用 MIRROR_OWNER / MIRROR_REPO（平台专属变量优先）。

推荐 crontab（每天 03:10，日志追加；路径按实际改）：
    10 3 * * * /usr/bin/python3 /opt/nas/sync_from_gitee.py --platform gitee --owner xxx --repo yyy --dest /var/www/c-nas.net/updates >> /opt/nas/sync_gitee.log 2>&1

流程：解析最新 tag → 下载 latest.json → 从其中解析出更新包文件名 →
下载到同目录临时子目录 → 用同名 .sha256 逐个校验 → 全部通过后 os.replace 落盘，
安装包先写、latest.json 最后写（避免新清单指向尚未落盘的包）。任一环节失败则整体退出，
不改动 updates 目录，下次定时任务重试。
"""
import argparse
import hashlib
import json
import os
import shutil
import sys
import tempfile
import time
import urllib.error
import urllib.parse
import urllib.request

UA = "nas-app-release-sync/2.0"

PLATFORMS = {
    "gitee": {
        "name": "gitee",
        "label": "Gitee",
        "api": "https://gitee.com/api/v5/repos",
        "owner_env": "GITEE_OWNER",
        "repo_env": "GITEE_REPO",
        "token_env": "GITEE_TOKEN",
        "token_required": False,
    },
    "atomgit": {
        "name": "atomgit",
        "label": "AtomGit",
        "api": "https://api.atomgit.com/api/v5/repos",
        "owner_env": "ATOMGIT_OWNER",
        "repo_env": "ATOMGIT_REPO",
        "token_env": "ATOMGIT_TOKEN",
        "token_required": False,
    },
}

# 旧名兼容：--platform gitcode 等价于 atomgit（两平台账号/token/仓库数据完全互通）
PLATFORMS["gitcode"] = dict(PLATFORMS["atomgit"], name="gitcode", label="GitCode(AtomGit)")


def env_value(primary, fallback=""):
    return os.environ.get(primary, "") or (os.environ.get(fallback, "") if fallback else "")


def log(msg):
    print("[%s] %s" % (time.strftime("%Y-%m-%d %H:%M:%S"), msg), flush=True)


def api_get(path, token, cfg):
    url = "%s/%s" % (cfg["api"], path)
    headers = {"User-Agent": UA, "Accept": "application/json"}
    if token:
        if cfg["name"] in ("atomgit", "gitcode"):
            headers["PRIVATE-TOKEN"] = token
        url += ("&" if "?" in url else "?") + "access_token=" + urllib.parse.quote(token)
    req = urllib.request.Request(url, headers=headers)
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))


def resolve_tag(owner, repo, tag, token, cfg):
    """Gitee 用 releases/latest；AtomGit 用 Release 列表取最新非预发布版。"""
    if tag:
        return tag
    if cfg["name"] == "gitee":
        data = api_get("%s/%s/releases/latest" % (owner, repo), token, cfg)
        name = data.get("tag_name")
    else:
        data = api_get("%s/%s/releases?direction=desc&per_page=100" % (owner, repo), token, cfg)
        if not isinstance(data, list):
            raise RuntimeError("AtomGit Release 列表返回格式异常：%s" % str(data)[:200])
        name = None
        for item in data:
            if not item.get("prerelease"):
                name = item.get("tag_name")
                break
        if not name and data:
            name = data[0].get("tag_name")
    if not name:
        raise RuntimeError("%s 没有可拉取的正式版 Release（缺少 tag_name）" % cfg["label"])
    return name


def asset_url(owner, repo, tag, filename, token, cfg):
    q_tag = urllib.parse.quote(tag, safe="")
    q_file = urllib.parse.quote(filename, safe="")
    if cfg["name"] == "gitee":
        # 公开仓库的静态直链；私有仓库才需要 access_token
        url = "%s/%s/%s/releases/download/%s/%s" % (
            "https://gitee.com", owner, repo, q_tag, q_file
        )
        if token:
            url += "?access_token=" + urllib.parse.quote(token)
        return url
    # AtomGit 附件走 API，公开仓库可匿名下载；私有仓库才需要带 token。
    url = "%s/%s/%s/releases/%s/attach_files/%s/download" % (
        cfg["api"], owner, repo, q_tag, q_file
    )
    if token:
        url += "?access_token=" + urllib.parse.quote(token)
    return url


def download(url, dest, timeout, retries):
    last = None
    for i in range(1, retries + 1):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "*/*"})
            with urllib.request.urlopen(req, timeout=timeout) as resp, open(dest, "wb") as out:
                shutil.copyfileobj(resp, out)
            return
        except Exception as exc:
            last = exc
            log("下载失败（%d/%d）：%s -> %s" % (i, retries, os.path.basename(dest), exc))
            if i < retries:
                time.sleep(2 * i)
    raise last


def sha256sum(path):
    h = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1024 * 1024), b""):
            h.update(block)
    return h.hexdigest().lower()


def required_names(doc):
    """从 latest.json 的 platforms/android 段的 url 解析出更新包文件名。"""
    names = set()
    groups = list((doc.get("platforms") or {}).values())
    groups += list(((doc.get("android") or {}).get("packages") or {}).values())
    for group in groups:
        url = group.get("url", "")
        if not url:
            continue
        name = os.path.basename(urllib.parse.unquote(urllib.parse.urlparse(url).path))
        if name:
            names.add(name)
    return names


def main():
    p = argparse.ArgumentParser(description="从 Gitee / AtomGit Release 拉取更新文件到 updates 目录")
    p.add_argument("--platform", default=os.environ.get("SYNC_PLATFORM", "gitee"),
                   choices=sorted(PLATFORMS), help="拉取源平台，默认 gitee（gitcode 为 atomgit 别名）")
    p.add_argument("--owner", default="", help="镜像平台的用户/组织路径")
    p.add_argument("--repo", default="", help="镜像平台的仓库路径")
    p.add_argument("--dest", default=os.environ.get("UPDATES_DIR", "updates"))
    p.add_argument("--tag", default="", help="指定版本 tag，默认拉最新正式版")
    p.add_argument("--token", default="", help="平台访问令牌（仅私有仓库或匿名 API 限流时需要）")
    p.add_argument("--timeout", type=int, default=600, help="单文件下载超时秒数")
    p.add_argument("--retries", type=int, default=3, help="下载重试次数")
    p.add_argument("--dry-run", action="store_true", help="只检查并列出结果，不写入 updates")
    args = p.parse_args()

    cfg = PLATFORMS[args.platform]
    # AtomGit 的三个环境变量未设时回退旧 GITCODE_* 名（token/账号通用）
    legacy = {
        "ATOMGIT_OWNER": "GITCODE_OWNER",
        "ATOMGIT_REPO": "GITCODE_REPO",
        "ATOMGIT_TOKEN": "GITCODE_TOKEN",
    }
    owner = args.owner or env_value(cfg["owner_env"], legacy.get(cfg["owner_env"], "")) or os.environ.get("MIRROR_OWNER", "")
    repo = args.repo or env_value(cfg["repo_env"], legacy.get(cfg["repo_env"], "")) or os.environ.get("MIRROR_REPO", "")
    token = args.token or env_value(cfg["token_env"], legacy.get(cfg["token_env"], ""))
    if not owner or not repo:
        p.error("必须提供 --owner 与 --repo（或 %s / %s 环境变量）" %
                (cfg["owner_env"], cfg["repo_env"]))
    if cfg["token_required"] and not token:
        p.error("%s 附件下载需要 token：请提供 --token 或 %s 环境变量" %
                (cfg["label"], cfg["token_env"]))

    work = None
    try:
        tag = resolve_tag(owner, repo, args.tag, token, cfg)
        log("源平台 %s，版本 tag：%s" % (cfg["label"], tag))

        dest = os.path.abspath(args.dest)
        os.makedirs(dest, exist_ok=True)
        # 临时目录建在 dest 内，保证最终 os.replace 是同一文件系统上的原子操作
        work = tempfile.mkdtemp(prefix=".sync-release-", dir=dest)

        def fetch(name):
            url = asset_url(owner, repo, tag, name, token, cfg)
            download(url, os.path.join(work, name), args.timeout, args.retries)

        fetch("latest.json")
        with open(os.path.join(work, "latest.json"), "r", encoding="utf-8") as f:
            doc = json.load(f)
        log("latest.json 版本：%s" % doc.get("version", "?"))

        names = required_names(doc)
        names.add("latest.json")
        if len(names) == 1:
            raise RuntimeError("latest.json 里没有更新包，检查 platforms / android 段")
        log("需要 %d 个文件" % len(names))

        for name in sorted(names - {"latest.json"}):
            fetch(name)
            log("已下载 %s" % name)

        # 校验文件与签名：有则下、无则跳过（.sig 只是归档用，签名已内嵌在 latest.json）
        extras = set()
        for name in names - {"latest.json"}:
            extras.add(name + ".sha256")
            extras.add(name + ".sig")
        present = set()
        for name in sorted(extras):
            try:
                fetch(name)
                present.add(name)
            except urllib.error.HTTPError as exc:
                if exc.code == 404:
                    log("跳过可选文件 %s（%s 上不存在）" % (name, cfg["label"]))
                else:
                    raise

        for name in sorted(names - {"latest.json"}):
            sidecar = name + ".sha256"
            if sidecar in present:
                with open(os.path.join(work, sidecar), "r", encoding="utf-8") as f:
                    want = f.read().split()[0].strip().lower()
                got = sha256sum(os.path.join(work, name))
                if got != want:
                    raise RuntimeError("%s 校验失败：期望 %s，实际 %s" % (name, want, got))
                log("校验通过 %s" % name)
            else:
                log("警告：%s 没有 .sha256，跳过校验" % name)

        if args.dry_run:
            log("dry-run：以下文件将写入 %s" % dest)
            for name in sorted(names):
                log("  %s" % name)
            return 0

        # 落盘：包 / 校验 / 签名先写，latest.json 最后写
        for name in sorted(names - {"latest.json"}):
            os.replace(os.path.join(work, name), os.path.join(dest, name))
            log("更新 %s" % name)
        for name in sorted(present):
            os.replace(os.path.join(work, name), os.path.join(dest, name))
            log("更新 %s" % name)
        os.replace(os.path.join(work, "latest.json"), os.path.join(dest, "latest.json"))
        log("更新 latest.json（最后写入）")
        log("完成：%s（源：%s）" % (dest, cfg["label"]))
        return 0
    except Exception as exc:
        log("失败：%s" % exc)
        return 1
    finally:
        if work and os.path.isdir(work):
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
