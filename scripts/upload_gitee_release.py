#!/usr/bin/env python3
"""把本地产物上传到 Gitee Release（只处理当前 tag，不遍历历史版本）。

用 Python 3 标准库实现，替代 trustedinster/sync-release-gitee：那个 Action 会把
GitHub 上的所有历史 Release 及其附件全量同步到 Gitee，既慢又很快吃满 1GB 配额。
本脚本只上传本次构建产出的文件，行为与 upload_atomgit_release.py 一致。

流程：按 tag 查 Release（404 则创建）→ 查已有附件（同名先删，Gitee 不覆盖）→
multipart 上传文件。

Gitee API 要点：
- 创建 Release：POST /api/v5/repos/{owner}/{repo}/releases（201 成功）
- 按 tag 查：GET /api/v5/repos/{owner}/{repo}/releases/tags/{tag}（404 表示不存在）
- 查附件：GET /api/v5/repos/{owner}/{repo}/releases/{id}/attach_files
- 上传附件：POST /api/v5/repos/{owner}/{repo}/releases/{id}/attach_files
  multipart 字段 file + access_token（201 成功）
- 删除附件：DELETE /api/v5/repos/{owner}/{repo}/releases/{id}/attach_files/{asset_id}
- 限额：单附件 <= 100MB，单仓库附件总量 1GB（社区版）

用法（在 release.yml 的 publish job 中调用）：
    python3 scripts/upload_gitee_release.py \
        --token "$GITEE_TOKEN" --owner "$GITEE_OWNER" --repo "$GITEE_REPO" \
        --tag v2.0.22 --target-commitish master \
        --files 'release/artifacts/**/*.exe' 'release/latest.json'

环境变量（命令行优先）：
    GITEE_TOKEN / GITEE_OWNER / GITEE_REPO
"""
import argparse
import glob
import json
import os
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import uuid

API_BASE = "https://gitee.com/api/v5"
UA = "nas-app-release-upload/1.0"
RETRY_TIMES = 3


class UploadError(RuntimeError):
    def __init__(self, message, status=0, body=""):
        super().__init__(message)
        self.status = status
        self.body = body


def log(msg):
    print("[%s] %s" % (time.strftime("%Y-%m-%d %H:%M:%S"), msg), flush=True)


def _token_url(url, token):
    sep = "&" if "?" in url else "?"
    return "%s%saccess_token=%s" % (url, sep, urllib.parse.quote(token, safe=""))


