<#
.SYNOPSIS
构建并安装 Android 调试版 APK（手工打包路线，不调用 Tauri CLI）。

.DESCRIPTION
流程：编译 Rust 动态库 → 复制到 jniLibs → Gradle 打 debug APK → adb reverse / 安装 / 启动。

调试包的 WebView 指向 tauri.conf.json 的 devUrl（http://localhost:1420），
并且 gen/android/app/src/main/assets 为空，所以必须先另开终端执行：
    npm run dev -- --host 127.0.0.1 --port 1420 --strictPort
否则应用会白屏。

.PARAMETER Abi
目标 ABI：arm64-v8a（真机）或 x86_64（模拟器）。

.PARAMETER Serial
adb 设备序列号；只连接一台设备时可省略。

.PARAMETER SkipInstall
只打包，不执行 adb 安装与启动。

.PARAMETER GradleInitScript
可选的 Gradle init 脚本（依赖拉取慢时使用镜像）。

.PARAMETER Strip
复制后用 NDK 的 llvm-strip 去除调试符号，显著减小 APK。

.EXAMPLE
.\scripts\build-android-debug.ps1 -Abi arm64-v8a

.EXAMPLE
.\scripts\build-android-debug.ps1 -Abi x86_64 -SkipInstall -Strip
#>
[CmdletBinding()]
param(
  [ValidateSet('arm64-v8a', 'x86_64')]
  [string]$Abi = 'arm64-v8a',
  [string]$Serial,
  [switch]$SkipInstall,
  [string]$GradleInitScript,
  [switch]$Strip
)

$ErrorActionPreference = 'Stop'

$repoRoot = Split-Path -Parent $PSScriptRoot
$tauriDir = Join-Path $repoRoot 'src-tauri'
$androidDir = Join-Path $tauriDir 'gen\android'
$libName = 'libnas_net_lib.so'
$packageId = 'com.scm.nas'

# flavor 名来自 RustPlugin.kt 的 archList，target 名与 ABI 不总是一致（arm64 ↔ aarch64）
$targets = @{
  'arm64-v8a' = @{ Flavor = 'Arm64'; Arch = 'arm64'; Triple = 'aarch64-linux-android'; Clang = 'aarch64-linux-android' }
  'x86_64'    = @{ Flavor = 'X86_64'; Arch = 'x86_64'; Triple = 'x86_64-linux-android'; Clang = 'x86_64-linux-android' }
}
$target = $targets[$Abi]

function Resolve-AndroidSdk {
  $candidates = @(
    $env:ANDROID_HOME,
    $env:ANDROID_SDK_ROOT,
    (Join-Path $env:LOCALAPPDATA 'Android\Sdk')
  )

  foreach ($path in $candidates) {
    if ($path -and (Test-Path (Join-Path $path 'platform-tools\adb.exe'))) {
      return $path
    }
  }

  throw '未找到 Android SDK，请设置 ANDROID_HOME 或确保 SDK 位于 %LOCALAPPDATA%\Android\Sdk'
}

function Resolve-NdkBin {
  param([string]$Sdk)

  $ndkRoot = Join-Path $Sdk 'ndk'
  if (-not (Test-Path $ndkRoot)) {
    throw "未找到 NDK 目录：$ndkRoot"
  }

  $ndk = Get-ChildItem $ndkRoot -Directory |
    Sort-Object { [version]($_.Name -split '-')[0] } -Descending |
    Select-Object -First 1
  if (-not $ndk) {
    throw "NDK 目录为空：$ndkRoot"
  }

  return (Join-Path $ndk.FullName 'toolchains\llvm\prebuilt\windows-x86_64\bin')
}

function Test-TcpPort {
  param([string]$HostName, [int]$Port)

  $client = New-Object System.Net.Sockets.TcpClient
  try {
    $async = $client.BeginConnect($HostName, $Port, $null, $null)
    if (-not $async.AsyncWaitHandle.WaitOne(500)) {
      return $false
    }
    $client.EndConnect($async)
    return $true
  } catch {
    return $false
  } finally {
    $client.Close()
  }
}

$sdk = Resolve-AndroidSdk
$env:ANDROID_HOME = $sdk
$env:ANDROID_SDK_ROOT = $sdk

if (-not $env:JAVA_HOME) {
  $jbr = 'C:\Program Files\Android\Android Studio\jbr'
  if (Test-Path $jbr) {
    $env:JAVA_HOME = $jbr
  } else {
    throw '未找到 JDK，请设置 JAVA_HOME（Android Studio 自带 JBR 位于 C:\Program Files\Android\Android Studio\jbr）'
  }
}

$ndkBin = Resolve-NdkBin -Sdk $sdk
$clang = Join-Path $ndkBin "$($target.Clang)24-clang.cmd"
$clangxx = Join-Path $ndkBin "$($target.Clang)24-clang++.cmd"
$llvmAr = Join-Path $ndkBin 'llvm-ar.exe'
$llvmStrip = Join-Path $ndkBin 'llvm-strip.exe'

