#!/usr/bin/env python3
"""从 Gitee Release 拉取更新文件到 c-nas.net 的 updates 目录。

部署在 c-nas.net 服务器上，由定时任务调用。只依赖 Python 3 标准库。

前置：Gitee 上已有同步好的 Release（由 release.yml 的 sync-release-gitee 步骤产出），
仓库为公开；私有仓库可用 GITEE_TOKEN 环境变量。

用法：
    python3 sync_from_gitee.py --owner <gitee用户> --repo <gitee仓库> --dest /var/www/c-nas.net/updates
    python3 sync_from_gitee.py --owner xxx --repo yyy --dest /path --tag v2.0.22 --dry-run

也可用环境变量提供：GITEE_OWNER / GITEE_REPO / UPDATES_DIR / GITEE_TOKEN（命令行优先）。

推荐 crontab（每天 03:10，日志追加；路径按实际改）：
    10 3 * * * /usr/bin/python3 /opt/nas/sync_from_gitee.py --owner xxx --repo yyy --dest /var/www/c-nas.net/updates >> /opt/nas/sync_gitee.log 2>&1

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

API_ROOT = "https://gitee.com/api/v5/repos"
DL_ROOT = "https://gitee.com"
UA = "nas-app-release-sync/1.0"


def log(msg):
    print("[%s] %s" % (time.strftime("%Y-%m-%d %H:%M:%S"), msg), flush=True)


def api_get(path, token):
    url = "%s/%s" % (API_ROOT, path)
    if token:
        url += "?access_token=" + urllib.parse.quote(token)
    req = urllib.request.Request(url, headers={"User-Agent": UA, "Accept": "application/json"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return json.loads(resp.read().decode("utf-8"))


def resolve_tag(owner, repo, tag, token):
    if tag:
        return tag
    data = api_get("%s/%s/releases/latest" % (owner, repo), token)
    name = data.get("tag_name")
    if not name:
        raise RuntimeError("Gitee 最新 Release 没有 tag_name，请确认仓库已有正式版")
    return name


def release_url(owner, repo, tag, filename, token):
    path = "/%s/%s/releases/download/%s/%s" % (
        owner,
        repo,
        urllib.parse.quote(tag, safe=""),
        urllib.parse.quote(filename, safe=""),
    )
    url = DL_ROOT + path
    if token:
        url += "?access_token=" + urllib.parse.quote(token)
    return url


def download(url, dest, timeout, retries):
    last = None
    for i in range(1, retries + 1):
        try:
            req = urllib.request.Request(url, headers={"User-Agent": UA})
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
    p = argparse.ArgumentParser(description="从 Gitee Release 拉取更新文件到 updates 目录")
    p.add_argument("--owner", default=os.environ.get("GITEE_OWNER", ""))
    p.add_argument("--repo", default=os.environ.get("GITEE_REPO", ""))
    p.add_argument("--dest", default=os.environ.get("UPDATES_DIR", "updates"))
    p.add_argument("--tag", default="", help="指定版本 tag，默认拉最新正式版")
    p.add_argument("--token", default=os.environ.get("GITEE_TOKEN", ""))
    p.add_argument("--timeout", type=int, default=600, help="单文件下载超时秒数")
    p.add_argument("--retries", type=int, default=3, help="下载重试次数")
    p.add_argument("--dry-run", action="store_true", help="只检查并列出结果，不写入 updates")
    args = p.parse_args()

    if not args.owner or not args.repo:
        p.error("必须提供 --owner 与 --repo（或 GITEE_OWNER / GITEE_REPO 环境变量）")

    work = None
    try:
        tag = resolve_tag(args.owner, args.repo, args.tag, args.token)
        log("版本 tag：%s" % tag)

        dest = os.path.abspath(args.dest)
        os.makedirs(dest, exist_ok=True)
        # 临时目录建在 dest 内，保证最终 os.replace 是同一文件系统上的原子操作
        work = tempfile.mkdtemp(prefix=".sync-gitee-", dir=dest)

        def fetch(name):
            url = release_url(args.owner, args.repo, tag, name, args.token)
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
                    log("跳过可选文件 %s（Gitee 上不存在）" % name)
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
        log("完成：%s" % dest)
        return 0
    except Exception as exc:
        log("失败：%s" % exc)
        return 1
    finally:
        if work and os.path.isdir(work):
            shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
