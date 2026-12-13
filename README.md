# 松果（Nas.Net）桌面客户端

[English](README.en.md) | 简体中文

松果（Nas.Net）是一款跨平台的私有云存储软件，为个人、家庭与小团队提供简单、方便、安全的私有云服务。它可以直接运行在你已有的设备上——闲置的电脑、NAS 或任何可用的机器——把现有硬件变成一个完全由自己掌控的数据同步与备份中心。所有数据通过本地网络传输与存储，不经过第三方云端。

本项目是它的桌面客户端：对接 Nas.Net 服务端，提供远端文件浏览、双向同步、回收站、笔记 / 待办、媒体预览等能力。

## 功能

- **设备绑定**：手工输入服务地址 + 设备码 + 设备口令；移动端支持二维码扫码（截图/相册）；内置演示账户可一键体验；绑定前需同意服务协议与隐私条款（离线可读）。
- **远端空间**：设备空间、公共空间、私密空间浏览与文件操作，回收站还原 / 彻底删除，搜索与列设置。
- **双向同步**：目录管理（多个远端目录映射到本地），后台常驻调度 + 本地文件监听，分片传输、失败重试、同步日志与断点校验。
- **媒体与文本**：图片 / 音频 / 视频走服务端流式地址直接预览，不下载到本地；文本、图片、音频、视频、办公、归档六类文档库分类浏览；未知类型可用系统默认应用打开。
- **便签**：本地保存并与服务端同步，支持纯文本、富文本（HTML）、Markdown 三种内容类型，按类型切换编辑界面 —— Markdown 有格式工具栏与只读预览，富文本支持字号、颜色、对齐、列表等格式。
- **待办（GTD）**：任务清单与待办管理，支持优先级、提醒时间与完成状态，可与服务端同步。
- **实用工具**：联系人、短信、动态口令（TOTP）本地管理并同步，支持导入与导出。
- **多标签页与托盘**：页面以标签页方式打开，支持最小化到托盘、开机自启、窗口位置记忆。
- **界面**：浅色 / 深色 / 跟随系统，中文简体 / 繁体 / English 三语。
- **自动更新**：内置更新器，从自建更新源检查并安装新版本。

## 界面预览

以下截图取自 Windows 与 Android 客户端，完整图集见 [screenshots](screenshots)（`wos-*`、`web-*` 为网页版界面，供对照）。

### Windows

| | | |
| :---: | :---: | :---: |
| <img src="screenshots/win-11-bind.png" width="300" alt="设备绑定"><br>设备绑定 | <img src="screenshots/win-20-home.png" width="300" alt="首页"><br>首页与快捷入口 | <img src="screenshots/win-30-sync.png" width="300" alt="同步管理"><br>同步管理 |
| <img src="screenshots/win-33-files.png" width="300" alt="本地文件"><br>本地文件 | <img src="screenshots/win-41-devices.png" width="300" alt="远端空间"><br>远端空间 | <img src="screenshots/win-44-trash.png" width="300" alt="回收站"><br>回收站 |
| <img src="screenshots/win-67-notes.png" width="300" alt="便签"><br>便签 | <img src="screenshots/win-68-gtd.png" width="300" alt="待办"><br>待办（GTD） | <img src="screenshots/win-69-otp.png" width="300" alt="动态口令"><br>动态口令 |
| <img src="screenshots/win-72-image.png" width="300" alt="图片预览"><br>图片预览 | <img src="screenshots/win-74-video.png" width="300" alt="视频播放"><br>视频播放 | <img src="screenshots/win-51-config.png" width="300" alt="设置"><br>设置 |

### Android

| | | |
| :---: | :---: | :---: |
| <img src="screenshots/aos-12-bind.png" width="170" alt="设备绑定"><br>设备绑定 | <img src="screenshots/aos-20-home.png" width="170" alt="首页"><br>首页 | <img src="screenshots/aos-33-files.png" width="170" alt="本地文件"><br>本地文件 |
| <img src="screenshots/aos-40-remote.png" width="170" alt="远端空间"><br>远端空间 | <img src="screenshots/aos-67-notes.png" width="170" alt="便签"><br>便签 | <img src="screenshots/aos-68-gtd.png" width="170" alt="待办"><br>待办（GTD） |
| <img src="screenshots/aos-72-image.png" width="170" alt="图片预览"><br>图片预览 | <img src="screenshots/aos-74-video.png" width="170" alt="视频播放"><br>视频播放 | <img src="screenshots/aos-52-about.png" width="170" alt="关于"><br>关于 |

## 技术栈

Tauri 2 + Rust（edition 2024）+ Vue 3（`<script setup>` + Composition API）+ Vite，本地数据使用 SQLite（SeaORM）。

## 平台支持

