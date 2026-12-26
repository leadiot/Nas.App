#!/usr/bin/env python3
# -*- coding: utf-8 -*-
"""Nas.Net 发布脚本（Linux/macOS 版，等价复刻 scripts/release.ps1）。

推送代码、递增版本号、同步版本文件与 CHANGELOG.md、打标签并推送。
版本号唯一来源为 src/release.js 的 VERSION_CODE（x.y.z），默认第三段加一，
然后同步到 package.json、src-tauri/Cargo.toml、src-tauri/Cargo.lock 与
src-tauri/tauri.conf.json，并把发行日期写入 src/release.js 的 RELEASE_DATE。
同一次发布在 CHANGELOG.md 的「## 未发布」下插入「## vX.Y.Z」冻结本次更新说明。
推送 tag 后由 .github/workflows/release.yml 分平台产出安装包与 Android 包。

用法:
  ./scripts/release.py                 # 正式发布（remote 默认 github）
  ./scripts/release.py --remote origin # 指定远端名
  ./scripts/release.py --dry-run       # 仅预演，不改动文件、不执行写类 git 操作
"""
import argparse
import os
import re
import subprocess
import sys
from datetime import date
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
UTF8 = "utf-8"
DRY_RUN = False

# 与 release.ps1 完全一致的五个版本文件及其首个匹配正则（捕获组 1 + 新版本 + 捕获组 2）
VERSION_FILES = [
    ("src/release.js", r'^(export\s+const\s+VERSION_CODE\s*=\s*")[^"]*(")'),
    ("package.json", r'("version"\s*:\s*")[^"]*(")'),
    ("src-tauri/Cargo.toml", r'^(version\s*=\s*")[^"]*(")'),
    ("src-tauri/Cargo.lock", r'(name = "nas-app"\r?\nversion = ")[^"]*(")'),
    ("src-tauri/tauri.conf.json", r'("version"\s*:\s*")[^"]*(")'),
]
DATE_PATTERN = r'^(export\s+const\s+RELEASE_DATE\s*=\s*")[^"]*(")'
COMMIT_FILES = [
    "src/release.js", "package.json", "src-tauri/Cargo.toml",
    "src-tauri/Cargo.lock", "src-tauri/tauri.conf.json", "CHANGELOG.md",
]


def run_git(args, write=False):
    """回显并执行 git；合并 stderr/stdout，非零退出时抛异常。"""
    cmd_text = "git " + " ".join(args)
    if DRY_RUN and write:
        print(cmd_text + "  [dry-run 跳过]")
        return ""
    print(cmd_text)
    proc = subprocess.run(
        ["git"] + args,
        cwd=ROOT,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        encoding=UTF8,
        errors="replace",
    )
    out = proc.stdout or ""
    if out.strip():
        print(out, end="" if out.endswith("\n") else "\n")
    if proc.returncode != 0:
        detail = out.strip()
        raise RuntimeError(
            f"{cmd_text} 执行失败（退出码 {proc.returncode}）" + (f"：\n{detail}" if detail else "")
        )
    return out


def read_text(rel_path):
    # newline="" 保留原始 CRLF/LF，避免改写文件换行风格
    with open(ROOT / rel_path, "r", encoding=UTF8, newline="") as f:
        return f.read()


def write_text(rel_path, text):
    # UTF-8 无 BOM，保留原始换行
    with open(ROOT / rel_path, "w", encoding=UTF8, newline="") as f:
        f.write(text)


def set_version_field(rel_path, pattern, value):
    text = read_text(rel_path)
    updated, count = re.subn(
        pattern, lambda m: m.group(1) + value + m.group(2), text, count=1, flags=re.MULTILINE
    )
    if count != 1:
        raise RuntimeError(f"未在 {rel_path} 中找到版本字段（pattern={pattern}）")
    write_text(rel_path, updated)


