#!/usr/bin/env bash
# Nas.Net 发布脚本（Linux/macOS 版，等价复刻 scripts/release.ps1，纯 shell 实现，不依赖 Python）。
#
# 推送代码、递增版本号、同步版本文件与 CHANGELOG.md、打标签并推送。
# 版本号唯一来源为 src/release.js 的 VERSION_CODE（x.y.z），默认第三段加一，然后同步到
# package.json、src-tauri/Cargo.toml、src-tauri/Cargo.lock 与 src-tauri/tauri.conf.json。
# 同一次发布把当天日期写入 src/release.js 的 RELEASE_DATE，并在 CHANGELOG.md 的「## 未发布」
# 下插入「## vX.Y.Z」冻结本次更新说明（CI 据此生成 latest.json notes 与 Release 正文），
# 随版本一起提交、打 tag。
# 注意：CI 会校验 tag 与 tauri.conf.json 的版本一致，版本变更必须先提交再打标签。
# 推送 tag 后由 .github/workflows/release.yml 分平台产出桌面专用安装包、免安装
# 通用包与 Android 包，并生成 latest.json 与 GitHub Release。
#
# 用法:
#   ./scripts/release.sh                    # 正式发布（remote 默认 github）
#   ./scripts/release.sh --remote origin    # 指定远端名（或用 NAS_RELEASE_REMOTE）
#   ./scripts/release.sh --dry-run          # 仅预演，不改动文件、不执行写类 git 操作
set -euo pipefail

ROOT="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)"
cd -- "$ROOT"

REMOTE="${NAS_RELEASE_REMOTE:-github}"
DRY_RUN=0

die() {
    printf '发布失败：%s\n' "$*" >&2
    exit 1
}

# ---- 参数解析 ----
while (($#)); do
    case "$1" in
        --remote)
            (($# >= 2)) || die '--remote 需要一个远端名'
            REMOTE="$2"; shift 2 ;;
        --remote=*)
            REMOTE="${1#*=}"; shift ;;
        --dry-run)
            DRY_RUN=1; shift ;;
        -h|--help)
            cat <<'EOF'
用法: ./scripts/release.sh [--remote NAME] [--dry-run]

选项:
  --remote NAME  推送远端名（默认 github，可用 NAS_RELEASE_REMOTE 覆盖）
  --dry-run      仅预演，不改动文件与 git 写操作
EOF
            exit 0 ;;
        *) die "未知参数：$1（用 --help 查看用法）" ;;
    esac
done

TMP="$(mktemp)"
trap 'rm -f "$TMP"' EXIT

# ---- 辅助函数 ----

# 回显并执行 git，stdout/stderr 原样透传，非零退出即中止
run_git() {
    echo "git $*"
    local code=0
    git "$@" || code=$?
    (($code == 0)) || die "git $* 执行失败（退出码 $code）"
}

# 写类 git 操作在 dry-run 下只打印
run_git_write() {
    if ((DRY_RUN)); then
        echo "git $*  [dry-run 跳过]"
    else
        run_git "$@"
    fi
}

# 预检某个字段存在（避免中途部分文件已改、部分未改）
require_field() {
    local file="$1" regex="$2"
    grep -qE "$regex" "$file" || die "未在 $file 中找到版本字段（$regex）"
}

# 仅替换首个匹配：GNU sed 的 0,/re/ 把作用域限制到第一个匹配行，
# 保持文件其余内容与原始编码/换行风格（UTF-8 无 BOM，CRLF/LF 不变）
replace_first() {
    local file="$1" pattern="$2" replacement="$3"
    sed -E "0,/$pattern/s/$pattern/$replacement/" "$file" > "$TMP" || die "处理 $file 失败"
    cat "$TMP" > "$file"
}

# Cargo.lock 的定位正则跨行（name = "nas-app" 后紧跟 version），预检与替换都用 awk
require_cargo_lock() {
    awk '
        /^name = "nas-app"\r?$/ { want = 1; next }
        want && /^version = "[^"]*"/ { found = 1; exit }
        { want = 0 }
        END { exit !found }
    ' "$ROOT/src-tauri/Cargo.lock" || die '未在 src-tauri/Cargo.lock 中找到版本字段'
}