| 平台 | 安装包 | 状态 |
| --- | --- | --- |
| Windows x86_64 | NSIS `*-setup.exe` + 免安装 `*-portable.zip` | 已发布，CI 自动构建 |
| Linux x86_64 | `.deb` + `.AppImage` + 免安装 `*-portable.zip` | CI 自动构建 |
| Android | 通用 APK + AAB + 按 ABI 专用 APK | CI 在标签构建（arm64-v8a / armeabi-v7a / x86 / x86_64），调试见下文 |
| iOS | IPA | 暂不支持 |

## 环境要求

- Node.js 20.19+ 或 22.12+（Vite 8 要求）
- Rust stable（`tauri` 2.12 工具链）
- 平台依赖：
  - Windows：Microsoft Visual C++ Build Tools、WebView2 运行时（Win11 已内置）
  - Linux：`libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  - Android：Android SDK（含 NDK）与 JDK（Android Studio 自带 JBR 即可）

## 快速开始

```powershell
npm ci
npm run tauri dev        # 开发调试（推荐，改动 Rust 命令后需重启）
npm run dev              # 仅前端，浏览器预览无 Tauri API
npm run build            # 构建前端到 dist
```

后端检查与测试：

```powershell
cd src-tauri
cargo check
cargo test --lib         # 唯一自动化测试入口（单元测试写在 #[cfg(test)] 模块内）
```

前端没有 lint 与单元测试脚本，`vite build` 不会发现未定义变量，视图改动请在 `npm run tauri dev` 中实际验证。

## Android 调试

Android 工程位于 `src-tauri/gen/android`，使用手工打包脚本，不走 Tauri CLI：

```powershell
# 终端 A：前端 dev server（调试包 WebView 加载 devUrl，不启动会白屏）
npm run dev -- --host 127.0.0.1 --port 1420 --strictPort

# 终端 B：真机（arm64-v8a）或模拟器（x86_64）
powershell -ExecutionPolicy Bypass -File scripts\build-android-debug.ps1 -Abi arm64-v8a
```

脚本会编译 Rust 动态库并复制到 `jniLibs`，调用 Gradle 打包，然后 `adb reverse tcp:1420`、安装并启动。`-Serial` 指定设备，`-SkipInstall` 只打包，`-Strip` 去除调试符号，Gradle 依赖拉取慢时用 `-GradleInitScript`。绑定设备时使用 Android 类型（types=50）的终端码。

需要 Android SDK、NDK 与 JDK，以及 `aarch64-linux-android` / `x86_64-linux-android` 两个 Rust target。`tauri.settings.gradle`、`app/tauri.properties`、`app/tauri.build.gradle.kts` 是 gitignore 的生成物，新克隆后先执行一次 `npm run tauri android init` 生成。

首次启动会跳转系统设置，需要为本应用开启「所有文件访问权限」（Android 11+；旧系统为存储读写权限），同步与本地目录选择依赖该权限。

调试方式：

- **WebView / 前端**：debug 构建开启 WebView 远程调试，桌面 Chrome 打开 `chrome://inspect/#devices`（Edge 为 `edge://inspect`），选择 `com.scm.nas` 的 WebView 检查；前端改动由 Vite 热更新生效。
- **Rust 日志**：`adb logcat -s RustStdoutStderr Tauri`；同步日志同时写入应用沙箱，`adb shell run-as com.scm.nas cat files/logs/nas-YYYY-MM-DD.log` 可读。
- **Rust 改动**：重新执行打包脚本（重编 `.so`、重装并重启），改动 Rust command 后必须重启进程。

## 打包与发布

```powershell
npm run build:release          # Windows（NSIS）
npm run build:release:linux    # Linux（deb + AppImage，需在有 WebKitGTK 的机器上执行）
.\scripts\pack.ps1             # 当前平台一键打包：专用安装包 + 免安装通用包 + SHA256 + manifest
```

`scripts/pack.ps1` 是本地与 CI 共用的打包脚本：自动识别当前主机平台（Tauri 不能交叉编译，传入其它平台会报错），按平台选用 `tauri.*.release.conf.json`，整理平台专用安装包 / 更新包 / `.sig`，生成免安装通用包 `*-portable.zip`（解压即用、不写注册表、不参与自动更新），并为每个发布文件生成 `.sha256` 与 `*.manifest.json` 清单。产物默认输出到 `artifacts/`，可用 `-OutputDir` 指定，`-SkipBuild` 可跳过构建仅重打包已有产物。各包用途见随包 `readme.txt`。

向 `master` 提 PR 会触发 `.github/workflows/release.yml` 的前端构建与 Rust 单元测试（不打包、不发布）；推送 `vX.Y.Z` 标签会额外用 2 台 runner 并行打包 Windows x86_64、Linux x86_64（Tauri 不能交叉编译，一个平台一台机器），同时单独打 Android，`scripts/gen-latest-json.mjs` 汇总桌面产物与 `.sig` 生成 `latest.json`，并把安装包、免安装通用包与校验文件挂到 GitHub Release。

