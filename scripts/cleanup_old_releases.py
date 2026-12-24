#!/usr/bin/env python3
"""清理 GitHub / Gitee / AtomGit 上过旧的 Release，释放附件存储空间。

按语义化版本号（vX.Y.Z）排序，保留最近 N 个版本，其余旧版清理。
两种清理模式：
- assets（默认）：只删旧版附件，保留 Release 条目/说明/tag —— 推荐，
  配额占用几乎全在附件上，保留条目仍可看到历史版本说明。
- release：连 Release 一起删（附件随之删除），Release 列表更干净。
  GitHub / Gitee 的 DELETE Release 只删 Release 对象，不会删除 git tag。

AtomGit 的 OpenAPI 附件列表不返回 attach_file_id（删除附件需要该字段），
因此 AtomGit 无论哪种模式都按 release 模式删除整个 Release 来释放空间。

安全约束：
- 只处理 tag_name 匹配 vX.Y.Z 的 Release；其它 tag（手工建的、非版本命名的）一律跳过。
- 本次发版的 --current-tag 永不清理。
- 默认 dry-run 只列计划不写入；加 --apply 才真正删除。
- --best-effort 时单个版本删除失败只告警并继续，最后仍返回 0（用于 API 尚不稳定的平台）。
- 普通模式下任一删除失败立即退出并返回非 0，剩余目标留给下次运行。

端点口径与 upload_gitee_release.py / upload_atomgit_release.py 一致：
- GitHub:  https://api.github.com/repos/{owner}/{repo}/releases
- Gitee:   https://gitee.com/api/v5/repos/{owner}/{repo}/releases
- AtomGit: https://api.atomgit.com/api/v5/repos/{owner}/{repo}/releases

用法：
    # 先看计划（Gitee，默认）
    python3 scripts/cleanup_old_releases.py --platform gitee --owner xxx --repo xxx --current-tag v2.0.27
    # 真正清理，三平台均保留最近 3 个版本（含当前版本）
    python3 scripts/cleanup_old_releases.py --platform github --owner xxx --repo xxx \
        --current-tag v2.0.27 --keep 3 --apply --mode assets

环境变量（命令行优先，按平台自动回退）：
    GITHUB_TOKEN / GITHUB_OWNER / GITHUB_REPO
    GITEE_TOKEN / GITEE_OWNER / GITEE_REPO
    ATOMGIT_TOKEN / ATOMGIT_OWNER / ATOMGIT_REPO（兼容旧名 GITCODE_*）
"""
import argparse
import json
import os
import re
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

UA = "nas-app-release-cleanup/1.0"
RETRY_TIMES = 3

# v2.0.26 / 2.0.26 / v2.0.26-beta.1 都识别；beta 等后缀按 0 处理，排在正式版之前。
VERSION_RE = re.compile(r"^v?(\d+)\.(\d+)\.(\d+)(?:[-.].*)?$")

PLATFORM_ENV = {
    "github": ("GITHUB_TOKEN", "GITHUB_OWNER", "GITHUB_REPO"),
    "gitee": ("GITEE_TOKEN", "GITEE_OWNER", "GITEE_REPO"),
    "atomgit": ("ATOMGIT_TOKEN", "ATOMGIT_OWNER", "ATOMGIT_REPO"),
}
# 旧名兼容：--platform gitcode 等价于 atomgit（两平台账号/token/仓库数据完全互通）
PLATFORM_ENV["gitcode"] = PLATFORM_ENV["atomgit"]


class CleanupError(RuntimeError):
    def __init__(self, message, status=0):
        super().__init__(message)
        self.status = status


def log(msg):
    print("[%s] %s" % (time.strftime("%Y-%m-%d %H:%M:%S"), msg), flush=True)


def parse_version(tag):
    """返回可比较的版本元组；非语义化 tag 返回 None（不会被清理）。"""
    match = VERSION_RE.match((tag or "").strip())
    if not match:
        return None
    return (int(match.group(1)), int(match.group(2)), int(match.group(3)))


def _env(primary, fallback=""):
    return os.environ.get(primary, "") or (os.environ.get(fallback, "") if fallback else "")


def base_url(platform, owner, repo):
    o = urllib.parse.quote(owner, safe="")
    r = urllib.parse.quote(repo, safe="")
    if platform == "github":
        return "https://api.github.com/repos/%s/%s" % (o, r)
    if platform == "atomgit":
        return "https://api.atomgit.com/api/v5/repos/%s/%s" % (o, r)
    return "https://gitee.com/api/v5/repos/%s/%s" % (o, r)