replace_cargo_lock() {
    local version="$1"
    awk -v ver="$version" '
        /^name = "nas-app"\r?$/ { want = 1; print; next }
        want {
            if (/^version = "[^"]*"/) {
                sub(/^version = "[^"]*"/, "version = \"" ver "\"")
            }
            want = 0
        }
        { print }
    ' "$ROOT/src-tauri/Cargo.lock" > "$TMP" || die '处理 src-tauri/Cargo.lock 失败'
    cat "$TMP" > "$ROOT/src-tauri/Cargo.lock"
}

# 冻结 CHANGELOG.md 的「## 未发布」到「## vX.Y.Z」，顶部保留空的「## 未发布」
# 退出码：0=已生成到 TMP，3=目标段落已存在（跳过），2=未找到「## 未发布」
freeze_changelog_to_tmp() {
    awk -v heading="## v$1" '
        function clean(s) { sub(/\r$/, "", s); return s }
        { lines[NR] = $0; if (/\r$/) crlf = 1 }
        END {
            u = -1
            for (i = 1; i <= NR; i++) {
                if (clean(lines[i]) ~ /^##[ \t]+未发布[ \t]*$/) { u = i; break }
            }
            if (u < 0) {
                print "未在 CHANGELOG.md 中找到「## 未发布」标题" > "/dev/stderr"
                exit 2
            }
            for (i = 1; i <= NR; i++) {
                if (clean(lines[i]) == heading) exit 3
            }
            # 版本段落以二级标题为界；「## 未发布」下的 ### 优化 / ### 新增 等三级子标题仍属本次说明
            end = u + 1
            while (end <= NR && clean(lines[end]) !~ /^##[ \t]+/) end++
            bstart = u + 1
            bend = end - 1
            while (bstart <= bend && clean(lines[bstart]) == "") bstart++
            while (bend >= bstart && clean(lines[bend]) == "") bend--
            if (bstart > bend) {
                print "警告：CHANGELOG.md 的「## 未发布」为空，本次更新说明将使用默认文案" > "/dev/stderr"
            }
            nl = crlf ? "\r\n" : "\n"
            for (i = 1; i <= u; i++) printf "%s%s", clean(lines[i]), nl
            printf "%s%s%s%s", nl, heading, nl, nl
            if (bstart <= bend) {
                for (i = bstart; i <= bend; i++) printf "%s%s", clean(lines[i]), nl
                printf "%s", nl
            }
            for (i = end; i <= NR; i++) printf "%s%s", clean(lines[i]), nl
        }
    ' "$ROOT/CHANGELOG.md" > "$TMP"
}

# ---- 主流程 ----

# 工作区有未提交改动时不发布，避免版本提交混入无关修改
dirty="$(git status --porcelain --untracked-files=no)" || die 'git status 执行失败'
[[ -z "$dirty" ]] || die "工作区存在未提交的改动，请先提交后再运行发布脚本："$'\n'"$dirty"

# 1. 推送本地提交到远端
echo "[1/7] 推送代码到 $REMOTE ..."
run_git_write push "$REMOTE"

# 2. 读取当前版本：唯一来源为 src/release.js 的 VERSION_CODE
current="$(sed -nE 's/^export[[:space:]]+const[[:space:]]+VERSION_CODE[[:space:]]*=[[:space:]]*"([^"]+)".*/\1/p' src/release.js | head -n1)"
[[ -n "$current" ]] || die '未在 src/release.js 中找到 VERSION_CODE'

# 3. 解析 x.y.z，默认第三段加一（10# 强制十进制，避免前导零被当八进制）
if [[ ! "$current" =~ ^([0-9]+)\.([0-9]+)\.([0-9]+)$ ]]; then
    die "VERSION_CODE 格式无效（应为 x.y.z）：$current"
fi
newVersion="$((10#${BASH_REMATCH[1]})).$((10#${BASH_REMATCH[2]})).$((10#${BASH_REMATCH[3]} + 1))"
tag="v$newVersion"
[[ -z "$(git tag --list "$tag")" ]] || die "标签 $tag 已存在，请先检查 src/release.js 的 VERSION_CODE"
echo "[2/7] 版本号：$current -> $newVersion"

# 4. 冻结 CHANGELOG.md 的「## 未发布」内容到本次版本段落
[[ -f CHANGELOG.md ]] || die "未找到 CHANGELOG.md：$ROOT/CHANGELOG.md"
set +e
freeze_changelog_to_tmp "$newVersion"
freeze_code=$?
set -e
case "$freeze_code" in
    0)
        if ((DRY_RUN)); then
            echo "[dry-run] CHANGELOG.md 将插入 ## $tag"
        else
            cat "$TMP" > CHANGELOG.md
            echo "[3/7] CHANGELOG.md 已插入 ## $tag"
        fi
        ;;
    3)
        echo "[3/7] CHANGELOG.md 已存在 ## $tag 段落，跳过插入"
        ;;
    *) die "冻结 CHANGELOG.md 失败（退出码 $freeze_code）" ;;
esac

# 5. 预检所有替换目标，再统一写回，避免中途部分文件已改、部分未改
require_field src/release.js       '(export[[:space:]]+const[[:space:]]+VERSION_CODE[[:space:]]*=[[:space:]]*")[^"]*(")'
require_field package.json         '("version"[[:space:]]*:[[:space:]]*")[^"]*(")'
require_field src-tauri/Cargo.toml '^(version[[:space:]]*=[[:space:]]*")[^"]*(")'
require_cargo_lock
require_field src-tauri/tauri.conf.json '("version"[[:space:]]*:[[:space:]]*")[^"]*(")'
require_field src/release.js       '(export[[:space:]]+const[[:space:]]+RELEASE_DATE[[:space:]]*=[[:space:]]*")[^"]*(")'

releaseDate="$(date +%F)"
if ((DRY_RUN)); then
    echo "[dry-run] 将更新 5 个版本文件为 $newVersion，RELEASE_DATE 为 $releaseDate"
else
    replace_first src/release.js \
        '(export[[:space:]]+const[[:space:]]+VERSION_CODE[[:space:]]*=[[:space:]]*")[^"]*(")' \
        "\\1${newVersion}\\2"
    replace_first package.json \
        '("version"[[:space:]]*:[[:space:]]*")[^"]*(")' \
        "\\1${newVersion}\\2"
    replace_first src-tauri/Cargo.toml \
        '^(version[[:space:]]*=[[:space:]]*")[^"]*(")' \
        "\\1${newVersion}\\2"
    replace_first src-tauri/tauri.conf.json \
        '("version"[[:space:]]*:[[:space:]]*")[^"]*(")' \
        "\\1${newVersion}\\2"
    replace_first src/release.js \
        '(export[[:space:]]+const[[:space:]]+RELEASE_DATE[[:space:]]*=[[:space:]]*")[^"]*(")' \
        "\\1${releaseDate}\\2"
    replace_cargo_lock "$newVersion"
    echo "[4/7] 版本文件已更新，发行日期：$releaseDate"
fi

# 6. 提交版本变更：tag 必须指向包含新版本的提交，否则 CI 校验不通过
run_git_write add src/release.js package.json src-tauri/Cargo.toml src-tauri/Cargo.lock \
    src-tauri/tauri.conf.json CHANGELOG.md
run_git_write commit -m "Release v$newVersion"
echo '[5/7] '$(if ((DRY_RUN)); then echo '[dry-run] 版本变更将提交'; else echo '版本变更已提交'; fi)

# 7. 打标签并推送分支与标签
run_git_write tag "$tag"
echo "[6/7] "$(if ((DRY_RUN)); then echo "[dry-run] 将创建标签 $tag"; else echo "已创建标签 $tag"; fi)
run_git_write push "$REMOTE"
run_git_write push "$REMOTE" "$tag"
echo '[7/7] '$(if ((DRY_RUN)); then echo '[dry-run] 将推送提交与标签'; else echo '已推送提交与标签'; fi)

echo "$(if ((DRY_RUN)); then echo '[dry-run] 预演完成：'; else echo '发布成功：'; fi)$tag"
