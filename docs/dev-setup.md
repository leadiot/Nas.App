# 开发环境搭建指南

本文档面向 Nas.App（Tauri 2 + Vue 3 + Rust）的本地开发环境，以 **Windows 11 / PowerShell** 为主线，同时给出 Android 端免 Android Studio 的命令行安装方案。所有版本号与项目 CI（`.github/workflows/release.yml`）保持一致，避免本地与打包环境出现差异。

## 1. 版本基线

| 组件 | 要求 / 本项目使用版本 | 说明 |
|---|---|---|
| Node.js | 20.19+ 或 22.12+（CI 用 22） | Vite 8 的最低要求 |
| Rust | stable（MSVC 工具链） | `edition = 2024`，需 `x86_64-pc-windows-msvc` |
| Microsoft C++ Build Tools | VS 2022 Build Tools | "使用 C++ 的桌面开发"工作负荷 + Windows 10/11 SDK |
| WebView2 运行时 | 常青版 | Windows 11 已内置，Win10 可单独安装 |
| Android JDK | **Temurin 21**（CI 用） | JBR 21 亦可；不推荐 Oracle JDK 21 新补丁 |
| Android SDK Platform | `platforms;android-37.0` | 对应 `app/build.gradle.kts` 的 `compileSdk = 37`、`compileSdkMinor = 0` |
| Build-Tools | `build-tools;36.0.0` | 与 CI 一致 |
| NDK | `ndk;27.2.12479018` | `NDK_HOME` 指向此目录 |
| Gradle / AGP / KGP | 9.9.4 / 9.3.1 / 2.5.0 | `src-tauri/gen/android` 中的 wrapper 与根构建脚本 |
| Rust Android targets | `aarch64-linux-android`、`x86_64-linux-android` | 覆盖真机与模拟器 |

> Tauri 不能交叉编译：Windows 桌面、Linux 桌面、Android 各自需要对应平台的机器。

## 2. 桌面端环境（Windows）

### 2.1 Node.js

```powershell
winget install --id OpenJS.NodeJS.LTS
node -v
npm -v
```