Android 发布包在 CI 中签名，需在仓库 Secrets 配置 `ANDROID_KEY_BASE64`（upload keystore 的 base64）、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`。本地打发布包时先按 Tauri 文档生成 keystore 并写入 `src-tauri/gen/android/keystore.properties`，再执行 `npm run tauri android build`；缺少该文件时只能得到未签名包。Android 不参与自动更新，APK/AAB 需手动分发。

需要在仓库 Secrets 中配置 `TAURI_SIGNING_PRIVATE_KEY` 与 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`（minisign 私钥，全平台共用一把，公钥写在 `tauri.conf.json`）。`TAURI_SIGNING_PRIVATE_KEY` 填 `.key` 文件的完整内容（两行，含 `untrusted comment: …` 行）或整份文件内容的 base64，只填第二行会导致打包报 `Missing comment in secret key`；密钥没有密码时密码留空。tag 的版本号必须与 `src-tauri/tauri.conf.json` 的 `version` 一致。

发布后仍需把 `latest.json` 与各平台安装包上传到更新源 `http://www.c-nas.net/updates/`，客户端才会收到更新。

## 数据目录与多实例

数据目录按 `--app-data <path>` > 环境变量 `NAS_DATA_DIR` > 启动目录下 `data` 的优先级解析，`nas.db`、`info.json`、`config.json`、`logs/` 都在其中；`data/instance.lock` 独占句柄保证同一目录只跑一个实例。因此从不同目录启动，就是互相独立的一套账号与同步状态。

```powershell
Nas.Net.exe --app-data D:\nas-a
Nas.Net.exe --app-data D:\nas-b
```

## 项目结构

```
src/                    Vue 3 前端
  api/                  按业务拆分的 Tauri invoke 封装（index.js 统一导出）
  views/desktop/        桌面多标签页：home/ local/ remote/ viewer/ settings/ about/ login/ app/
  views/mobile/         移动端：home/ local/ remote/ doc/ app/ viewer/ search/ profiles/ login/
  views/common/         filePreview、appDetail、quickEntries 等跨端共享状态与入口
  components/           PageShell、DataTable、ColumnSettings、MediaView、ToastHost
  composables/          useTable、useRemoteExplorer、useColumnSettings、useTableExport、useToast
  layouts/              DesktopLayout（桌面）、MobileLayout（移动端）
  i18n/messages/        按命名空间拆分的 zh-CN / zh-TW / en 三语扁平文案
  desktopNav.js         桌面菜单与移动端专属页注册表
  pageKeys.js           所有页面 key 的单一来源
  navigate.js/mobileNav.js  桌面页签与移动端返回栈导航
  styles/main.css       主题变量、全局控件与列表页骨架样式
src-tauri/src/          Rust 后端
  commands/             按业务拆分的 #[tauri::command]
  api/                  按业务拆分的 Nas.Net HTTP 协议（信封、Token、各接口）
  db/                   SeaORM 实体、表结构、版本迁移
  sync/                 同步引擎：调度、监听、上/下行、分片、路径、过滤、日志
  plugins/              Android 媒体与存储桥接
  startup.rs            数据目录解析与单实例锁
  state.rs/config.rs/session.rs/local_fs.rs/logger.rs/error.rs  基础设施
docs/spec/              各阶段需求与任务文档（p3 远端文件操作 … p9 GTD 同步）
scripts/                发布与 Android 构建辅助脚本
screenshots/            界面截图（win-* Windows、aos-* Android、wos-*/web-* 网页版）
```

## 相关链接

- 本仓库镜像：GitHub `leadiot/Nas.App`、Gitee `leadiot/nas.app`、GitCode `LeadIOT/Nas.App`
- 在线帮助：http://www.c-nas.net/help.html
- 更新源：http://www.c-nas.net/updates/latest.json
- 演示账户：`http://demo.c-nas.net` / 设备码 `T10000000010` / 口令 `l8mm0pjmnctft7u2`
- 反馈交流：QQ 群 423358584

## 参与开发

改动前请先读 [AGENTS.md](AGENTS.md)：目录约定、i18n 三语同步、数据库 `DB_VER` 递增规则、时间戳统一毫秒、同步路径只能经 `sync/paths` 转换、列表页复用 `main.css` 骨架样式等。提交前检查：`npm run build`、`cargo check`、涉及同步 / 路径 / 时间 / 数据库时 `cargo test --lib`。

## 许可

本项目采用 GNU Affero 通用公共许可证第 3 版（AGPL-3.0）许可，详见仓库根目录的 [LICENSE](LICENSE)。
