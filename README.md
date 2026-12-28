# 松果（Nas.Net）客户端

[![AtomGit G-Star](https://atomgit.com/LeadIOT/Nas.App/star/new_badge.svg)](https://atomgit.com/LeadIOT/Nas.App)

[English](README.en.md) | 简体中文

松果（Nas.Net）是一款跨平台私有云存储软件，为个人、家庭与小团队提供简单、方便、安全的私有云服务。它可以直接运行在你已有的设备上——闲置的电脑、NAS 或任何可用的机器——把现有硬件变成一个完全由自己掌控的数据同步与备份中心。所有数据通过本地网络传输与存储，不经过第三方云端。

本项目是它的**统一客户端**：一套代码库、一套 Rust 内核与 Vue 前端，编译产出 Windows、Linux 桌面应用与 Android 移动应用，对接同一个 Nas.Net 服务端，提供远端文件浏览、双向同步、回收站、笔记 / 待办、媒体预览等能力。

## 平台支持

| 平台 | 形态 | 安装包 | 状态 |
| --- | --- | --- | --- |
| Windows x86_64 | 桌面 | NSIS `*-setup.exe` + 免安装 `*-portable.zip` | 已发布，CI 自动构建 |
| Linux x86_64 | 桌面 | `.deb` + `.AppImage` + 免安装 `*-portable.zip` | CI 自动构建 |
| Android | 移动 | 通用 APK + AAB + 按 ABI 专用 APK | CI 在标签构建（arm64-v8a / armeabi-v7a / x86 / x86_64），调试见下文 |
| iOS | 移动 | IPA | 暂不支持 |

桌面两端共用同一套界面与交互，仅打包格式和系统集成不同；移动端有独立的页面布局与导航，不使用桌面组件。

## 下载

发布包随标签由 CI 自动构建，并同步到各平台 Release，国内推荐直接走 AtomGit：

- **AtomGit Releases**（推荐）：<https://atomgit.com/LeadIOT/Nas.App/releases>
- 其他镜像：GitHub Releases、Gitee Releases
- 客户端自动更新从 <http://www.c-nas.net/updates/latest.json> 拉取清单，更新包直链指向 AtomGit 附件

## 一套代码，多端运行

```
                  同一服务端协议 / 同一份配置与数据模型
                                  │
                      共享内核（Rust，src-tauri/src）
                  commands / api / db / sync / config /
                  session / logger / secret / local_fs
                                  │
        ┌─────────────────────────┴─────────────────────────┐
        │                                                   │
  Windows / Linux（cfg desktop）                    Android（cfg mobile）
  DesktopLayout + desktopNav.js                    MobileLayout + mobileNav.js
  多标签页、托盘、开机自启、自动更新               单栏返回栈、宿主顶栏、通知条
  ScTable / ScFullscreenDialog                     ScSwipeRow / ScLoadMore / ScScanner
  WebView2 / WebKitGTK                             Android 媒体/通讯录/短信/存储桥接
        │                                                   │
   NSIS / deb / AppImage                          APK / AAB（分 ABI）
```

- **共享层**：Tauri command 与服务端协议封装、SQLite 表结构与同步引擎、i18n 三语文案、`sc-*` 组件库、`api/` 与 `composables/`、跨端页面状态（`views/common/`）都是同一份代码。`pageKeys.js` 是所有页面 key 的唯一来源，两端导航表互相独立，`navigate.js` 按当前平台解析目标页。
- **平台差异层**：桌面与移动各有自己的 `layouts/`、导航表和 `views/{desktop,mobile}/`，通过 `cfg(desktop)` / `cfg(mobile)` 做后端条件编译。功能差异（如桌面多标签与托盘、移动端扫码与系统权限）只出现在各自的实现里。
- **配置差异**：桌面端数据目录按 `--app-data` > `NAS_DATA_DIR` > 启动目录下的 `data` 解析，支持多实例；移动端改用应用沙箱目录。开发模式 / 发行模式由 `runtime.js` 依据后端 `runtime_info` 判定，可分别配置界面与菜单入口；调试模式是与之独立的用户开关（版本号连击 5 次切换），在任意模式下都可开关。

## 功能

- **设备绑定**：手工输入服务地址 + 设备码 + 设备口令；可扫描局域网自动发现服务端地址（默认端口 9999，可改）；移动端支持二维码扫码（截图/相册）；内置演示账户可一键体验；绑定前需同意服务协议与隐私政策（离线可读）。
- **服务器地址修改**：已登录后可在设置（移动端「我的」）里扫描局域网或手动切换服务器地址；同一台服务端换 IP 时保留登录凭证，切换到另一台时提示重新绑定。
- **远端空间**：浏览设备、公共、私密三个空间，路径导航首级直接显示空间名；支持搜索、回收站还原 / 彻底删除、列显隐与排序。
- **双向同步**：映射多个远端目录到本地文件夹，后台调度 + 本地文件监听，分片传输、失败重试、同步日志与整文件校验；每个目录可维护 Git ignore 风格的有序过滤规则表，修改后立即重扫并备份到服务端，换设备可恢复；移动端支持相册备份与「仅 WiFi 同步」。
- **媒体与文本**：图片、音频、视频走服务端直链在线预览；文本、图片、音频、视频、办公文档、压缩包按库分类浏览；未知类型可交给系统默认应用打开（桌面）。
- **相册**：全部照片、月份、标签、自建相册与人像分组，服务端 WebP 缩略图、照片详情（拍摄时间 / 地点 / EXIF / 自动标签）、加入/移出相册、批量软删、设为壁纸与分享；照片详情与地点、人物筛选联动。
- **文件级标签与备注**：设备 / 公共 / 私密 / 回收站文件均可打标签、写备注（只改元数据，不动原文件），标签与备注各占独立菜单与弹层，支持批量打标与标签字典维护；用户可在设置中维护「后缀 → 文件类型」映射，离线使用快照。

- **笔记与待办**：笔记支持纯文本 / 富文本 / Markdown 三种内容类型；GTD 待办支持优先级、提醒时间与完成状态，均与服务端同步。
- **实用工具**：通讯录、短信、动态口令（TOTP）本地管理与同步，支持导入导出（移动端借助系统桥接读取）。
- **平台专属**：桌面有多标签页、系统托盘、开机自启、自动更新、开发者工具；移动端有扫码绑定、系统文件访问权限申请、相册与存储桥接。
- **界面**：亮色 / 暗色 / 跟随系统主题，简体中文 / 繁體中文 / English 三语，`sc-*` 组件体系统一两端观感。

## 界面预览

截图取自 Windows 与 Android 客户端；Linux 与 Windows 共用桌面界面，故不另列。`wos-*` 与 `web-*` 为网页版截图，仅作对照。完整图库见 [screenshots](screenshots)。

### Windows / Linux（桌面）

| | | |
| :---: | :---: | :---: |
| ![设备绑定](screenshots/win-11-bind.png) | ![首页](screenshots/win-20-home.png) | ![同步管理](screenshots/win-30-sync.png) |
| ![本地文件](screenshots/win-33-files.png) | ![远端空间](screenshots/win-41-devices.png) | ![回收站](screenshots/win-44-trash.png) |
| ![便签](screenshots/win-67-notes.png) | ![待办](screenshots/win-68-gtd.png) | ![动态口令](screenshots/win-69-otp.png) |

### Android（移动）

| | | |
| :---: | :---: | :---: |
| ![设备绑定](screenshots/aos-12-bind.png) | ![首页](screenshots/aos-20-home.png) | ![本地文件](screenshots/aos-33-files.png) |
| ![远端空间](screenshots/aos-40-remote.png) | ![便签](screenshots/aos-67-notes.png) | ![待办](screenshots/aos-68-gtd.png) |
| ![图片预览](screenshots/aos-72-image.png) | ![视频播放](screenshots/aos-74-video.png) | ![关于](screenshots/aos-52-about.png) |

## 技术栈

- **前端**：Vue 3（`<script setup>` + Composition API）+ Vite，无第三方 UI 框架，`sc-*` 组件体系自建。
- **后端**：Tauri 2 + Rust（edition 2024），SQLite + SeaORM，同步引擎按目录调度并常驻后台。
- **跨平台**：Tauri 2 的 `cfg(desktop)` / `cfg(mobile)` 条件编译，桌面渲染层为 WebView2（Windows）/ WebKitGTK（Linux），移动端为 Android WebView。Tauri 不能交叉编译，一个平台需一台对应机器。

## 环境要求

分步安装说明（含免 Android Studio 的 SDK/NDK/JDK 命令行安装、JDK 选型与常见问题）见 [docs/dev-setup.md](docs/dev-setup.md)。

- Node.js 20.19+ 或 22.12+（Vite 8 要求）
- Rust stable（`tauri` 2.12 工具链）
- 平台依赖：
  - **Windows**：Microsoft Visual C++ Build Tools、WebView2 运行时（Win11 已内置）
  - **Linux**：`libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev`
  - **Android**：Android SDK（含 NDK）与 JDK（Android Studio 自带 JBR 即可），以及 `aarch64-linux-android` / `x86_64-linux-android` 两个 Rust target

## 快速开始

桌面端（Windows / Linux）：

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

前端没有 lint 与单元测试脚本，`vite build` 不会发现未定义变量，视图改动请在 `npm run tauri dev` 中实际验证。Android 启动方式见下一节。

## Android 调试

Android 工程位于 `src-tauri/gen/android`，日常调试直接用 Tauri CLI，它会按 `devUrl` 自动拉起前端 dev server、经 Gradle 打包 debug APK、`adb reverse` 端口并安装启动，前端改动热更新生效：

```powershell
# 连接一台真机或模拟器后执行
npm run tauri android dev

# 多设备时把 adb 设备名作为第一个参数
npm run tauri android dev emulator-5554
```

CLI 会按连接设备的 ABI 构建，不提供手动指定 target 的选项。首次调试前需设置 `ANDROID_HOME` 与 `JAVA_HOME`，安装 Android SDK / NDK，并 `rustup target add aarch64-linux-android x86_64-linux-android`（覆盖真机与模拟器）；新克隆的仓库先执行一次 `npm run tauri android init` 生成 gitignore 的 Gradle 配置文件。绑定设备时使用 Android 类型（types=50）的终端码。

首次启动会跳转系统设置，需要为本应用开启「所有文件访问权限」（Android 11+；旧系统为存储读写权限），同步与本地目录选择依赖该权限。

调试方式：

- **WebView / 前端**：debug 构建开启 WebView 远程调试，桌面 Chrome 打开 `chrome://inspect/#devices`（Edge 为 `edge://inspect`），选择 `com.scm.nas` 的 WebView 检查；前端改动由 Vite 热更新生效。
- **Rust 日志**：`adb logcat -s RustStdoutStderr Tauri`；同步日志同时写入应用沙箱，`adb shell run-as com.scm.nas cat files/logs/nas-YYYY-MM-DD.log` 可读。
- **Rust 改动**：CLI 会监听 Rust 文件变化并重新编译安装；改动 Rust command 后若未生效，手动重启进程。

`scripts/build-android-debug.ps1` 是早期遗留的可选打包脚本，不走 Tauri CLI：手工编译 Rust 动态库、复制 `jniLibs`、跳过 Gradle 的 `rustBuild` 任务后打包，只针对单一 ABI（`arm64-v8a` / `x86_64`），支持 `-Strip` 减小体积、`-GradleInitScript` 配置镜像源、`-SkipInstall` 只打包。日常调试用 CLI 即可，该脚本适用于需要精确控制 NDK 工具链或 Gradle 依赖拉取受限的场景。

## 打包与发布

```powershell
npm run build:release          # Windows（NSIS）
npm run build:release:linux    # Linux（deb + AppImage，需在有 WebKitGTK 的机器上执行）
.\scripts\pack.ps1             # 当前平台一键打包：专用安装包 + 免安装通用包 + SHA256 + manifest
```

`scripts/pack.ps1` 是本地与 CI 共用的打包脚本：自动识别当前主机平台（Tauri 不能交叉编译，传入其它平台会报错），按平台选用 `tauri.*.release.conf.json`，整理平台专用安装包 / 更新包 / `.sig`，生成免安装通用包 `*-portable.zip`（解压即用、不写注册表、不参与自动更新），并为每个发布文件生成 `.sha256` 与 `*.manifest.json` 清单。产物默认输出到 `artifacts/`，可用 `-OutputDir` 指定，`-SkipBuild` 可跳过构建仅重打包已有产物。各包用途见随包 `readme.txt`。

向 `master` 提 PR 会触发 `.github/workflows/release.yml` 的前端构建与 Rust 单元测试（不打包、不发布）；推送 `vX.Y.Z` 标签会额外用 2 台 runner 并行打包 Windows x86_64、Linux x86_64（一个平台一台机器），同时单独打 Android 的通用 APK / AAB 与分 ABI 专用 APK。`scripts/gen-latest-json.mjs` 汇总桌面产物与 `.sig` 生成 `latest.json`，并把安装包、免安装通用包与校验文件挂到 GitHub Release，再同步到 AtomGit / Gitee 镜像。

Android 发布包在 CI 中签名，需在仓库 Secrets 配置 `ANDROID_KEY_BASE64`（upload keystore 的 base64）、`ANDROID_KEY_ALIAS`、`ANDROID_KEY_PASSWORD`。本地打发布包时先按 Tauri 文档生成 keystore 并写入 `src-tauri/gen/android/keystore.properties`，再执行 `npm run tauri android build`；缺少该文件时只能得到未签名包。**Android 不参与自动更新**，APK / AAB 需手动分发。

桌面自动更新需在仓库 Secrets 中配置 `TAURI_SIGNING_PRIVATE_KEY` 与 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`（minisign 私钥，全平台共用一把，公钥写在 `tauri.conf.json`）。`TAURI_SIGNING_PRIVATE_KEY` 填 `.key` 文件的完整内容（两行，含 `untrusted comment: …` 行）或整份文件内容的 base64，只填第二行会导致打包报 `Missing comment in secret key`；密钥没有密码时密码留空。tag 的版本号必须与 `src-tauri/tauri.conf.json` 的 `version` 一致。

客户端固定从 `http://www.c-nas.net/updates/latest.json` 检查更新，所以发布后仍需把这一份清单同步到该地址。清单里的更新包地址（`platforms.*.url` 与 `android.packages.*.url`）由 CI 按镜像目标生成：产物同步到 AtomGit（默认）时直接指向 AtomGit 带 tag 的附件直链（匿名可下、支持断点续传、国内速度快），只有纯 Gitee 配置才回退到 `c-nas.net/updates/`。因此 `c-nas.net` 上主要托管清单，安装包可选保留作手动下载备份；签名公钥不变，换下载地址不影响校验。

## 数据目录与多实例（桌面）

数据目录按 `--app-data <path>` > 环境变量 `NAS_DATA_DIR` > 启动目录下 `data` 的优先级解析，`nas.db`、`info.json`、`config.json`、`logs/`、`backup/`（数据库迁移备份）都在其中；`data/instance.lock` 独占句柄保证同一目录只跑一个实例。因此从不同目录启动，就是互相独立的一套账号与同步状态。移动端没有可靠的工作目录，改用应用沙箱内的数据目录。

```powershell
Nas.Net.exe --app-data D:\nas-a
Nas.Net.exe --app-data D:\nas-b
```

启动行为还受三个环境变量影响：`NAS_ENV`（`development` / `production`，决定运行模式与日志默认级别）、`NAS_LOG_LEVEL`（显式指定日志级别，优先于调试开关）、`NAS_DATA_DIR`（见上）。调试开关与运行模式相互独立，可在发行模式下单独打开。

## 项目结构

```
src/                    Vue 3 前端（桌面与移动共用基础层）
  api/                  按业务拆分的 Tauri invoke 封装（index.js 统一导出）
  views/desktop/        桌面多标签页：home/ local/ remote/ doc/ editor/ search/ viewer/ settings/ about/ login/ app/
  views/mobile/         移动端：home/ local/ remote/ doc/ editor/ search/ viewer/ profiles/ settings/ about/ login/ app/
  views/common/         filePreview、appDetail、quickEntries 等跨端共享状态与入口
  components/           sc 系列组件（ScPage / ScTable / ScSwipeRow / ScDialog 等）
  composables/          useTable、useRemoteExplorer、useColumnSettings、useSwipe、useGlobalNotices 等
  layouts/              DesktopLayout（桌面）、MobileLayout（移动）
  i18n/messages/        按命名空间拆分的 zh-CN / zh-TW / en 三语扁平文案
  pageKeys.js           所有页面 key 的单一来源
  desktopNav.js/mobileNav.js  两端各自独立的页面注册表
  navigate.js           按平台解析目标页：桌面开标签页，移动端走返回栈
  runtime.js/debug.js   运行模式判定与模式配置 / 独立的调试开关
  styles/main.css       主题变量、全局控件与列表页骨架样式
src-tauri/src/          Rust 后端（三端共用内核）
  commands/             按业务拆分的 #[tauri::command]
  api/                  按业务拆分的 Nas.Net HTTP 协议（信封、Token、各接口）
  db/                   SeaORM 实体、表结构、版本迁移
  sync/                 同步引擎：调度、监听、上/下行、分片、路径、过滤、日志
  plugins/              Android 媒体 / 通讯录 / 短信 / 存储 / 网络桥接
  startup.rs            环境识别、数据目录解析与单实例锁
  state.rs/config.rs/session.rs/local_fs.rs/logger.rs/error.rs  基础设施
docs/spec/              各阶段需求与任务文档（p3 远端文件操作 … p9 GTD 同步、sync-rules 过滤规则）
scripts/                发布与 Android 构建辅助脚本
screenshots/            界面截图（win-* Windows、aos-* Android、wos-*/web-* 网页版）
```

## 相关链接

- **国内首选（AtomGit）**：<https://atomgit.com/LeadIOT/Nas.App>
- 发布包下载（AtomGit Releases）：<https://atomgit.com/LeadIOT/Nas.App/releases>
- 其他镜像：GitHub `leadiot/Nas.App`、Gitee `leadiot/nas.app`（AtomGit 原 GitCode，同一平台）
- 演示账户：`http://demo.c-nas.net` / 设备码 `T10000000010` / 口令 `l8mm0pjmnctft7u2`
- 反馈交流：QQ 群 423358584

## 参与开发

改动前请先读 [AGENTS.md](AGENTS.md)：目录约定、i18n 三语同步、数据库 `DB_VER` 递增规则、时间戳统一毫秒、同步路径只能经 `sync/paths` 转换、列表页复用 `main.css` 骨架样式等。新增页面需同时确认桌面与移动两端的注册，平台专属功能不要跨端复用组件。提交前检查：`npm run build`、`cargo check`、涉及同步 / 路径 / 时间 / 数据库时 `cargo test --lib`。

## 许可

本项目采用 GNU Affero 通用公共许可证第 3 版（AGPL-3.0）许可，详见仓库根目录的 [LICENSE](LICENSE)。