def api_request(method, url, token, payload=None, extra_headers=None):
    """Gitee v5 的 JSON 接口；与官方/现有 Action 一致用 form 表单传参。"""
    headers = {"User-Agent": UA, "Accept": "application/json"}
    if extra_headers:
        headers.update(extra_headers)
    body = None
    if payload is not None:
        # Gitee 的 POST/PATCH 用 form-urlencoded（已验证），不保证支持 JSON body
        values = dict(payload)
        values.setdefault("access_token", token)
        body = urllib.parse.urlencode(values).encode("utf-8")
        headers["Content-Type"] = "application/x-www-form-urlencoded"
    req = urllib.request.Request(_token_url(url, token), data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=90) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            return resp.status, (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as exc:
        return exc.code, exc.read().decode("utf-8", errors="replace")
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        raise UploadError("网络请求失败：%s" % exc, 0)


def with_retry(label, fn):
    last = None
    for attempt in range(1, RETRY_TIMES + 1):
        try:
            return fn()
        except UploadError as exc:
            if 400 <= exc.status < 500:
                raise
            last = exc
        except (urllib.error.URLError, TimeoutError, OSError) as exc:
            # socket 写超时最终抛 URLError(TimeoutError)，必须纳入重试
            last = UploadError("网络错误：%s" % exc, 0)
        if attempt < RETRY_TIMES:
            wait = min(attempt * 3, 15)
            log("%s 失败（%d/%d），%ds 后重试：%s" % (label, attempt, RETRY_TIMES, wait, last))
            time.sleep(wait)
    raise last


def repo_url(owner, repo):
    return "%s/repos/%s/%s" % (
        API_BASE, urllib.parse.quote(owner, safe=""), urllib.parse.quote(repo, safe="")
    )


def find_release(owner, repo, tag, token):
    url = "%s/releases/tags/%s" % (repo_url(owner, repo), urllib.parse.quote(tag, safe=""))
    status, data = api_request("GET", url, token)
    if status == 200 and isinstance(data, dict) and data.get("id"):
        return data
    if status == 404:
        return None
    raise UploadError("查询 Release %s 失败：HTTP %s %s" % (tag, status, str(data)[:300]), status, str(data))


def create_release(owner, repo, tag, name, body, target_commitish, token):
    payload = {
        "tag_name": tag,
        "name": name or tag,
        "body": body or "",
        "target_commitish": target_commitish or "master",
    }
    status, data = api_request("POST", "%s/releases" % repo_url(owner, repo), token, payload=payload)
    if status in (200, 201) and isinstance(data, dict) and data.get("id"):
        log("已创建 Release %s" % tag)
        return data
    # 并发或历史遗留导致已存在：回查一次，避免重复创建失败
    existing = find_release(owner, repo, tag, token)
    if existing:
        log("Release %s 已存在，复用（HTTP %s）" % (tag, status))
        return existing
    raise UploadError("创建 Release 失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))


def ensure_release(owner, repo, tag, name, body, target_commitish, token):
    release = find_release(owner, repo, tag, token)
    if release:
        log("Release %s 已存在，只更新附件" % tag)
        return release
    return create_release(owner, repo, tag, name, body, target_commitish, token)


def list_assets(owner, repo, release_id, token):
    url = "%s/releases/%s/attach_files?per_page=100" % (repo_url(owner, repo), release_id)
    status, data = api_request("GET", url, token)
    if not (200 <= status < 300) or not isinstance(data, list):
        raise UploadError("查询附件列表失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))
    return data


def delete_asset(owner, repo, release_id, asset_id, token):
    url = "%s/releases/%s/attach_files/%s" % (repo_url(owner, repo), release_id, asset_id)
    status, data = api_request("DELETE", url, token)
    if not (200 <= status < 300):
        raise UploadError("删除同名附件失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))


def upload_asset(owner, repo, release_id, path, token):
    """multipart/form-data 上传单个文件，字段名为 file。"""
    filename = os.path.basename(path)
    with open(path, "rb") as f:
        content = f.read()
    boundary = "----NasAppUpload" + uuid.uuid4().hex
    parts = []
    parts.append(("--%s\r\n" % boundary).encode("ascii"))
    parts.append(
        ('Content-Disposition: form-data; name="access_token"\r\n\r\n%s\r\n' % token).encode("utf-8")
    )
    parts.append(("--%s\r\n" % boundary).encode("ascii"))
    parts.append(
        ('Content-Disposition: form-data; name="file"; filename="%s"\r\n' % filename).encode("utf-8")
    )
    parts.append(b"Content-Type: application/octet-stream\r\n\r\n")
    parts.append(content)
    parts.append(("\r\n--%s--\r\n" % boundary).encode("ascii"))
    body = b"".join(parts)

    url = "%s/releases/%s/attach_files" % (repo_url(owner, repo), release_id)
    headers = {
        "User-Agent": UA,
        "Accept": "application/json",
        "Content-Type": "multipart/form-data; boundary=%s" % boundary,
    }
    req = urllib.request.Request(_token_url(url, token), data=body, headers=headers, method="POST")
    try:
        with urllib.request.urlopen(req, timeout=600) as resp:
            raw = resp.read().decode("utf-8", errors="replace")
            if not (200 <= resp.status < 300):
                raise UploadError("上传失败：HTTP %s %s" % (resp.status, raw[:300]), resp.status, raw)
    except urllib.error.HTTPError as exc:
        raw = exc.read().decode("utf-8", errors="replace")
        raise UploadError("上传失败：HTTP %s %s" % (exc.code, raw[:300]), exc.code, raw)
    log("已上传 %s（%d 字节）" % (filename, len(content)))


def collect_files(patterns):
    files = set()
    for pattern in patterns:
        pattern = pattern.strip()
        if not pattern:
            continue
        for path in glob.glob(pattern, recursive=True):
            if os.path.isfile(path):
                files.add(path)
    return sorted(files)


def main():
    p = argparse.ArgumentParser(description="上传产物到 Gitee Release（仅当前 tag）")
    p.add_argument("--token", default=os.environ.get("GITEE_TOKEN", ""))
    p.add_argument("--owner", default=os.environ.get("GITEE_OWNER", ""))
    p.add_argument("--repo", default=os.environ.get("GITEE_REPO", ""))
    p.add_argument("--tag", required=True)
    p.add_argument("--name", default="")
    p.add_argument("--body", default="")
    p.add_argument("--target-commitish", default="master")
    p.add_argument("--files-file", help="每行一个文件 glob 模式的文件")
    p.add_argument("--files", nargs="*", default=[], help="文件 glob 模式（与 --files-file 合并）")
    args = p.parse_args()

    if not args.token or not args.owner or not args.repo:
        p.error("需要 token / owner / repo：命令行或 GITEE_TOKEN / GITEE_OWNER / GITEE_REPO 环境变量")

    patterns = list(args.files)
    if args.files_file:
        with open(args.files_file, "r", encoding="utf-8") as f:
            patterns += f.read().splitlines()
    files = collect_files(patterns)
    if not files:
        p.error("没有匹配到任何文件，检查文件模式")

    log("目标：%s/%s@%s，共 %d 个文件" % (args.owner, args.repo, args.tag, len(files)))
    try:
        release = ensure_release(args.owner, args.repo, args.tag, args.name, args.body,
                                 args.target_commitish, args.token)
        release_id = release["id"]
        assets = list_assets(args.owner, args.repo, release_id, args.token)
        by_name = {a.get("name"): a.get("id") for a in assets if a.get("name")}
        for path in files:
            filename = os.path.basename(path)
            # Gitee 同名附件不覆盖：重跑时先删旧的同名附件再上传
            if filename in by_name:
                delete_asset(args.owner, args.repo, release_id, by_name[filename], args.token)
                log("已删除旧附件 %s（避免同名堆积）" % filename)
            with_retry("上传 %s" % filename,
                       lambda p=path: upload_asset(args.owner, args.repo, release_id, p, args.token))
        log("完成：%d 个文件已上传到 %s/%s@%s" % (len(files), args.owner, args.repo, args.tag))
        return 0
    except UploadError as exc:
        log("失败：%s" % exc)
        return 1


if __name__ == "__main__":
    sys.exit(main())