也可从 [nodejs.org](https://nodejs.org/) 下载 LTS 安装包。

### 2.2 Microsoft C++ Build Tools

```powershell
winget install --id Microsoft.VisualStudio.2022.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
```

手动安装时勾选 **「使用 C++ 的桌面开发」**（含 MSVC v143 与 Windows 10/11 SDK），约需数 GB 空间。

### 2.3 WebView2 运行时

Windows 11 已随系统分发；Win10 若未内置，从 [WebView2 运行时下载页](https://developer.microsoft.com/microsoft-edge/webview2/) 安装 **Evergreen Bootstrapper**。

### 2.4 Rust（rustup）

```powershell
winget install --id Rustlang.Rustup
```

或从 [rustup.rs](https://www.rust-lang.org/zh-CN/tools/install) 下载 `rustup-init.exe`（国内网络慢可用 [rust-lang.net.cn](https://rust-lang.net.cn/tools/install) 镜像）。安装时默认 host triple 选 `x86_64-pc-windows-msvc`。

**安装后必须重启终端**使 PATH 生效，然后验证：

```powershell
rustc --version
cargo --version
rustup default stable-msvc   # 确认是 MSVC 工具链，而非 GNU
```

### 2.5 PowerShell 执行策略报错

若执行 `npm ci` 报：

```text
无法加载文件 C:\Program Files\nodejs\npm.ps1，因为在此系统上禁止运行脚本
```

这是 PowerShell 默认执行策略拦截了 npm 的 `.ps1` 包装脚本，不是 npm 或项目故障。任选其一解决：

```powershell
# 推荐：仅当前终端窗口临时放行，关窗即恢复，无需管理员权限
Set-ExecutionPolicy -Scope Process -ExecutionPolicy Bypass
npm ci

# 或：对当前用户永久放行本地脚本（开发机常用）
Set-ExecutionPolicy -Scope CurrentUser -ExecutionPolicy RemoteSigned

# 或：不改策略，直接调用 .cmd 版
npm.cmd ci
npm.cmd run tauri dev
```

查看当前策略：`Get-ExecutionPolicy -List`。也可改用 CMD 或 Git Bash 执行 npm。

### 2.6 启动与验证

```powershell
npm ci
npm run tauri dev        # 完整桌面应用（推荐）
npm run dev              # 仅前端预览，无 Tauri API（api.client.previewOnly）
npm run build            # 构建前端到 dist

cd src-tauri
cargo check
cargo test --lib         # 唯一自动化测试入口
```

首次 `tauri dev` 会全量编译 SeaORM / tokio / tauri 等依赖，耗时较长属正常。新增或修改 Rust command 后必须重启 `npm run tauri dev` 才生效。

## 3. Android 环境（不安装 Android Studio）

Android Studio 只是 IDE，**SDK / NDK / JDK 均可独立安装**。项目 CI 完全不使用 Android Studio，仅靠 Command-line Tools 即可完成 APK/AAB 构建。

### 3.1 JDK 怎么选

| 发行版 | 许可 | 公司生产/内部业务 | 与本项目 |
|---|---|---|---|
| **Eclipse Temurin 21** | GPLv2 + Classpath Exception | 免费，无订阅/审计条款 | **推荐，与 CI 一致**；免费更新至少到 2031-09 |
| Oracle JDK 21（2026-10-20 起新补丁） | OTN | 需 Java SE Universal Subscription（个人/开发免费） | 避免 |
| Oracle JDK 25 / 27 | NFTC（Java SE 25 及以后） | 免费 | 25 为 LTS；27 非 LTS，2027-03 停更 |
| JBR 21（JetBrains Runtime） | 独立发行的 OpenJDK 21 | 免费 | 可用，但无必要 |

Oracle 官方 [Java SE Support Roadmap](https://www.oracle.com/java/technologies/java-se-support-roadmap.html) 明确：Oracle JDK 21 自 2026-10-20 起的公开更新转 OTN；想继续用宽松许可的 Oracle 构建需升到 JDK 25 或改用 Temurin 等 OpenJDK 发行版。[Adoptium Support](https://adoptium.net/support/) 承诺 Temurin 21 至少提供到 2031-09。

安装 Temurin 21：

```powershell
winget install --id EclipseAdoptium.Temurin.21.JDK
```

若坚持使用 JBR：从 [JetBrains/JetBrainsRuntime Releases](https://github.com/JetBrains/JetBrainsRuntime/releases) 下载 `jbrsdk-21.0.x-windows-x64-b....zip` 解压，将 `JAVA_HOME` 指向含 `bin\java.exe` 的目录即可。

### 3.2 安装 Command-line Tools 与 SDK 组件

1. 在 [Android Studio 下载页](https://developer.android.com/studio) 底部「仅命令行工具」下载 `commandlinetools-win_latest.zip`。
2. 解压到 SDK 根目录，**目录层级必须是 `<SDK>\cmdline-tools\latest\bin\sdkmanager.exe`**（常见坑是直接解压成 `cmdline-tools\cmdline-tools\...`），在下载文件所在目录直接执行以下命令：

```powershell
$sdk = "$env:LOCALAPPDATA\Android\Sdk"
New-Item -ItemType Directory -Force "$sdk\cmdline-tools\latest" | Out-Null
Expand-Archive .\commandlinetools-win_latest.zip -DestinationPath "$env:TEMP\act"
Move-Item "$env:TEMP\act\cmdline-tools\*" "$sdk\cmdline-tools\latest" -Force
```

3. 先让 `JAVA_HOME` 生效（`sdkmanager` 依赖 Java），再安装项目所需组件：

```powershell
$env:JAVA_HOME = "C:\Program Files\Eclipse Adoptium\jdk-21.0.9.11-hotspot"   # 按实际路径修改
$env:PATH = "$env:JAVA_HOME\bin;$sdk\cmdline-tools\latest\bin;$env:PATH"

& "$sdk\cmdline-tools\latest\bin\sdkmanager.bat" --licenses
& "$sdk\cmdline-tools\latest\bin\sdkmanager.bat" `
  "platform-tools" "platforms;android-37.0" "build-tools;36.0.0" "ndk;27.2.12479018"
```

> API 37 在仓库中以 `android-37.0` 发布。若个别插件仍按 `android-37` 查找，补一个目录联接兜底：
> `cmd /c mklink /J "$sdk\platforms\android-37" "$sdk\platforms\android-37.0"`

### 3.3 持久化环境变量与开发者模式

```powershell
[Environment]::SetEnvironmentVariable("JAVA_HOME", $env:JAVA_HOME, "User")
[Environment]::SetEnvironmentVariable("ANDROID_HOME", $sdk, "User")
[Environment]::SetEnvironmentVariable("NDK_HOME", "$sdk\ndk\27.2.12479018", "User")
[Environment]::SetEnvironmentVariable("PATH", "$env:JAVA_HOME\bin;$sdk\cmdline-tools\latest\bin;$sdk\platform-tools;$env:PATH", "User")
```

打开 **设置 → 系统 → 开发者选项 → 开发人员模式**：Tauri CLI 需要创建符号链接把编译出的 `libapp_lib.so` 接入 Gradle 工程，无此权限会报 symlink 错误。

### 3.4 Rust 目标与运行

```powershell
rustup target add aarch64-linux-android x86_64-linux-android
npm run tauri android dev     # 真机/模拟器需已通过 adb devices 可见
npm run tauri android dev emulator-5554   # 多设备时指定序列号
```

首次执行前，新克隆仓库需运行一次 `npm run tauri android init` 生成被 gitignore 的 Gradle 配置文件。应用首次启动需开启「所有文件访问权限」（Android 11+）。

## 4. Gradle 工具链现状与后续升级（可选）

当前 `src-tauri/gen/android` 使用 **Gradle 9.9.4 + AGP 9.3.1 + KGP 2.5.0**（由 9.6.1 / 2.2.10 升级，已实测 arm 与 universal 两个 ABI 的 Kotlin 编译通过），`gradle.properties` 中保留了 `android.builtInKotlin=false` 与 `android.newDsl=false` 兼容开关。

按 [Kotlin 兼容性表](https://kotlinlang.org/docs/gradle-configure-project.html)，KGP 2.5.0 完全支持 Gradle 8.14–9.8.1、AGP 8.8.2–9.4.1；官方文档允许使用更高版本至最新发行版，但可能出现弃用警告。Gradle 9.9.4 超出 KGP 2.5.0 的完全支持上限，实测编译无新增报错。按 [Gradle 兼容性矩阵](https://docs.gradle.org/current/userguide/compatibility.html)：Gradle 9.9.4 最高支持在 **JDK 26** 上运行；**JDK 27 需要 Gradle 9.8.0+**。按 AGP 9.6.0 发布说明，AGP 9.6.0 要求 **Gradle 9.9.3**、Build-Tools 37.0.0、KGP 2.2.10+（默认 2.5.0）、JDK 17、最高 API 37——当前 Gradle 与 KGP 已满足其前置条件。

- **不建议为使用 Oracle JDK 27 而升级 Gradle**：JDK 27 非 LTS（2027-03 停更），用 Temurin 21（与 CI 一致）即可。
- **若继续升级 AGP 到 9.6.0**，需同步：

| 文件 | 改动 |
|---|---|
| `build.gradle.kts` | AGP `9.3.1` → `9.6.0` |
| `gradle.properties` | 评估移除 `android.builtInKotlin=false` / `android.newDsl=false`（注意 AGP 9 新 DSL 与 `org.jetbrains.kotlin.android` 插件不兼容） |
| `.github/workflows/release.yml` | `sdkmanager` 改为 `build-tools;37.0.0`、`ndk;28.2.13676358`，`NDK_HOME` 同步 |
| 本机 Android SDK | 同步安装 `build-tools;37.0.0`、`ndk;28.2.13676358` |

注意事项：`src-tauri/gen/android` 由 Tauri 生成，重新运行 `npm run tauri android init` 或升级 `@tauri-apps/cli` 时可能覆盖手工修改；升级后须在本地与 CI 同等条件下回归 `npm run tauri android dev` 和 `npm run tauri -- android build --ci --apk --aab`。

## 5. 常见问题速查

| 现象 | 原因与处理 |
|---|---|
| `npm.ps1` 无法加载，禁止运行脚本 | PowerShell 执行策略，见 2.5 |
| `sdkmanager` 找不到 | 检查是否放在 `<SDK>\cmdline-tools\latest\bin`；先设 `JAVA_HOME` |
| 提示找不到 `android-37` | API 37 以 `android-37.0` 发布，按 3.2 建目录联接兜底 |
| symlink 权限失败 | 开启 Windows 开发人员模式 |
| 桌面端只显示浏览器预览 | 用了 `npm run dev`，需用 `npm run tauri dev` |
| 改了 Rust command 不生效 | 重启 `npm run tauri dev` |
| 前端改动未报错但运行异常 | 前端无 lint/单测，`vite build` 不检查未定义变量，需在 `tauri dev` 中实测 |

## 6. 参考链接

- [Tauri 2 前置要求](https://tauri.app/zh-cn/start/prerequisites)
- [Android SDK Command-line Tools / sdkmanager](https://developer.android.com/tools/sdkmanager)
- [Oracle Java SE Support Roadmap](https://www.oracle.com/java/technologies/java-se-support-roadmap.html)
- [Eclipse Temurin Support](https://adoptium.net/support/)
- [Gradle Compatibility Matrix](https://docs.gradle.org/current/userguide/compatibility.html)
- [Android Gradle Plugin 9.6.0 发布说明](https://developer.android.com/build/releases/agp-9-6-0-release-notes)