def request(method, url, token, platform, payload=None):
    headers = {"User-Agent": UA, "Accept": "application/json"}
    if platform == "github":
        headers["Accept"] = "application/vnd.github+json"
        headers["X-GitHub-Api-Version"] = "2022-11-28"
        if token:
            headers["Authorization"] = "Bearer " + token
    elif platform == "atomgit":
        if token:
            headers["Authorization"] = "Bearer " + token
            headers["PRIVATE-TOKEN"] = token
            url += ("&" if "?" in url else "?") + "access_token=" + urllib.parse.quote(token, safe="")
    else:
        url += ("&" if "?" in url else "?") + "access_token=" + urllib.parse.quote(token, safe="")
    body = None
    if payload is not None:
        body = json.dumps(payload).encode("utf-8")
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            return resp.status, (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as exc:
        return exc.code, exc.read().decode("utf-8", errors="replace")
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        raise CleanupError("网络请求失败：%s" % exc, 0)


def with_retry(label, fn):
    last = None
    for attempt in range(1, RETRY_TIMES + 1):
        try:
            return fn()
        except CleanupError as exc:
            # 4xx 是鉴权/数据问题，重试无意义
            if 400 <= exc.status < 500:
                raise
            last = exc
        if attempt < RETRY_TIMES:
            wait = attempt * 2
            log("%s 失败（%d/%d），%ds 后重试：%s" % (label, attempt, RETRY_TIMES, wait, last))
            time.sleep(wait)
    raise last


def ok(status):
    return 200 <= status < 300


def list_releases(platform, owner, repo, token, max_pages=10):
    """分页拉取全部 Release（按语义版本排序由 plan 负责，与平台默认顺序无关）。"""
    base = base_url(platform, owner, repo)
    result = []
    for page in range(1, max_pages + 1):
        url = "%s/releases?per_page=100&page=%d" % (base, page)
        status, data = with_retry(
            "拉取 %s Release 列表（第 %d 页）" % (platform, page),
            lambda u=url: request("GET", u, token, platform),
        )
        if not ok(status) or not isinstance(data, list):
            raise CleanupError("拉取 Release 列表失败：HTTP %s %s" % (status, str(data)[:300]), status)
        result.extend(data)
        if len(data) < 100:
            break
    return result


def release_id_of(platform, owner, repo, release, token):
    """AtomGit 的 Release 列表可能不带 id，按 tag 回查详情补齐。"""
    rid = release.get("id")
    if rid:
        return rid
    if platform != "atomgit":
        return None
    tag = urllib.parse.quote(release.get("tag_name", ""), safe="")
    url = "%s/releases/tags/%s" % (base_url(platform, owner, repo), tag)
    status, data = with_retry(
        "查询 AtomGit Release 详情 %s" % release.get("tag_name"),
        lambda: request("GET", url, token, platform),
    )
    if ok(status) and isinstance(data, dict):
        return data.get("id")
    raise CleanupError("查询 Release 详情失败：HTTP %s %s" % (status, str(data)[:300]), status)


def list_assets(platform, owner, repo, release, token):
    base = base_url(platform, owner, repo)
    rid = release.get("id")
    if platform == "github":
        # GitHub 的 Release 列表自带 assets（含 id），无需再查一次
        assets = release.get("assets")
        if isinstance(assets, list) and assets and all(a.get("id") for a in assets):
            return assets
        url = "%s/releases/%s/assets?per_page=100" % (base, rid)
        status, data = with_retry(
            "查询 GitHub 附件列表", lambda: request("GET", url, token, platform)
        )
        if not ok(status) or not isinstance(data, list):
            raise CleanupError("查询附件列表失败：HTTP %s %s" % (status, str(data)[:300]), status)
        return data
    url = "%s/releases/%s/attach_files?per_page=100" % (base, rid)
    status, data = with_retry(
        "查询 Gitee 附件列表", lambda: request("GET", url, token, platform)
    )
    if not ok(status) or not isinstance(data, list):
        raise CleanupError("查询附件列表失败：HTTP %s %s" % (status, str(data)[:300]), status)
    return data


def delete_asset(platform, owner, repo, release, asset_id, token):
    base = base_url(platform, owner, repo)
    if platform == "github":
        url = "%s/releases/assets/%s" % (base, asset_id)
    else:
        url = "%s/releases/%s/attach_files/%s" % (base, release.get("id"), asset_id)
    status, data = with_retry(
        "删除附件 %s" % asset_id, lambda: request("DELETE", url, token, platform)
    )
    if not ok(status):
        raise CleanupError("删除附件失败：HTTP %s %s" % (status, str(data)[:300]), status)


def delete_release(platform, owner, repo, release, token):
    rid = release_id_of(platform, owner, repo, release, token)
    if not rid:
        raise CleanupError("Release %s 缺少 id，无法删除" % release.get("tag_name"))
    url = "%s/releases/%s" % (base_url(platform, owner, repo), rid)
    status, data = with_retry(
        "删除 Release %s" % release.get("tag_name"),
        lambda: request("DELETE", url, token, platform),
    )
    if not ok(status):
        raise CleanupError("删除 Release 失败：HTTP %s %s" % (status, str(data)[:300]), status)


def plan(releases, current_tag, keep):
    """返回 (保留列表, 待清理列表, 跳过的非版本 tag)。按版本号降序排列。"""
    versioned = []
    skipped = []
    for release in releases:
        tag = release.get("tag_name")
        version = parse_version(tag)
        if version is None:
            skipped.append(tag)
            continue
        versioned.append((version, release))
    versioned.sort(key=lambda item: item[0], reverse=True)

    keep_list = [r for _, r in versioned[:keep]]
    keep_tags = {r.get("tag_name") for r in keep_list}
    # 当前 tag 即使排序上落在保留区之外（例如手动补发旧版）也强制保留，
    # 并放进 keep_list 让日志如实反映实际保留范围。
    if current_tag and current_tag not in keep_tags:
        for _, release in versioned:
            if release.get("tag_name") == current_tag:
                keep_list.append(release)
                keep_tags.add(current_tag)
                break
    to_clean = [r for _, r in versioned if r.get("tag_name") not in keep_tags]
    return keep_list, to_clean, skipped


def cleanup_one(platform, owner, repo, release, token, mode, apply_changes):
    tag = release.get("tag_name")
    # AtomGit OpenAPI 的附件列表不提供 attach_file_id，只能通过删除 Release 释放空间。
    effective_mode = "release" if platform == "atomgit" else mode
    if effective_mode == "release":
        action = "删除 Release %s" % tag
        if not apply_changes:
            log("[dry-run] 计划：%s" % action)
            return
        delete_release(platform, owner, repo, release, token)
    else:
        if not apply_changes:
            log("[dry-run] 计划：删除 Release %s 的附件（保留条目）" % tag)
            return
        assets = list_assets(platform, owner, repo, release, token)
        for asset in assets:
            asset_id = asset.get("id")
            if asset_id:
                delete_asset(platform, owner, repo, release, asset_id, token)
        action = "删除 Release %s 的 %d 个附件（保留条目）" % (tag, len(assets))
    log("已清理：%s" % action)


def main():
    p = argparse.ArgumentParser(description="清理 GitHub / Gitee / AtomGit 上过旧的 Release（只处理 vX.Y.Z 版本）")
    p.add_argument("--platform", default=os.environ.get("CLEANUP_PLATFORM", "gitee"),
                   choices=sorted(PLATFORM_ENV), help="目标平台，默认 gitee（gitcode 为 atomgit 别名）")
    p.add_argument("--token", default="", help="平台访问令牌（按平台自动读取对应环境变量）")
    p.add_argument("--owner", default="", help="仓库所属用户/组织路径")
    p.add_argument("--repo", default="", help="仓库路径")
    p.add_argument("--current-tag", required=True, help="本次发版的 tag，永不清理")
    p.add_argument("--keep", type=int, default=3, help="保留最近几个版本（含当前版本），默认 3")
    p.add_argument("--mode", choices=("assets", "release"), default="assets",
                   help="assets=只删附件保留条目（默认，AtomGit 强制按 release）；release=删除整个 Release")
    p.add_argument("--apply", action="store_true", help="真正执行删除；不带此参数只打印计划")
    p.add_argument("--best-effort", action="store_true", help="单个版本删除失败只告警并继续，不使步骤失败")
    args = p.parse_args()

    platform = "atomgit" if args.platform == "gitcode" else args.platform
    token_env, owner_env, repo_env = PLATFORM_ENV[platform]
    token = args.token or _env(token_env, "GITCODE_TOKEN" if platform == "atomgit" else "")
    owner = args.owner or _env(owner_env, "GITCODE_OWNER" if platform == "atomgit" else "") \
        or os.environ.get("MIRROR_OWNER", "")
    repo = args.repo or _env(repo_env, "GITCODE_REPO" if platform == "atomgit" else "") \
        or os.environ.get("MIRROR_REPO", "")
    if not token or not owner or not repo:
        p.error("需要 token / owner / repo：命令行或 %s / %s / %s 环境变量" %
                (token_env, owner_env, repo_env))
    if args.keep < 1:
        p.error("--keep 必须 >= 1")

    try:
        releases = list_releases(platform, owner, repo, token)
        keep_list, to_clean, skipped = plan(releases, args.current_tag, args.keep)
        log("%s Release 总数 %d，保留 %d，待清理 %d，跳过非版本 tag %d 个" %
            (platform, len(releases), len(keep_list), len(to_clean), len(skipped)))
        log("保留：%s" % ", ".join(r.get("tag_name", "?") for r in keep_list))
        if skipped:
            log("跳过非版本 tag：%s" % ", ".join(str(t) for t in skipped))
        if not to_clean:
            log("没有需要清理的版本")
            return 0
        if not args.apply:
            log("dry-run 模式，未做任何改动。加 --apply 执行清理。")
        failed = 0
        for release in to_clean:
            try:
                cleanup_one(platform, owner, repo, release, token, args.mode, args.apply)
            except CleanupError as exc:
                failed += 1
                if args.best_effort:
                    log("[警告] 跳过 %s：%s" % (release.get("tag_name"), exc))
                else:
                    raise
        log("完成：%s %d 个旧版本（失败 %d 个）" %
            ("已清理" if args.apply else "计划清理", len(to_clean) - failed, failed))
        return 0
    except CleanupError as exc:
        log("失败：%s" % exc)
        return 1


if __name__ == "__main__":
    sys.exit(main())