def freeze_changelog(version):
    text = read_text("CHANGELOG.md")
    nl = "\r\n" if "\r\n" in text else "\n"
    lines = re.split(r"\r?\n", text)
    unreleased = next(
        (i for i, line in enumerate(lines) if re.match(r"^##[ \t]+未发布[ \t]*\r?$", line)), -1
    )
    if unreleased < 0:
        raise RuntimeError("未在 CHANGELOG.md 中找到「## 未发布」标题")
    heading = f"## v{version}"
    if any(line.strip() == heading for line in lines):
        print(f"[3/7] CHANGELOG.md 已存在 {heading} 段落，跳过插入")
        return

    # 版本段落以二级标题（## vX.Y.Z / ## 未发布）为分界；「## 未发布」下的
    # ### 优化 / ### 新增 等三级子标题仍属于本次更新说明，需一并冻结。
    end = unreleased + 1
    while end < len(lines) and not re.match(r"^##[ \t]+", lines[end]):
        end += 1
    body = lines[unreleased + 1:end]
    while body and not body[0].strip():
        body.pop(0)
    while body and not body[-1].strip():
        body.pop()
    if not body:
        print("警告：CHANGELOG.md 的「## 未发布」为空，本次更新说明将使用默认文案")

    head = lines[:unreleased + 1]
    tail = lines[end:] if end < len(lines) else []
    insert = ["", heading, ""]
    if body:
        insert += body + [""]
    new_text = nl.join(head + insert + tail)
    if DRY_RUN:
        print(f"[dry-run] CHANGELOG.md 将插入 {heading}（{len(body)} 行正文）")
    else:
        write_text("CHANGELOG.md", new_text)
        print(f"[3/7] CHANGELOG.md 已插入 {heading}")


def main():
    global DRY_RUN
    parser = argparse.ArgumentParser(description="Nas.Net 发布脚本（Linux/macOS）")
    parser.add_argument("--remote", default=os.environ.get("NAS_RELEASE_REMOTE", "github"),
                        help="推送远端名（默认 github，可用 NAS_RELEASE_REMOTE 覆盖）")
    parser.add_argument("--dry-run", action="store_true", help="仅预演，不改动文件与 git 写操作")
    args = parser.parse_args()
    DRY_RUN = args.dry_run
    remote = args.remote

    os.chdir(ROOT)

    # 工作区有未提交改动时不发布
    dirty = run_git(["status", "--porcelain", "--untracked-files=no"])
    if dirty.strip():
        raise RuntimeError("工作区存在未提交的改动，请先提交后再运行发布脚本：\n" + dirty.rstrip())

    # 1. 推送本地提交
    print("[1/7] 推送代码到 GitHub ...")
    run_git(["push", remote], write=True)

    # 2. 读取当前版本（唯一来源 src/release.js 的 VERSION_CODE）
    m = re.search(r'export\s+const\s+VERSION_CODE\s*=\s*"([^"]+)"', read_text("src/release.js"))
    if not m:
        raise RuntimeError("未在 src/release.js 中找到 VERSION_CODE")
    current = m.group(1).strip()
    vm = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", current)
    if not vm:
        raise RuntimeError(f"VERSION_CODE 格式无效（应为 x.y.z）：{current}")
    new_version = f"{int(vm.group(1))}.{int(vm.group(2))}.{int(vm.group(3)) + 1}"
    tag = f"v{new_version}"
    if run_git(["tag", "--list", tag]).strip():
        raise RuntimeError(f"标签 {tag} 已存在，请先检查 src/release.js 的 VERSION_CODE")
    print(f"[2/7] 版本号：{current} -> {new_version}")

    # 3. 冻结 CHANGELOG.md 的「## 未发布」
    freeze_changelog(new_version)

    # 4. 预检所有替换目标，避免中途部分文件已改、部分未改
    preflight = VERSION_FILES + [("src/release.js", DATE_PATTERN)]
    for rel_path, pattern in preflight:
        if not re.search(pattern, read_text(rel_path), re.MULTILINE):
            raise RuntimeError(f"未在 {rel_path} 中找到版本字段（pattern={pattern}）")

    release_date = date.today().isoformat()
    if DRY_RUN:
        print(f"[dry-run] 将更新 {len(VERSION_FILES)} 个版本文件为 {new_version}，RELEASE_DATE 为 {release_date}")
    else:
        for rel_path, pattern in VERSION_FILES:
            set_version_field(rel_path, pattern, new_version)
        set_version_field("src/release.js", DATE_PATTERN, release_date)
        print(f"[4/7] 版本文件已更新，发行日期：{release_date}")

    # 5. 提交版本变更（tag 必须指向包含新版本的提交）
    run_git(["add"] + COMMIT_FILES, write=True)
    run_git(["commit", "-m", f"Release v{new_version}"], write=True)
    print("[5/7] " + ("[dry-run] 版本变更将提交" if DRY_RUN else "版本变更已提交"))

    # 6. 打标签
    run_git(["tag", tag], write=True)
    print(f"[6/7] " + (f"[dry-run] 将创建标签 {tag}" if DRY_RUN else f"已创建标签 {tag}"))

    # 7. 推送分支与标签
    run_git(["push", remote], write=True)
    run_git(["push", remote, tag], write=True)
    print("[7/7] " + ("[dry-run] 将推送提交与标签" if DRY_RUN else "已推送提交与标签"))
    print(("[dry-run] 预演完成：" if DRY_RUN else "发布成功：") + tag)


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"发布失败：{exc}", file=sys.stderr)
        sys.exit(1)
