#!/usr/bin/env python3
"""把本地产物上传到 AtomGit Release（仓库不存在 tag 时由 API 建 tag）。

用 Python 3 标准库实现，不依赖第三方 Action。AtomGit 与 GitCode 的 API 完全等效
（同一套账号与数据），但本脚本统一使用 AtomGit 官方域名 api.atomgit.com，
避免未来 GitCode 域名下线导致发版链路失效。

流程：创建 Release（409 视为已存在，幂等；target_commitish 在镜像仓库不存在时
回退到镜像仓库默认分支）→ 每个文件取 upload_url → 按返回的预签名头和文件内容
PUT 到对象存储。附件走 OBS 预签名直传，不走 /attach_files（AtomGit 上返回 404）。

用法（在 release.yml 的 publish job 中调用）：
    python3 scripts/upload_atomgit_release.py \
        --token "$ATOMGIT_TOKEN" --owner "$ATOMGIT_OWNER" --repo "$ATOMGIT_REPO" \
        --tag v2.0.22 --target-commitish <sha> \
        --files-file <(printf '%s\n' release/artifacts/**/*.exe ...)

环境变量（命令行优先）：
    ATOMGIT_TOKEN / ATOMGIT_OWNER / ATOMGIT_REPO
    GITCODE_TOKEN / GITCODE_OWNER / GITCODE_REPO  # 旧名兼容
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

API_BASE = "https://api.atomgit.com/api/v5"
UA = "nas-app-release-upload/1.0"
RETRY_TIMES = 5
UPLOAD_TIMEOUT = 600


class UploadError(RuntimeError):
    def __init__(self, message, status=0, body=""):
        super().__init__(message)
        self.status = status
        self.body = body


def log(msg):
    print("[%s] %s" % (time.strftime("%Y-%m-%d %H:%M:%S"), msg), flush=True)


def request_json(method, url, token, payload=None, extra_headers=None):
    headers = {
        "User-Agent": UA,
        "Accept": "application/json",
        "Authorization": "Bearer " + token,
        "PRIVATE-TOKEN": token,
    }
    if extra_headers:
        headers.update(extra_headers)
    body = None
    if payload is not None:
        body = json.dumps(payload).encode("utf-8")
        headers["Content-Type"] = "application/json"
    req = urllib.request.Request(url, data=body, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req, timeout=60) as resp:
            raw = resp.read().decode("utf-8")
            return resp.status, (json.loads(raw) if raw else None)
    except urllib.error.HTTPError as exc:
        return exc.code, exc.read().decode("utf-8", errors="replace")
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        # 网络层故障（DNS/连接/读超时等）包装成可重试错误
        raise UploadError("网络请求失败：%s" % exc, 0)


def with_retry(label, fn):
    last = None
    for attempt in range(1, RETRY_TIMES + 1):
        try:
            return fn()
        except UploadError as exc:
            # 4xx 是配置/数据问题，重试无意义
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


def release_url(owner, repo):
    return "%s/repos/%s/%s/releases" % (
        API_BASE, urllib.parse.quote(owner, safe=""), urllib.parse.quote(repo, safe="")
    )


def release_ready(tag, status, data):
    """2xx 或 409（tag 已存在）都视为建 tag 成功。"""
    if 200 <= status < 300:
        log("已创建 Release %s" % tag)
        return True
    code = data.get("error_code") if isinstance(data, dict) else None
    if status == 409 or code == 409:
        log("Release %s 已存在，继续上传附件" % tag)
        return True
    return False


def missing_target(status, data):
    """只把「target_commitish 不存在」视为值得换分支重试，其它 4xx 直接失败。"""
    if status != 400:
        return False
    msg = data.get("error_message") if isinstance(data, dict) else str(data)
    return "not exist" in str(msg).lower()


def fallback_branches(owner, repo, token):
    """取镜像仓库默认分支；取不到时退化为常见分支名。"""
    url = "%s/repos/%s/%s/branches?per_page=100" % (
        API_BASE, urllib.parse.quote(owner, safe=""), urllib.parse.quote(repo, safe="")
    )
    status, data = with_retry("查询镜像仓库分支", lambda: request_json("GET", url, token))
    names = []
    if 200 <= status < 300 and isinstance(data, list):
        names = [b.get("name") for b in data if isinstance(b, dict) and b.get("name")]
        for b in data:
            if isinstance(b, dict) and b.get("default_branch") and b.get("name"):
                names.remove(b["name"])
                names.insert(0, b["name"])
    for name in ("main", "master"):
        if name not in names:
            names.append(name)
    return names


def ensure_release(owner, repo, tag, name, body, target_commitish, token):
    payload = {
        "tag_name": tag,
        "name": name or tag,
        "body": body or "",
    }

    def create(commitish):
        data = dict(payload, target_commitish=commitish)
        return with_retry("创建 Release", lambda: request_json(
            "POST", release_url(owner, repo), token, payload=data
        ))

    status, data = create(target_commitish or "main")
    if release_ready(tag, status, data):
        return
    # 镜像仓库往往只有分支/tag，没有 GitHub 那条 commit SHA；AtomGit 按
    # target_commitish 建 tag 时 SHA 不存在会报 400 "<sha> is not exist"。
    # 改用镜像仓库实际存在的分支建 tag，附件仍挂在同一 tag 下。
    if missing_target(status, data):
        for branch in fallback_branches(owner, repo, token):
            status, data = create(branch)
            if release_ready(tag, status, data):
                return
            if not missing_target(status, data):
                break
    raise UploadError("创建 Release 失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))


def get_upload_url(owner, repo, tag, filename, token):
    url = "%s/%s/upload_url?%s" % (
        release_url(owner, repo),
        urllib.parse.quote(tag, safe=""),
        urllib.parse.urlencode({"file_name": filename, "access_token": token}),
    )
    status, data = request_json("GET", url, token)
    if not (200 <= status < 300) or not isinstance(data, dict):
        raise UploadError("获取上传地址失败：HTTP %s %s" % (status, str(data)[:300]), status, str(data))
    if not data.get("url"):
        raise UploadError("上传地址响应缺少 url 字段：%s" % str(data)[:300], status, str(data))
    return data["url"], data.get("headers") or {}


def put_binary(upload_url, headers, content):
    req = urllib.request.Request(upload_url, data=content, headers=headers, method="PUT")
    try:
        with urllib.request.urlopen(req, timeout=UPLOAD_TIMEOUT) as resp:
            if not (200 <= resp.status < 300):
                raise UploadError("上传失败：HTTP %s" % resp.status, resp.status)
    except urllib.error.HTTPError as exc:
        raise UploadError("上传失败：HTTP %s %s" % (exc.code, exc.read().decode("utf-8", errors="replace")[:300]),
                          exc.code)
    except (urllib.error.URLError, TimeoutError, OSError) as exc:
        raise UploadError("上传连接中断：%s" % exc, 0)


def upload_one(owner, repo, tag, path, token):
    filename = os.path.basename(path)
    with open(path, "rb") as f:
        content = f.read()

    def attempt():
        # 每次重试都重新申请上传地址：预签名 URL 有有效期，且超时后旧地址可能已失效。
        upload_url, headers = get_upload_url(owner, repo, tag, filename, token)
        put_binary(upload_url, headers, content)

    with_retry("上传 %s" % filename, attempt)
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
    p = argparse.ArgumentParser(description="上传产物到 AtomGit Release")
    p.add_argument("--token", default=os.environ.get("ATOMGIT_TOKEN") or os.environ.get("GITCODE_TOKEN", ""))
    p.add_argument("--owner", default=os.environ.get("ATOMGIT_OWNER") or os.environ.get("GITCODE_OWNER", ""))
    p.add_argument("--repo", default=os.environ.get("ATOMGIT_REPO") or os.environ.get("GITCODE_REPO", ""))
    p.add_argument("--tag", required=True)
    p.add_argument("--name", default="")
    p.add_argument("--body", default="")
    p.add_argument("--target-commitish", default="main")
    p.add_argument("--files-file", help="每行一个文件 glob 模式的文件")
    p.add_argument("--files", nargs="*", default=[], help="文件 glob 模式（与 --files-file 合并）")
    args = p.parse_args()

    if not args.token or not args.owner or not args.repo:
        p.error("需要 token / owner / repo：命令行或 ATOMGIT_TOKEN / ATOMGIT_OWNER / ATOMGIT_REPO 环境变量")

    patterns = list(args.files)
    if args.files_file:
        with open(args.files_file, "r", encoding="utf-8") as f:
            patterns += f.read().splitlines()
    files = collect_files(patterns)
    if not files:
        p.error("没有匹配到任何文件，检查文件模式")

    log("目标：%s/%s@%s，共 %d 个文件" % (args.owner, args.repo, args.tag, len(files)))
    try:
        ensure_release(args.owner, args.repo, args.tag, args.name, args.body,
                       args.target_commitish, args.token)
        for path in files:
            upload_one(args.owner, args.repo, args.tag, path, args.token)
        log("完成：%d 个文件已上传到 %s/%s@%s" % (len(files), args.owner, args.repo, args.tag))
        return 0
    except UploadError as exc:
        log("失败：%s" % exc)
        return 1


if __name__ == "__main__":
    sys.exit(main())
