# Nas.Net 发布脚本：推送代码、递增版本号、同步版本文件、打标签并推送。
# 版本号取本目录的 version.txt（x.y.z），默认第三段加一，然后同步到 package.json、
# src-tauri/Cargo.toml、src-tauri/Cargo.lock 与 src-tauri/tauri.conf.json。
# 注意：CI 会校验 tag 与 tauri.conf.json 的版本一致，版本变更必须先提交再打标签。
# 推送 tag 后由 .github/workflows/release.yml 分平台产出桌面专用安装包、免安装
# 通用包与 Android 包，并生成 latest.json 与 GitHub Release。

$ErrorActionPreference = 'Stop'
# 脚本位于 scripts/，除 version.txt 外的路径都相对仓库根目录解析
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Invoke-Git([string[]]$arguments) {
    # git 的进度与报错都走 stderr：ErrorActionPreference=Stop 时会被包装成 NativeCommandError
    # 直接中断脚本，因此这里临时降为 Continue 合并两条流，逐行回显，
    # 仅在非零退出时把 git 的原始输出并入异常消息。
    $prior = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try {
        $merged = & git @arguments 2>&1
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prior
    }

    $lines = @($merged | ForEach-Object { $_.ToString() })
    $lines | ForEach-Object { Write-Host $_ }

    if ($code -ne 0) {
        $command = "git $($arguments -join ' ')"
        $detail = ($lines -join "`n").Trim()
        if ($detail) {
            throw "$command 执行失败（退出码 $code）：`n$detail"
        }
        throw "$command 执行失败（退出码 $code）"
    }
}

# 用带两个捕获组的正则替换第一个版本字段，保持文件其余内容与编码不变
function Set-VersionField([string]$path, [string]$pattern, [string]$version) {
    $text = [IO.File]::ReadAllText($path)
    $regex = [regex]::new($pattern, [Text.RegularExpressions.RegexOptions]::Multiline)
    if (-not $regex.IsMatch($text)) {
        throw "未在 $path 中找到版本字段"
    }

    $updated = $regex.Replace($text, '${1}' + $version + '${2}', 1)
    [IO.File]::WriteAllText($path, $updated, $utf8NoBom)
}

# 工作区有未提交的改动时不发布，避免版本提交混入无关修改
$dirty = git status --porcelain --untracked-files=no
if ($LASTEXITCODE -ne 0) {
    throw 'git status 执行失败'
}
if ($dirty) {
    throw "工作区存在未提交的改动，请先提交后再运行发布脚本：`n$($dirty -join "`n")"
}

# 1. 推送本地提交到 GitHub
Write-Host '[1/6] 推送代码到 GitHub ...'
Invoke-Git 'push', 'github'

# 2. 读取当前版本；version.txt 缺失或为空时以 tauri.conf.json 为基线
$versionPath = Join-Path $PSScriptRoot 'version.txt'
$current = ''
if (Test-Path $versionPath) {
    $current = ([IO.File]::ReadAllText($versionPath)).Trim()
}
if (-not $current) {
    # 显式按 UTF-8 读取：PowerShell 5.1 的 Get-Content 会把无 BOM 的 UTF-8 当 ANSI 读，
    # tauri.conf.json 含中文窗口标题时会乱码并让 ConvertFrom-Json 失败。
    $conf = [IO.File]::ReadAllText(
        (Join-Path $root 'src-tauri/tauri.conf.json'), [Text.Encoding]::UTF8) | ConvertFrom-Json
    $current = $conf.version
    Write-Host "version.txt 为空，以 tauri.conf.json 的 $current 作为当前版本"
}

# 3. 解析 x.y.z，默认第三段加一
if ($current -notmatch '^(\d+)\.(\d+)\.(\d+)$') {
    throw "版本号格式无效（应为 x.y.z）：$current"
}
$newVersion = '{0}.{1}.{2}' -f [int]$Matches[1], [int]$Matches[2], ([int]$Matches[3] + 1)
$tag = "v$newVersion"
if (git tag --list $tag) {
    throw "标签 $tag 已存在，请先检查 version.txt"
}
Write-Host "[2/6] 版本号：$current -> $newVersion"

# 4. 写回 version.txt 并同步各版本文件（Cargo.lock 一并更新，保持锁定文件一致）
[IO.File]::WriteAllText($versionPath, $newVersion, $utf8NoBom)
Set-VersionField (Join-Path $root 'package.json') '("version"\s*:\s*")[^"]*(")' $newVersion
Set-VersionField (Join-Path $root 'src-tauri/Cargo.toml') '^(version\s*=\s*")[^"]*(")' $newVersion
Set-VersionField (Join-Path $root 'src-tauri/Cargo.lock') '(name = "nas-net"\r?\nversion = ")[^"]*(")' $newVersion
Set-VersionField (Join-Path $root 'src-tauri/tauri.conf.json') '("version"\s*:\s*")[^"]*(")' $newVersion
# 发行日期：发布当天写入前端常量 src/release.js，「关于」页直接引用；
# 与版本号同一次提交，确保 CI 分平台重建时读到的是同一发行日。
$releaseDate = Get-Date -Format 'yyyy-MM-dd'
Set-VersionField (Join-Path $root 'src/release.js') '^(export\s+const\s+RELEASE_DATE\s*=\s*")[^"]*(")' $releaseDate
Write-Host "[3/6] 版本文件已更新，发行日期：$releaseDate"

# 5. 提交版本变更：tag 必须指向包含新版本的提交，否则 CI 校验不通过
Invoke-Git 'add', 'scripts/version.txt', 'package.json', 'src-tauri/Cargo.toml', 'src-tauri/Cargo.lock', 'src-tauri/tauri.conf.json', 'src/release.js'
Invoke-Git 'commit', '-m', "Set version to v$newVersion"
Write-Host '[4/6] 版本变更已提交'

# 6. 打标签并推送分支与标签
Invoke-Git 'tag', $tag
Write-Host "[5/6] 已创建标签 $tag"
Invoke-Git 'push', 'github'
Invoke-Git 'push', 'github', $tag
Write-Host '[6/6] 已推送提交与标签'

Write-Host "发布成功：$tag" -ForegroundColor Green
