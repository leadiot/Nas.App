#!/usr/bin/env python3
"""清理 Gitee / AtomGit / GitHub 上过旧的 Release，释放附件空间。

按语义化版本号（vX.Y.Z）排序，保留最近 N 个版本，其余旧版清理。
两种清理模式：
- assets（默认）：只删旧版附件，保留 Release 条目/说明/tag —— 配额占用几乎全在附件上；
- release：连 Release 一起删（附件随之删除），列表更干净。

安全约束：
- 只处理 tag_name 匹配 vX.Y.Z 的 Release；其它 tag（手工建的、非版本命名的）一律跳过。
- 本次发版的 --current-tag 永不清理。
- 默认 dry-run 只列计划不写入；加 --apply 才真正删除。
- 任一删除失败立即退出并返回非 0，剩余目标留给下次运行；--best-effort 则仅告警并返回 0。

平台差异：
- Gitee：v5 API，access_token 走 query/form，附件端点 /attach_files；
- GitHub：REST API，Bearer token，附件端点 /assets；
- AtomGit：v5 API 只有查询与更新 Release，未提供删除 Release/附件端点，
  因此 --apply 时如实提示并跳过，不阻断发版（workflow 用 --best-effort 调用）。

用法：
    python3 scripts/cleanup_old_releases.py --platform gitee --owner xxx --repo xxx --current-tag v2.0.27
    python3 scripts/cleanup_old_releases.py --platform github --owner xxx --repo xxx --current-tag v2.0.27 \
        --keep 3 --apply --mode assets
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

# v2.0.26 / 2.0.26 / v2.0.26-beta.1 都识别；beta 等后缀按 0 处理，排在正式版之前。
VERSION_RE = re.compile(r"^v?(\d+)\.(\d+)\.(\d+)(?:[-.].*)?$")
UA = "nas-app-release-cleanup/1.0"
RETRY_TIMES = 3


class CleanupError(RuntimeError):
    def __init__(self, message, status=0, body=""):
        super().__init__(message)
        self.status = status
        self.body = body


def log(msg):
    print("[%s] %s" % (time.strftime("%Y-%m-%d %H:%M:%S"), msg), flush=True)


def with_retry(label, fn):
    last = None
    for attempt in range(1, RETRY_TIMES + 1):
        try:
            return fn()
        except CleanupError as exc:
            # 4xx 是配置/权限/数据问题，重试无意义
            if 400 <= exc.status < 500:
                raise
            last = exc
        except (urllib.error.URLError, TimeoutError, OSError) as exc:
            last = CleanupError("网络错误：%s" % exc, 0)
        if attempt < RETRY_TIMES:
            wait = min(attempt * 3, 15)
            log("%s 失败（%d/%d），%ds 后重试：%s" % (label, attempt, RETRY_TIMES, wait, last))
            time.sleep(wait)
    raise last


def _http_json(method, url, token, headers, payload=None):
    body = None
    if payload is not None:
        body = json.dumps(payload).encode("utf-8")
        headers = dict(headers, **{"Content-Type": "application/json"})
    req = urllib.request.Request(url, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            return resp.status, (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as exc:
        return exc.code, exc.read().decode("utf-8", errors="replace")
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        raise CleanupError("网络请求失败：%s" % exc, 0)


class Backend(object):
    """各平台 API 适配器；统一 Release / 附件的查询与删除接口。"""
    name = ""
    api_base = ""
    supports_delete = True
    query_token = False  # Gitee v5 要求 access_token 走 query/form

    def request(self, method, url, token, payload=None):
        raise NotImplementedError

    def repo_url(self, owner, repo):
        return "%s/repos/%s/%s" % (
            self.api_base,
            urllib.parse.quote(owner, safe=""),
            urllib.parse.quote(repo, safe=""),
        )

    def list_releases(self, owner, repo, token, max_pages=10):
        result = []
        for page in range(1, max_pages + 1):
            url = "%s/releases?per_page=100&page=%d" % (self.repo_url(owner, repo), page)
            status, data = with_retry(
                "[%s] 拉取 Release 列表（第 %d 页）" % (self.name, page),
                lambda u=url: self.request("GET", u, token),
            )
            if not (200 <= status < 300) or not isinstance(data, list):
                raise CleanupError("拉取 Release 列表失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))
            result.extend(data)
            if len(data) < 100:
                break
        return result

    def list_assets(self, owner, repo, release, token):
        return []

    def delete_asset(self, owner, repo, release, asset, token):
        raise NotImplementedError

    def delete_release(self, owner, repo, release, token):
        raise NotImplementedError


class GiteeBackend(Backend):
    name = "gitee"
    api_base = "https://gitee.com/api/v5"
    query_token = True

    def request(self, method, url, token, payload=None):
        headers = {"User-Agent": UA, "Accept": "application/json"}
        body = None
        if payload is not None:
            values = dict(payload)
            values.setdefault("access_token", token)
            body = urllib.parse.urlencode(values).encode("utf-8")
            headers["Content-Type"] = "application/x-www-form-urlencoded"
        sep = "&" if "?" in url else "?"
        url = "%s%saccess_token=%s" % (url, sep, urllib.parse.quote(token, safe=""))
        return _http_json(method, url, token, headers, body)

    def list_assets(self, owner, repo, release, token):
        url = "%s/releases/%s/attach_files?per_page=100" % (
            self.repo_url(owner, repo), release.get("id")
        )
        status, data = with_retry(
            "[gitee] 查询附件列表", lambda: self.request("GET", url, token)
        )
        if not (200 <= status < 300) or not isinstance(data, list):
            raise CleanupError("查询附件列表失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))
        return data

    def delete_asset(self, owner, repo, release, asset, token):
        url = "%s/releases/%s/attach_files/%s" % (
            self.repo_url(owner, repo), release.get("id"), asset.get("id")
        )
        status, data = with_retry(
            "[gitee] 删除附件 %s" % asset.get("name"),
            lambda: self.request("DELETE", url, token),
        )
        if not (200 <= status < 300):
            raise CleanupError("删除附件失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))

    def delete_release(self, owner, repo, release, token):
        url = "%s/releases/%s" % (self.repo_url(owner, repo), release.get("id"))
        status, data = with_retry(
            "[gitee] 删除 Release %s" % release.get("tag_name"),
            lambda: self.request("DELETE", url, token),
        )
        if not (200 <= status < 300):
            raise CleanupError("删除 Release 失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))


class AtomGitBackend(Backend):
    name = "atomgit"
    api_base = "https://api.atomgit.com/api/v5"
    # 官方 API 仅提供 GET/PATCH Release，没有删除端点
    supports_delete = False

    def request(self, method, url, token, payload=None):
        headers = {
            "User-Agent": UA,
            "Accept": "application/json",
            "Authorization": "Bearer " + token,
            "PRIVATE-TOKEN": token,
        }
        return _http_json(method, url, token, headers, payload)


class GitHubBackend(Backend):
    name = "github"
    api_base = "https://api.github.com"

    def request(self, method, url, token, payload=None):
        headers = {
            "User-Agent": UA,
            "Accept": "application/vnd.github+json",
            "Authorization": "Bearer " + token,
            "X-GitHub-Api-Version": "2022-11-28",
        }
        return _http_json(method, url, token, headers, payload)

    def list_assets(self, owner, repo, release, token):
        url = "%s/releases/%s/assets?per_page=100" % (
            self.repo_url(owner, repo), release.get("id")
        )
        status, data = with_retry(
            "[github] 查询附件列表", lambda: self.request("GET", url, token)
        )
        if not (200 <= status < 300) or not isinstance(data, list):
            raise CleanupError("查询附件列表失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))
        return data

    def delete_asset(self, owner, repo, release, asset, token):
        url = "%s/releases/%s/assets/%s" % (
            self.repo_url(owner, repo), release.get("id"), asset.get("id")
        )
        status, data = with_retry(
            "[github] 删除附件 %s" % asset.get("name"),
            lambda: self.request("DELETE", url, token),
        )
        if not (200 <= status < 300):
            raise CleanupError("删除附件失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))

    def delete_release(self, owner, repo, release, token):
        url = "%s/releases/%s" % (self.repo_url(owner, repo), release.get("id"))
        status, data = with_retry(
            "[github] 删除 Release %s" % release.get("tag_name"),
            lambda: self.request("DELETE", url, token),
        )
        if not (200 <= status < 300):
            raise CleanupError("删除 Release 失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))


BACKENDS = {
    "gitee": GiteeBackend(),
    "atomgit": AtomGitBackend(),
    "github": GitHubBackend(),
}
# 平台对应的环境变量（按顺序回退，命令行参数优先）
TOKEN_ENV = {
    "gitee": ("GITEE_TOKEN",),
    "atomgit": ("ATOMGIT_TOKEN", "GITCODE_TOKEN"),
    "github": ("GITHUB_TOKEN",),
}
OWNER_ENV = {
    "gitee": ("GITEE_OWNER",),
    "atomgit": ("ATOMGIT_OWNER", "GITCODE_OWNER"),
    "github": (),
}
REPO_ENV = {
    "gitee": ("GITEE_REPO",),
    "atomgit": ("ATOMGIT_REPO", "GITCODE_REPO"),
    "github": (),
}


def first_env(names):
    for name in names:
        if os.environ.get(name):
            return os.environ[name]
    return ""


def parse_version(tag):
    """返回可比较的版本元组；非语义化 tag 返回 None（不会被清理）。"""
    match = VERSION_RE.match((tag or "").strip())
    if not match:
        return None
    return (int(match.group(1)), int(match.group(2)), int(match.group(3)))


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


def cleanup_one(backend, owner, repo, release, token, mode, apply_changes):
    tag = release.get("tag_name")
    assets = backend.list_assets(owner, repo, release, token)
    action = "删除 Release %s（含 %d 个附件）" % (tag, len(assets)) \
        if mode == "release" else "删除 Release %s 的 %d 个附件（保留条目）" % (tag, len(assets))
    if not apply_changes:
        log("[dry-run] 计划：%s" % action)
        return
    if mode == "release":
        backend.delete_release(owner, repo, release, token)
    else:
        for asset in assets:
            if asset.get("id"):
                backend.delete_asset(owner, repo, release, asset, token)
    log("已清理：%s" % action)


def main():
    p = argparse.ArgumentParser(description="清理 Gitee / AtomGit / GitHub 上过旧的 Release（只处理 vX.Y.Z 版本）")
    p.add_argument("--platform", choices=tuple(BACKENDS), default="gitee",
                   help="目标平台，默认 gitee（兼容旧调用）")
    p.add_argument("--token", default="")
    p.add_argument("--owner", default="")
    p.add_argument("--repo", default="")
    p.add_argument("--current-tag", required=True, help="本次发版的 tag，永不清理")
    p.add_argument("--keep", type=int, default=3, help="保留最近几个版本（含当前版本），默认 3")
    p.add_argument("--mode", choices=("assets", "release"), default="assets",
                   help="assets=只删附件保留条目（默认）；release=删除整个 Release")
    p.add_argument("--apply", action="store_true", help="真正执行删除；不带此参数只打印计划")
    p.add_argument("--best-effort", action="store_true",
                   help="失败时只输出 warning 并返回 0，不阻断整个发布流程")
    args = p.parse_args()

    backend = BACKENDS[args.platform]
    token = args.token or first_env(TOKEN_ENV[args.platform])
    owner = args.owner or first_env(OWNER_ENV[args.platform])
    repo = args.repo or first_env(REPO_ENV[args.platform])
    if args.platform == "github" and not (owner and repo):
        # GitHub Actions 默认提供 GITHUB_REPOSITORY=owner/repo
        gh_repo = os.environ.get("GITHUB_REPOSITORY", "")
        if "/" in gh_repo:
            owner = owner or gh_repo.split("/", 1)[0]
            repo = repo or gh_repo.split("/", 1)[1]
    if not token or not owner or not repo:
        p.error("需要 token / owner / repo：命令行或 %s 环境变量" %
                " / ".join(TOKEN_ENV[args.platform]))
    if args.keep < 1:
        p.error("--keep 必须 >= 1")

    if not backend.supports_delete:
        log("%s 开放 API 未提供删除 Release / 附件的端点，跳过清理（不影响发布产物）" % args.platform)
        return 0

    try:
        releases = backend.list_releases(owner, repo, token)
        keep_list, to_clean, skipped = plan(releases, args.current_tag, args.keep)
        log("[%s] Release 总数 %d，保留 %d，待清理 %d，跳过非版本 tag %d 个" %
            (args.platform, len(releases), len(keep_list), len(to_clean), len(skipped)))
        log("保留：%s" % ", ".join(r.get("tag_name", "?") for r in keep_list))
        if skipped:
            log("跳过非版本 tag：%s" % ", ".join(str(t) for t in skipped))
        if not to_clean:
            log("没有需要清理的版本")
            return 0
        if not args.apply:
            log("dry-run 模式，未做任何改动。加 --apply 执行清理。")
        for release in to_clean:
            cleanup_one(backend, owner, repo, release, token, args.mode, args.apply)
        log("完成：%s %d 个旧版本" % ("已清理" if args.apply else "计划清理", len(to_clean)))
        return 0
    except (CleanupError, OSError) as exc:
        log("失败：%s" % exc)
        if args.best_effort:
            print("::warning::%s 旧版清理失败，发布产物未受影响：%s" % (args.platform, exc), flush=True)
            return 0
        return 1


if __name__ == "__main__":
    sys.exit(main())
