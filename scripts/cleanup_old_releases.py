#!/usr/bin/env python3
"""清理 Gitee 上过旧的 Release，释放社区版 1GB 附件配额。

按语义化版本号（vX.Y.Z）排序，保留最近 N 个版本，其余旧版清理。
两种清理模式：
- assets（默认）：只删旧版附件，保留 Release 条目/说明/tag —— 推荐，
  配额占用几乎全在附件上，保留条目仍可看到历史版本说明。
- release：连 Release 一起删（附件随之删除），Gitee 列表更干净。

安全约束：
- 只处理 tag_name 匹配 vX.Y.Z 的 Release；其它 tag（手工建的、非版本命名的）一律跳过。
- 本次发版的 --current-tag 永不清理。
- 默认 dry-run 只列计划不写入；加 --apply 才真正删除。
- 任一删除失败立即退出并返回非 0，剩余目标留给下次运行。

Gitee API（与 upload_gitee_release.py 共用同一套请求实现）：
- GET    /repos/{owner}/{repo}/releases?per_page=100&page=N
- GET    /repos/{owner}/{repo}/releases/{id}/attach_files?per_page=100
- DELETE /repos/{owner}/{repo}/releases/{id}/attach_files/{asset_id}
- DELETE /repos/{owner}/{repo}/releases/{id}

用法：
    # 先看计划
    python3 scripts/cleanup_old_releases.py --owner xxx --repo xxx --current-tag v2.0.27
    # 真正清理，保留最近 3 个版本（含当前版本）
    python3 scripts/cleanup_old_releases.py --owner xxx --repo xxx --current-tag v2.0.27 \
        --keep 3 --apply --mode assets

环境变量（命令行优先）：GITEE_TOKEN / GITEE_OWNER / GITEE_REPO
"""
import argparse
import os
import re
import sys

from upload_gitee_release import (
    UploadError, api_request, delete_asset, list_assets, log, repo_url, with_retry,
)

# v2.0.26 / 2.0.26 / v2.0.26-beta.1 都识别；beta 等后缀按 0 处理，排在正式版之前。
VERSION_RE = re.compile(r"^v?(\d+)\.(\d+)\.(\d+)(?:[-.].*)?$")


def parse_version(tag):
    """返回可比较的版本元组；非语义化 tag 返回 None（不会被清理）。"""
    match = VERSION_RE.match((tag or "").strip())
    if not match:
        return None
    return (int(match.group(1)), int(match.group(2)), int(match.group(3)))


def list_releases(owner, repo, token, max_pages=10):
    """分页拉取全部 Release，按创建时间倒序（Gitee 默认）。"""
    result = []
    for page in range(1, max_pages + 1):
        url = "%s/releases?per_page=100&page=%d" % (repo_url(owner, repo), page)
        status, data = with_retry(
            "拉取 Release 列表（第 %d 页）" % page,
            lambda u=url: api_request("GET", u, token),
        )
        if not (200 <= status < 300) or not isinstance(data, list):
            raise UploadError("拉取 Release 列表失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))
        result.extend(data)
        if len(data) < 100:
            break
    return result


def delete_release(owner, repo, release_id, token):
    url = "%s/releases/%s" % (repo_url(owner, repo), release_id)
    status, data = with_retry(
        "删除 Release", lambda: api_request("DELETE", url, token)
    )
    if not (200 <= status < 300):
        raise UploadError("删除 Release 失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))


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


def cleanup_one(owner, repo, release, token, mode, apply_changes):
    tag = release.get("tag_name")
    release_id = release.get("id")
    assets = list_assets(owner, repo, release_id, token)
    action = "删除 Release %s（含 %d 个附件）" % (tag, len(assets)) \
        if mode == "release" else "删除 Release %s 的 %d 个附件（保留条目）" % (tag, len(assets))
    if not apply_changes:
        log("[dry-run] 计划：%s" % action)
        return
    if mode == "release":
        delete_release(owner, repo, release_id, token)
    else:
        for asset in assets:
            asset_id = asset.get("id")
            if asset_id:
                delete_asset(owner, repo, release_id, asset_id, token)
    log("已清理：%s" % action)


def main():
    p = argparse.ArgumentParser(description="清理 Gitee 上过旧的 Release（只处理 vX.Y.Z 版本）")
    p.add_argument("--token", default=os.environ.get("GITEE_TOKEN", ""))
    p.add_argument("--owner", default=os.environ.get("GITEE_OWNER", ""))
    p.add_argument("--repo", default=os.environ.get("GITEE_REPO", ""))
    p.add_argument("--current-tag", required=True, help="本次发版的 tag，永不清理")
    p.add_argument("--keep", type=int, default=3, help="保留最近几个版本（含当前版本），默认 3")
    p.add_argument("--mode", choices=("assets", "release"), default="assets",
                   help="assets=只删附件保留条目（默认）；release=删除整个 Release")
    p.add_argument("--apply", action="store_true", help="真正执行删除；不带此参数只打印计划")
    args = p.parse_args()

    if not args.token or not args.owner or not args.repo:
        p.error("需要 token / owner / repo：命令行或 GITEE_TOKEN / GITEE_OWNER / GITEE_REPO 环境变量")
    if args.keep < 1:
        p.error("--keep 必须 >= 1")

    try:
        releases = list_releases(args.owner, args.repo, args.token)
        keep_list, to_clean, skipped = plan(releases, args.current_tag, args.keep)
        log("Release 总数 %d，保留 %d，待清理 %d，跳过非版本 tag %d 个" %
            (len(releases), len(keep_list), len(to_clean), len(skipped)))
        log("保留：%s" % ", ".join(r.get("tag_name", "?") for r in keep_list))
        if skipped:
            log("跳过非版本 tag：%s" % ", ".join(str(t) for t in skipped))
        if not to_clean:
            log("没有需要清理的版本")
            return 0
        if not args.apply:
            log("dry-run 模式，未做任何改动。加 --apply 执行清理。")
        for release in to_clean:
            cleanup_one(args.owner, args.repo, release, args.token, args.mode, args.apply)
        log("完成：%s %d 个旧版本" % ("已清理" if args.apply else "计划清理", len(to_clean)))
        return 0
    except UploadError as exc:
        log("失败：%s" % exc)
        return 1


if __name__ == "__main__":
    sys.exit(main())
