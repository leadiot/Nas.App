<#
.SYNOPSIS
    Nas.Net 桌面客户端发布打包脚本（本地与 GitHub Actions 共用）。

.DESCRIPTION
    完成以下工作：
      1. 读取 src-tauri/tauri.conf.json 的版本号（或由 -Version 显式指定）；
      2. 识别当前主机平台与架构，按平台选用对应的 release 配置执行 Tauri 构建；
      3. 整理平台专用安装包 / 更新包及其 .sig 签名，统一命名；
      4. 生成免安装通用包（-portable.zip），包内附 readme.txt，Unix 可执行文件补 0755 权限；
      5. 为每个发布文件生成 .sha256 校验文件，并输出 manifest.json 产物清单。

    重要约束（与项目 AGENTS.md 一致）：Tauri 不能交叉编译，一个平台必须一台机器。
    本脚本只构建「当前主机」对应的平台；若要一次产出全部平台包，请推送 vX.Y.Z
    标签走 GitHub Actions（每个平台一个 runner）。

    产物命名：Nas.Net_<版本>_<平台>-<架构>_<用途>.<后缀>
      windows-x86_64 : -setup.exe（NSIS，兼自动更新包）、-portable.zip
      linux-x86_64   : .deb、.AppImage、.AppImage.tar.gz（自动更新包）、-portable.zip
      macos-x86_64   : .dmg、.app.tar.gz（自动更新包）、-portable.zip
      macos-aarch64  : 同上
    每个发布文件另有同名 .sha256；更新包的 .sig 由 Tauri 生成，原样一并复制。
    *-portable.zip 是不含安装程序的免安装通用包，解压即用，不参与自动更新。

.PARAMETER Platform
    目标平台：auto（默认，取当前主机）/ windows / linux / macos。
    传入与当前主机不一致的值会直接报错，因为 Tauri 不支持交叉编译。

.PARAMETER Arch
    目标架构：auto（默认，取当前主机）/ x86_64 / aarch64。
    仅用于产物命名；与主机不一致时给出警告（CI 的 macOS 两个 runner 会显式传值）。

.PARAMETER Version
    版本号 x.y.z。不传则读取 src-tauri/tauri.conf.json 的 version。

.PARAMETER OutputDir
    产物输出目录，默认 <仓库根>/artifacts。

.PARAMETER SkipBuild
    跳过 npm / Tauri 构建，仅整理 src-tauri/target/release 下已有的产物。
    用于本地重打包或验证脚本逻辑；CI 不使用。

.EXAMPLE
    .\scripts\pack.ps1

.EXAMPLE
    .\scripts\pack.ps1 -Version 2.0.13 -OutputDir D:\Release\Nas.Net

.EXAMPLE
    .\scripts\pack.ps1 -Platform macos -Arch aarch64 -SkipBuild