if (-not (Test-Path $clang)) {
  throw "未找到 NDK 编译器：$clang"
}

$tripleKey = $target.Triple.Replace('-', '_')
Set-Item -Path "Env:CC_$tripleKey" -Value $clang
Set-Item -Path "Env:CXX_$tripleKey" -Value $clangxx
Set-Item -Path "Env:AR_$tripleKey" -Value $llvmAr
Set-Item -Path "Env:CARGO_TARGET_$($target.Triple.ToUpper().Replace('-', '_'))_LINKER" -Value $clang

Write-Host "[1/4] 编译 Rust 动态库：$($target.Triple)" -ForegroundColor Cyan
Push-Location $tauriDir
try {
  & cargo build --lib --target $target.Triple
  if ($LASTEXITCODE -ne 0) {
    throw 'cargo 构建失败'
  }
} finally {
  Pop-Location
}

Write-Host "[2/4] 复制 $libName 到 jniLibs\$Abi" -ForegroundColor Cyan
$builtSo = Join-Path $tauriDir "target\$($target.Triple)\debug\$libName"
if (-not (Test-Path $builtSo)) {
  throw "未找到构建产物：$builtSo"
}

$jniDir = Join-Path $androidDir "app\src\main\jniLibs\$Abi"
New-Item -ItemType Directory -Path $jniDir -Force | Out-Null
$destSo = Join-Path $jniDir $libName
# 目标可能是 Tauri CLI 生成的符号链接，Copy-Item 会拒绝遍历；先移除旧链接再复制实体文件。
Remove-Item -LiteralPath $destSo -Force -ErrorAction SilentlyContinue
Copy-Item -LiteralPath $builtSo -Destination $destSo -Force

if ($Strip) {
  & $llvmStrip --strip-unneeded $destSo
}

Write-Host "[3/4] 打包 $Abi Debug APK" -ForegroundColor Cyan
$gradleArgs = @(
  "assemble$($target.Flavor)Debug",
  "-PabiList=$Abi",
  "-ParchList=$($target.Arch)",
  "-PtargetList=$($target.Triple)",
  '-Pkotlin.incremental=false',
  '-Pkotlin.compiler.execution.strategy=in-process',
  '-x', "rustBuild$($target.Flavor)Debug",
  '--console=plain'
)
if ($GradleInitScript -and (Test-Path $GradleInitScript)) {
  $gradleArgs += @('--init-script', $GradleInitScript)
} elseif ($env:NAS_GRADLE_INIT) {
  # 依赖仓库访问受限时，可通过环境变量指向镜像 init 脚本
  $gradleArgs += @('--init-script', $env:NAS_GRADLE_INIT)
}

Push-Location $androidDir
try {
  & .\gradlew.bat @gradleArgs
  if ($LASTEXITCODE -ne 0) {
    throw 'Gradle 打包失败'
  }
} finally {
  Pop-Location
}

# Gradle 产物目录与文件名用的是 flavor 名（arm64 / x86_64），不是 ABI 名（arm64-v8a）
$apk = Join-Path $androidDir "app\build\outputs\apk\$($target.Arch)\debug\app-$($target.Arch)-debug.apk"
if (-not (Test-Path $apk)) {
  throw "未找到 APK：$apk"
}

$sizeMb = [math]::Round((Get-Item $apk).Length / 1MB, 1)
Write-Host "APK：$apk（$sizeMb MB）" -ForegroundColor Green

if ($SkipInstall) {
  Write-Host '已跳过安装。调试包运行前需先启动 npm run dev。' -ForegroundColor Yellow
  return
}

if (-not (Test-TcpPort -HostName '127.0.0.1' -Port 1420)) {
  Write-Warning '端口 1420 未监听，应用启动后会白屏；请先在另一个终端执行 npm run dev -- --host 127.0.0.1 --port 1420 --strictPort'
}

$adb = Join-Path $sdk 'platform-tools\adb.exe'
$devices = @(
  & $adb devices |
    Select-Object -Skip 1 |
    Where-Object { $_ -match '\sdevice$' } |
    ForEach-Object { ($_ -split '\s+')[0] }
)

if ($devices.Count -eq 0) {
  throw '未找到已连接的设备，请确认 USB 调试已授权'
}

if (-not $Serial) {
  if ($devices.Count -gt 1) {
    throw "连接了多台设备（$($devices -join ', ')），请用 -Serial 指定"
  }
  $Serial = $devices[0]
}

Write-Host "[4/4] 安装到 $Serial 并启动" -ForegroundColor Cyan
& $adb -s $Serial reverse tcp:1420 tcp:1420
& $adb -s $Serial install -r $apk
if ($LASTEXITCODE -ne 0) {
  throw 'APK 安装失败'
}
& $adb -s $Serial shell am force-stop $packageId
& $adb -s $Serial shell monkey -p $packageId -c android.intent.category.LAUNCHER 1 | Out-Null

Write-Host '完成。绑定设备时请使用 Android 类型（types=50）的终端码。' -ForegroundColor Green