#>
[CmdletBinding()]
param(
    [ValidateSet('auto', 'windows', 'linux', 'macos')]
    [string]$Platform = 'auto',
    [ValidateSet('auto', 'x86_64', 'aarch64')]
    [string]$Arch = 'auto',
    [string]$Version,
    [string]$OutputDir,
    [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Get-HostPlatform {
    if ($PSVersionTable.PSVersion.Major -ge 6) {
        if ($IsWindows) { return 'windows' }
        if ($IsLinux) { return 'linux' }
        if ($IsMacOS) { return 'macos' }
        throw "无法识别的操作系统：$([System.Environment]::OSVersion)"
    }
    # PowerShell 5.1 只运行在 Windows 上
    return 'windows'
}

function Get-HostArch {
    try {
        $a = [System.Runtime.InteropServices.RuntimeInformation]::OSArchitecture.ToString()
        if ($a -match 'Arm64|ARM64') { return 'aarch64' }
        return 'x86_64'
    } catch {
        if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { return 'aarch64' }
        return 'x86_64'
    }
}

function Invoke-Checked([string]$command, [string[]]$arguments) {
    Write-Host "  > $command $($arguments -join ' ')"
    & $command @arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$command $($arguments -join ' ') 失败（退出码 $LASTEXITCODE）"
    }
}

# ---------------------------------------------------------------------------
# 1. 版本、平台、目录
# ---------------------------------------------------------------------------
# PowerShell 5.1 的 Get-Content 会把无 BOM 的 UTF-8 当 ANSI 读，tauri.conf.json
# 含中文窗口标题时会乱码并让 ConvertFrom-Json 失败，这里显式按 UTF-8 解码。
$app = [IO.File]::ReadAllText(
    (Join-Path $root 'src-tauri/tauri.conf.json'), [Text.Encoding]::UTF8) | ConvertFrom-Json
if (-not $Version) { $Version = $app.version }
if ($Version -notmatch '^\d+\.\d+\.\d+') {
    throw "版本号格式无效（应为 x.y.z）：$Version"
}

$hostPlatform = Get-HostPlatform
$hostArch = Get-HostArch
if ($Platform -eq 'auto') { $Platform = $hostPlatform }
if ($Arch -eq 'auto') { $Arch = $hostArch }

if ($Platform -ne $hostPlatform) {
    throw "Tauri 不支持交叉编译：当前主机是 $hostPlatform，不能构建 $Platform 包。请在对应平台的机器上执行，或推送 vX.Y.Z 标签交由 GitHub Actions 分平台构建。"
}
if ($Arch -ne $hostArch) {
    Write-Warning "显式指定的架构 $Arch 与主机检测值 $hostArch 不一致，产物仍按 $Arch 命名，请确认 runner 架构。"
}

$rid = "$Platform-$Arch"
$configByPlatform = @{
    windows = 'src-tauri/tauri.release.conf.json'
    linux   = 'src-tauri/tauri.linux.release.conf.json'
    macos   = 'src-tauri/tauri.macos.release.conf.json'
}
$config = $configByPlatform[$Platform]

if (-not $OutputDir) { $OutputDir = Join-Path $root 'artifacts' }
$OutputDir = [IO.Path]::GetFullPath($OutputDir)
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null

$releaseDir = Join-Path $root 'src-tauri/target/release'
$bundleDir = Join-Path $releaseDir 'bundle'
$workDir = Join-Path $OutputDir ".work-$rid"
$readme = Join-Path $root 'readme.txt'

if (-not (Test-Path -LiteralPath $readme)) {
    throw "缺少随包说明文件：$readme"
}
if (-not (Test-Path -LiteralPath (Join-Path $root $config))) {
    throw "缺少发布配置：$config"
}

Write-Host "=== Nas.Net 打包 ==="
Write-Host "  版本    : $Version"
Write-Host "  平台    : $rid"
Write-Host "  配置    : $config"
Write-Host "  输出目录: $OutputDir"
Write-Host ""

# ---------------------------------------------------------------------------
# 2. 构建（可跳过）
# ---------------------------------------------------------------------------
if ($SkipBuild) {
    Write-Host '[1/4] 跳过构建（-SkipBuild），直接整理已有产物。'
} else {
    Write-Host '[1/4] 执行 Tauri 发布构建 ...'
    Invoke-Checked 'npm' @('run', 'tauri', '--', 'build', '--config', $config)
}

# ---------------------------------------------------------------------------
# 3. 整理平台专用安装包 / 更新包
# ---------------------------------------------------------------------------
# 用普通数组而非泛型 List：PowerShell 5.1 下 @($genericList) 会抛
# ArgumentException（参数类型不匹配），普通数组没有这个兼容问题。
$artifacts = @()

function Register-ReleaseFile([string]$path, [string]$kind) {
    $name = [IO.Path]::GetFileName($path)
    $hash = (Get-FileHash -LiteralPath $path -Algorithm SHA256).Hash.ToLowerInvariant()
    $size = (Get-Item -LiteralPath $path).Length
    Set-Content -LiteralPath ($path + '.sha256') -Value "$hash  $name" -Encoding ASCII
    $script:artifacts += [pscustomobject]@{
        file   = $name
        kind   = $kind
        size   = $size
        sha256 = $hash
    }
    Write-Host "  + $name ($([math]::Round($size / 1MB, 2)) MB)"
}

function Copy-ReleaseFile([string]$source, [string]$name, [string]$kind) {
    if (-not (Test-Path -LiteralPath $source)) {
        Write-Warning "未找到产物：$source（跳过 $name）"
        return
    }
    $dest = Join-Path $OutputDir $name
    Copy-Item -LiteralPath $source -Destination $dest -Force
    Register-ReleaseFile $dest $kind

    $sig = $source + '.sig'
    if (Test-Path -LiteralPath $sig) {
        $sigDest = $dest + '.sig'
        Copy-Item -LiteralPath $sig -Destination $sigDest -Force
        Register-ReleaseFile $sigDest 'signature'
    }
}

function Find-First([string]$dir, [string]$filter) {
    if (-not (Test-Path -LiteralPath $dir)) { return $null }
    return Get-ChildItem -LiteralPath $dir -Filter $filter -File -ErrorAction SilentlyContinue |
        Select-Object -First 1
}

Write-Host '[2/4] 整理平台专用安装包 ...'
$prefix = "Nas.Net_${Version}_${rid}"

switch ($Platform) {
    'windows' {
        $f = Find-First (Join-Path $bundleDir 'nsis') '*-setup.exe'
        if ($f) { Copy-ReleaseFile $f.FullName "${prefix}-setup.exe" 'installer' }
        else { Write-Warning 'nsis 目录下未找到 *-setup.exe' }
    }
    'linux' {
        $f = Find-First (Join-Path $bundleDir 'deb') '*.deb'
        if ($f) { Copy-ReleaseFile $f.FullName "${prefix}.deb" 'installer' }
        else { Write-Warning 'deb 目录下未找到 *.deb' }

        $f = Find-First (Join-Path $bundleDir 'appimage') '*.AppImage'
        if ($f) { Copy-ReleaseFile $f.FullName "${prefix}.AppImage" 'installer' }
        else { Write-Warning 'appimage 目录下未找到 *.AppImage' }

        $f = Find-First (Join-Path $bundleDir 'appimage') '*.AppImage.tar.gz'
        if ($f) { Copy-ReleaseFile $f.FullName "${prefix}.AppImage.tar.gz" 'updater' }
        else { Write-Warning 'appimage 目录下未找到 *.AppImage.tar.gz' }
    }
    'macos' {
        $f = Find-First (Join-Path $bundleDir 'dmg') '*.dmg'
        if ($f) { Copy-ReleaseFile $f.FullName "${prefix}.dmg" 'installer' }
        else { Write-Warning 'dmg 目录下未找到 *.dmg' }

        $f = Find-First (Join-Path $bundleDir 'macos') '*.app.tar.gz'
        if ($f) { Copy-ReleaseFile $f.FullName "${prefix}.app.tar.gz" 'updater' }
        else { Write-Warning 'macos 目录下未找到 *.app.tar.gz' }
    }
}

# ---------------------------------------------------------------------------
# 4. 免安装通用包（portable）
# ---------------------------------------------------------------------------
Write-Host '[3/4] 生成免安装通用包 ...'
if (Test-Path -LiteralPath $workDir) { [IO.Directory]::Delete($workDir, $true) }
$payload = Join-Path $workDir 'payload'
New-Item -ItemType Directory -Force -Path $payload | Out-Null
Copy-Item -LiteralPath $readme -Destination (Join-Path $payload 'readme.txt') -Force

switch ($Platform) {
    'windows' {
        $bin = @('Nas.Net.exe', 'nas-net.exe') |
            ForEach-Object { Join-Path $releaseDir $_ } |
            Where-Object { Test-Path -LiteralPath $_ } |
            Select-Object -First 1
        if (-not $bin) { throw "未找到主程序 exe：$releaseDir/Nas.Net.exe" }
        Copy-Item -LiteralPath $bin -Destination (Join-Path $payload 'Nas.Net.exe') -Force
    }
    'linux' {
        $bin = @('Nas.Net', 'nas-net') |
            ForEach-Object { Join-Path $releaseDir $_ } |
            Where-Object { Test-Path -LiteralPath $_ } |
            Select-Object -First 1
        if (-not $bin) { throw "未找到主程序二进制：$releaseDir/Nas.Net" }
        Copy-Item -LiteralPath $bin -Destination (Join-Path $payload 'Nas.Net') -Force
    }
    'macos' {
        $appDir = $null
        $macosBundle = Join-Path $bundleDir 'macos'
        if (Test-Path -LiteralPath $macosBundle) {
            $appDir = Get-ChildItem -LiteralPath $macosBundle -Filter '*.app' -Directory |
                Select-Object -First 1
        }
        if (-not $appDir) { throw "未找到 .app 目录：$macosBundle" }
        Copy-Item -LiteralPath $appDir.FullName -Destination (Join-Path $payload 'Nas.Net.app') -Recurse -Force
    }
}

Add-Type -AssemblyName System.IO.Compression -ErrorAction SilentlyContinue
Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue

$zipName = "${prefix}-portable.zip"
$zipPath = Join-Path $OutputDir $zipName
if (Test-Path -LiteralPath $zipPath) { [IO.File]::Delete($zipPath) }
[System.IO.Compression.ZipFile]::CreateFromDirectory(
    $payload, $zipPath,
    [System.IO.Compression.CompressionLevel]::Optimal, $false)

# Windows 上创建 zip 不写 Unix 权限位，解压后 Linux 二进制会变成 0644 无法执行；
# macOS .app 内的可执行文件同理。这里补写 0100755 << 16。
# Windows PowerShell 5.1 用反斜杠作条目名，pwsh 7 用正斜杠，统一替换后判断。
$zip = [System.IO.Compression.ZipFile]::Open($zipPath, [System.IO.Compression.ZipArchiveMode]::Update)
try {
    foreach ($entry in $zip.Entries) {
        $n = $entry.FullName.Replace('\', '/')
        $isExec = ($Platform -eq 'linux' -and $n -eq 'Nas.Net') -or
                  ($Platform -eq 'macos' -and $n -match '\.app/Contents/MacOS/[^/]+$')
        if ($isExec) { $entry.ExternalAttributes = [int](0x81ED0000) }
    }
} finally { $zip.Dispose() }

Register-ReleaseFile $zipPath 'portable'

# ---------------------------------------------------------------------------
# 5. 产物清单
# ---------------------------------------------------------------------------
Write-Host '[4/4] 生成产物清单 ...'
$manifestName = "${prefix}.manifest.json"
$manifest = [ordered]@{
    product      = $app.productName
    version      = $Version
    platform     = $rid
    generated_at = (Get-Date).ToUniversalTime().ToString('yyyy-MM-ddTHH:mm:ssZ')
    artifacts    = @($artifacts)
}
$manifestPath = Join-Path $OutputDir $manifestName
[IO.File]::WriteAllText(
    $manifestPath,
    ($manifest | ConvertTo-Json -Depth 5) + "`n",
    $utf8NoBom)

if (Test-Path -LiteralPath $workDir) { [IO.Directory]::Delete($workDir, $true) }

Write-Host ""
Write-Host "打包完成：$rid 共 $($artifacts.Count) 个文件，输出目录 $OutputDir"
Write-Host "  manifest: $manifestName"
