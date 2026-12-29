# AGENTS.md

Nas.Net 跨平台桌面客户端：Tauri 2（Rust）+ Vue 3（Vite），对接 Nas.Net 服务端，提供远端文件浏览、双向下同步、回收站、笔记 / GTD / 媒体查看等能力。

## 常用命令

```powershell
# 前端
npm run dev            # 仅 Vite（浏览器预览无 Tauri API，会提示 api.client.previewOnly）
npm run build          # 构建前端到 dist
npm run tauri dev      # 开发调试完整应用（推荐）
npm run build:release        # 打 Windows 发布包（NSIS，src-tauri/tauri.release.conf.json）
npm run build:release:linux  # 打 Linux 发布包（deb + AppImage，src-tauri/tauri.linux.release.conf.json）
.\scripts\pack.ps1          # 当前平台一键打包：专用安装包 + 免安装通用包 + SHA256 + manifest

# 发布（三份脚本等价；先 --dry-run 预演，仅 py/sh 支持；默认 remote=github，py/sh 可 --remote 或 NAS_RELEASE_REMOTE 覆盖）
.\scripts\release.ps1                # Windows（PowerShell，无 dry-run）
python scripts\release.py --dry-run  # Windows（Python，跨平台）
./scripts/release.py --dry-run       # Linux/macOS（Python，跨平台）
./scripts/release.sh --dry-run       # Linux/macOS（纯 bash，不依赖 Python）

# 后端（在 src-tauri 目录执行）
cargo check
cargo test --lib       # 唯一自动化测试入口（单元测试在 #[cfg(test)] 模块内）
```

- 发布脚本三份等价（推送代码 → 递增 `src/release.js` 的 `VERSION_CODE` 第三段 → 冻结 `CHANGELOG.md` 的「## 未发布」到「## vX.Y.Z」→ 同步 5 个版本文件与 `RELEASE_DATE` → 提交 → 打 tag 并推送）：`scripts/release.ps1`（Windows PowerShell，装 `pwsh` 的 Linux 也可用）、`scripts/release.py`（Python 标准库，Windows + Linux 通吃，显式 UTF-8 + `newline=""` 保留原换行）、`scripts/release.sh`（纯 bash + sed/awk，Linux/macOS 用，不依赖 Python）。三份产出逐字节一致，均支持 `--dry-run` 预演；Windows 上跑 `release.py` 用 `python scripts\release.py`（忽略 shebang，不能直接 `./`）。发布前提：工作区干净、`github` 远端已配置、新 tag 不存在。
- CI：向 `master` 提 PR 触发 `.github/workflows/release.yml` 的前端构建与 Rust 单元测试，不打包也不发布；推 `vX.Y.Z` 标签才额外打包。桌面端 2 台 runner 并行：`windows-latest`（x86_64）、`ubuntu-22.04`（x86_64），各自调用 `scripts/pack.ps1` 产出平台专用安装包 + 免安装通用包 + `.sha256` + `manifest.json`；Android 在 ubuntu-latest 单独打包通用 APK + AAB 与 arm64 专用 APK（`--apk --aab` 一次出 universal APK + AAB，`--split-per-abi --target aarch64` 只打 arm64；其余 ABI 由客户端的 universal 回退兜底；需 `ANDROID_KEY_BASE64` / `ANDROID_KEY_ALIAS` / `ANDROID_KEY_PASSWORD` 三个 secrets）。`scripts/gen-latest-json.mjs` 按产物文件名与 `.sig` 合成 `release/latest.json`，并从 `CHANGELOG.md` 按版本提取更新说明写入 `notes`（同时供 GitHub Release 正文与客户端「检测更新」对话框展示；发布脚本（`release.ps1` / `release.py` / `release.sh`）在发布时自动在 `CHANGELOG.md` 的 `## 未发布` 下插入 `## vX.Y.Z` 冻结本次更新说明）。**Tauri 不能交叉编译，一个平台必须一台机器。** tag 版本号必须等于 `tauri.conf.json` 的 `version`，否则 workflow 第一步就失败。
- 每个平台的 `bundle.targets` 写在各自的 release 配置里（`tauri.release.conf.json` / `tauri.linux.release.conf.json`），不要用 `all`（Linux 上会多打一份没人用的 rpm）。`scripts/pack.ps1` 按当前主机平台自动选配置，不要传其它平台（会直接报错）。新增桌面平台时同步四处：`release.yml` 的 matrix 加一项、`gen-latest-json.mjs` 的 `KINDS` 加一条后缀规则、`pack.ps1` 加一个 `$configByPlatform` 与产物收集分支、新建对应的 release 配置；Android 不走 matrix，也**不要**加进 `KINDS`（updater 不支持移动端，APK/AAB 只挂 Release）。
- Actions 只把产物挂到 GitHub Release + Gitee/AtomGit 镜像，`www.c-nas.net/updates/` 只需定时同步一份 `latest.json`（用 `release/download_from_git.py`，从镜像平台拉）。**客户端更新源分两段**：固定端点 `c-nas.net/updates/latest.json` 读清单，清单内的更新包 URL 由 `gen-latest-json.mjs` 的 `--base-url` 决定——产物镜像到 AtomGit（默认）时指向 AtomGit 带 tag 附件直链（匿名可下、支持 Range、国内快），纯 Gitee 配置才回退到 c-nas.net；安装包在 c-nas.net 上可选保留作手动备份。（Tauri 2 `createUpdaterArtifacts: true` 直接复用安装包本体作更新包，不再产出 tar.gz/zip，`.sig` 内嵌在清单里；`.deb` 与 Android APK/AAB 只给手工安装/自研更新。）
- **两条桌面更新链路**：安装版（NSIS）走 `tauri-plugin-updater`，读 `latest.json` 的 `platforms` 段；portable 免安装版走自研流程（`src-tauri/src/commands/desktop/update.rs`），读 `portable` 段下载 zip + SHA256 校验，解压后拉起随包常驻的 `upgrade/upgrade.exe` 覆盖主程序并重启。**版本形态统一按标识文件判断**：打包时由 `tauri.release.conf.json` 的 `bundle.resources`（map 形式 `{ "nsis/install.info": "install.info" }`）把静态标记文件打进 NSIS 安装包，目标路径落在 `$INSTDIR` 根、与主程序同目录；必须用 map 形式，列表形式会保留 `nsis/` 目录前缀导致判断失效。该配置只写在 Windows release 配置里（`--config` 深合并），Linux 产物不带标记；卸载由 Tauri NSIS 模板自动处理。`desktop_is_portable()` 只检查这一个文件（常量 `INSTALL_MARKER`），无平台差异、不查卸载器或安装路径。portable.zip 由 `pack.ps1` 手工组装 payload，不含该标记。**存量安装版（未带标记）会走 portable 自覆盖流程，按约定暂不兼容**。前端全局状态在 `src/composables/useUpdate.js`，对话框 `src/views/common/UpdateDialog.vue` 挂 `DesktopLayout`（Android 挂 `MobileLayout`，两者共用同一套状态机与对话框），顶栏版本号默认点击执行检测更新（已有进行中/待处理更新时才直接打开对话框，避免 `check()` 清空已下载包）；移动端入口是「我的 → 检测更新」，口径相同（检测中 / 下载中显示百分比 / 有更新时打开对话框），启动后同样静默检测一次；检测无更新时 toast 提示「已是最新」；支持立即/后台下载、跳过版本（localStorage）、下载完确认安装。**Android 复用同一份 `latest.json` 的 `android` 段**（`mobile_update_check` 按 ABI 取 APK + SHA256），下载走 `mobile_download_apk`，安装前先查「安装未知应用」授权并校验签名，再调 `mobile_install_apk`；安装器接管后回到未检测态，取消安装器则留在当前版本、APK 仍在缓存里可重试。正常流程不内置官网入口（下载/安装/跳过都在对话框内完成）；只有下载异常态提供「手动下载」，用 `@tauri-apps/plugin-opener` 的 `openUrl` 打开官网，不要用 `browser_open` 命令——后者桌面端开的是内嵌浏览窗口（帮助中心/关于页仍用它）。`gen-latest-json.mjs` 的 `portable` 段只放 `url + sha256`（不含 `.sig`，自研流程用 SHA256 校验）。新增桌面平台时要同步 `portableKey()` 的平台识别。改 Rust 命令后需重启 tauri dev；替换器需 `pack.ps1` 单独 `cargo build --bin upgrade`（`tauri build` 只产主程序，且必须在 tauri build 之前，因为 bundler 会收集所有 `[[bin]]`）。因存在两个 `[[bin]]`，`Cargo.toml` 的 `[package] default-run = "nas-app"` 必须保留：否则 `tauri dev` 内部的 `cargo run` 会报「could not determine which binary to run」。
- **更新工作目录 `upgrade/`**：位于主程序同目录（与 `data/` 并列），随 portable 包分发。内含常驻替换器 `upgrade.exe`（Linux 无扩展名，Cargo `[[bin]] name="upgrade"`）、下载的 portable.zip 与 `.part`、解压暂存 `pending/`；`commands/desktop/update.rs` 的 `upgrade_dir()` 在目录不可写时（AppImage 等只读挂载）回退到系统缓存的同名目录。`desktop_update_install` 会先用 zip 里的新替换器覆盖常驻文件（此刻旧替换器未运行），再拉起它，实现替换器自身随版本升级；替换器**不自删**。应用启动时 `cleanup_upgrade_dir()`（lib.rs setup 调用）只保留 `upgrade.exe`，删除下载包与暂存，仅 portable 生效。勿手动删除 `upgrade.exe`，否则更新会报「更新替换器缺失」。注意 NSIS 安装版布局不同：bundler 把所有非主 `[[bin]]` 平铺到 `$INSTDIR` 根（`installer.nsi` 的 `{{#each binaries}}` 用 `File /oname=<文件名>`），所以安装版只有 `$INSTDIR\upgrade.exe`、不建 `upgrade/` 子目录；`find_helper_in()` 同时认这两种布局（优先 `upgrade/` 子目录、回退根目录），避免 `install.info` 丢失被误判成 portable 时找不到替换器。

- 前端没有 lint / 单元测试脚本；`vite build` 只做打包，**不会**发现未定义变量（例如漏掉 `ref` 导入），改动视图后应在 `npm run tauri dev` 中实际验证。
- 新增或修改 Rust command 后必须重启 `npm run tauri dev` 才生效。
- 涉及表结构或存量数据迁移时，必须递增 `db/schema.rs` 的 `DB_VER` 并在 `upgrade_schema` 增加对应迁移块；只新增索引、或只改字段的使用语义（不动列）不用递增——索引由 `INDEX_SQL` / `ensure_indexes` 每次启动幂等创建。
- Nas.Net 服务端涉及表结构/迁移时，同步递增 `NasDbHelper.VER`，在 `Nas.Net/init/sql/nas-upgrade.sql` 与 `release/Nas.Net/Nas.Web/init/sql/nas-upgrade.sql` 两份副本追加带 `Ver:N` 标记的增量 DDL/DML；`nas-init.sql` 两份副本**只放首次数据库初始化脚本**（初始数据、配置与新库必需的索引，不从 `nas-upgrade.sql` 复制版本补丁或存量 DML），因为新装库由 CodeFirst 建表后执行 `nas-init.sql` 并直接写入 `VER`，不会再执行 `nas-upgrade.sql`。新增表/索引须同时维护两份 `nas-init.sql` 的初始化索引与两份 `nas-upgrade.sql` 的新 `Ver:N` 块；预聚合表（如 `nas_doc_image_location`）的存量回填与校准放在 `NasDbHelper.OnUpgrade` 随版本升级执行一次（如 `NasDocImageLocationHelper.Rebuild()`），日常靠增量维护，不在每次启动时全表重算。

## 目录结构

```
src/
  api/                  按业务拆分的 Tauri invoke 封装，index.js 统一导出
  enums.js              前后端共享的枚举常量（同步方向、状态、分页参数等）
  pageKeys.js           所有页面 key 的单一来源（menu / mobileNav / 布局都从这里取）
  desktopNav.js         桌面菜单 + 桌面可达页注册表（findDesktopPage）
  navigate.js           goTo：按平台查各自页面表，桌面开页签，移动端转 openMobilePage
  mobileNav.js          移动端页面表、分区、二级页返回栈；页面外观默认值在 meta（findMobilePage）
  tabs.js / session.js  标签页与登录会话状态
  layouts/              DesktopLayout（顶栏 + 侧边菜单 + 标签页）、MobileLayout
  components/           ScPage / ScAppBar（宿主顶栏）/ ScNoticeBar（全局状态通知）/ ScBreadcrumb（路径导航）/ ScButton / ScFab / ScProgress / ScSlider / ScInput / ScInputGroup / ScSelect / ScDialog / ScDrawer / ScChoiceDialog / ScCard / ScList + ScListItem / ScSwitch / ScTabs / ScSegmented / ScPopupMenu / ScTag / ScToast / ScTable / ScLoadMore /
                        ScSwipeRow / ScFullscreenDialog / ScScanner / ScIcon / ScExampleBlock（示例块）/ ScDemo（预览）
  views/common/scExamples/  应用内组件示例页（ScGalleryView + 每组件一个示例 SFC + registry.js）
  styles/tokens.css     sc-* 结构令牌（主题色与强调色令牌由 palettes.js 派生）
  composables/          useTable、useRemoteExplorer、useColumnSettings、useTableExport、useToast、useSwipe、pageMeta（页面元数据注册中心 + 动态标题）、useGlobalNotices（全局持续通知）、usePhotoLibrary / usePhotoActions（相册共享逻辑与动作口径）、useFileMeta（文件级 TAG/备注能力缓存与批量操作）
  utils/                fileTypeRules.js（服务端 scm_res_ext 规则优先、内置兜底）、media.js、fileIcon.js
  views/
    desktop/            home/ local/ remote/ viewer/ settings/ about/ login/ photo/ file/（相册与文件元数据界面按端隔离）
    mobile/             home/ local/ remote/ doc/ app/ viewer/ search/ profiles/ login/ photo/ file/
    common/             filePreview.js、appDetail.js、appCatalog.js 等跨端共享状态
    addons/             GtdView、NotesView、TextpadView
  i18n/messages/        按命名空间拆分的 {common,files,sync,notes,gtd,viewer,photo,...}/{zh-CN,zh-TW,en}.js
  styles/main.css       主题变量与全局控件样式

src-tauri/src/
  lib.rs                插件、托盘、单实例、初始化与 invoke_handler 注册
  commands/             按业务拆分的 #[tauri::command]
  api/                  按业务拆分的 Nas.Net HTTP 协议（信封、Token、各接口）
  db/                   sea-orm 实体、表结构、版本迁移、设置读写
  local_fs.rs           本机目录/文本文件读写与命令路径校验
  session.rs / config.rs / state.rs / error.rs / platform.rs / logger.rs
  plugins/              Android 媒体与存储桥接
  sync/                 同步引擎：scheduler、watcher、local、remote、download、upload、transfer、media、paths、model、filter、logger

docs/spec/p3..p9/       各阶段需求与任务文档
```

## 前端约定

- 统一 `<script setup>` + Composition API，`@/` 指向 `src/`；不使用 Element Plus 等 UI 框架。按钮一律用 `ScButton`（`.btn` 与 `.icon-btn` 系列已全量迁移，图标按钮用 `icon` prop，旧 `.btn*` 全局类仅作兼容保留），其余复用 `components/` 与 `styles/main.css` 的全局类（`.input`、`.toolbar`、`.dialog-mask`、`.dialog` 等）。
- **Sc 组件体系（新建页面一律使用）**：组件名与样式变量/类名统一 `sc` 前缀（`ScXxx` / `sc-* / --sc-*`）。页面壳用 `ScPage`（标题方案 A 每页传 `title`，`layout=normal|fill|flush|immersive`，槽 `#actions/#body/#footer`；移动端 appbar/分段/全局通知由宿主 `MobileLayout` 统一渲染 `ScAppBar`/`ScNoticeBar`，`ScPage` 通过 `usePageMeta` 只声明元数据、不再用 Teleport；`.mobile-page`、`ownAppbar` 开关与 `FLUSH_PAGE_KEYS` 静态表已删除，未用 ScPage 的 home/search 由 `meta.padding` 兜底，查看器用 `meta.chrome="none"`），基础控件 `ScButton/ScFab/ScProgress/ScSlider/ScInput/ScInputGroup/ScDialog/ScChoiceDialog/ScCard/ScList + ScListItem/ScSwitch/ScTabs/ScSegmented/ScPopupMenu/ScTag/ScToast`，平台专属 `ScTable`（桌面）/`ScSwipeRow`、`ScLoadMore`、`ScFullscreenDialog`、`ScScanner`（移动），图标 `ScIcon`（兼容转发层已删除，全项目统一引用）。颜色只用 `sc-*` 令牌：结构令牌在 `styles/tokens.css`，品牌令牌由 `palettes.js` 按色板派生；Android 语义色单向映射，`syncNativeTheme` 只传 accent/brand 种子。完整规范与迁移状态见 `docs/ui-components.md`，预览 dev 访问 `/sc-demo.html`。应用内另有正式可达的组件示例页（pageKey `scGallery`，桌面「系统」菜单 / 移动端「我的」进入）：`views/common/scExamples/ScGalleryView.vue` 聚合，每个组件一个独立示例 SFC，统一用 `ScExampleBlock`（说明 + 实时演示 + 可复制代码 + Props），清单元数据见 `scExamples/registry.js`；新增示例在此登记并补三语 `scdemo.*` 文案。
- **双端界面隔离**：相册与文件级 TAG / 备注等功能，桌面界面放 `views/desktop/app/photo|file/`、移动界面放 `views/mobile/app/photo|file/`（相册组件统一 `AppPhoto*.vue` 命名），各自实现网格、弹层与交互，禁止 `desktopNav.js` 引用 `views/mobile/**`、禁止 `mobileNav.js` 引用 `views/desktop/**`，也不在 `views/common/` 放跨端共用界面；仅共享 Rust 契约层、`src/api/index.js`、composable、i18n、纯工具与状态模型。入口统一走首页快捷入口 /「全部应用」（`photoLibrary`），不占桌面侧边菜单；规格见 `docs/spec/album/spec.md` 与 `docs/spec/file-metadata/spec.md`。
- **快捷入口个性化与应用 code 契约**：应用目录唯一来源是 `views/common/appCatalog.js`（`BUILTIN_APPS` 带 `source` / `defaultVisible` / `platforms`，`QUICK_CODE_BY_PAGE` 供 `navigate.js::trackAppUse(code)` 统一埋点，`goTo` 是内置入口的调用方；fire-and-forget 不阻塞导航，首页与全部应用点击均计入）。code 是不透明主键：内置 `builtin:<slug>`、未来应用市场在发布时生成全局唯一码（永不复用），原样精确匹配不做大小写归一化、只允许 ASCII 字母数字与 `:` `.` `-` `_`、上限 64 字符；来源看 `source` 字段、平台看 `platforms`（`desktop` / `mobile` / `desktop:windows` / `mobile:android` 等，预览态全平台），由目录层统一过滤。本地表 `nas_cfg_quick_entry`（DB_VER=31，新增 `managed` 列区分显式保存偏好与仅由启动统计产生的行，存量行按已管理处理）存 `visible` / `pinned`（ScmBoolEnum 数值）/ `sort_order` / `use_count` / `last_use_time`，Rust `record_quick_entry_use` 事务内原子递增，`save_quick_entries` 一律标记 `managed=YES` 且只 upsert 不删除目录外行，`scm_config` 的 `quickEntries.sort` 存全局排序方式。双端共用 `composables/useQuickEntries.js`（`appPlatform()` 定位端/系统、预览态回退 localStorage、首页最多 12 格 `HOME_GRID_LIMIT`）：默认 / 自定义模式按「显式管理则依勾选，否则依 `defaultVisible`」取候选池；频次 / 最近模式从「系统默认项 + 用户显式添加项」按次数 / 最近时间取 Top 12（勾选不生效、置顶仍强制占位、并列按内置顺序稳定排列）。管理界面收敛在双端「全部应用」页的浏览 / 管理态（双端页面采用 `ScPage fill` + `ScPanel` 骨架：页头 / 标题与操作栏固定在 `#header` / `#footer`，仅数据列表在 `ScPanel` 默认槽滚动；共用的纯内容 `views/common/QuickEntriesManagerBody.vue` 只渲染管理列表，通过 `defineExpose({ init, collect })` 与 `update:selected` 向页面暴露草稿和已选数量，顶部 `ScSegmented` 独立控制排序、保存布局不再强制切 `custom`，重置统计 / 恢复默认带二次确认与动态标题）；首页不再放排序与管理弹层，仅沿用「更多」进入。偏好当前为设备级，不随账号切换；三方应用安装默认不进首页、卸载按 code 清除偏好与统计，等市场立项再接 provider。完整决策记录、数据契约与面向应用市场的演进规划见 `docs/spec/quick-entries/spec.md`。
- **移动端列表页范式**：`ScPage(layout="fill")` → `ScPanel surface`（唯一滚动层）→ `ScList`（内建 loading / empty，行用 `ScListItem` 或 `ScSwipeRow`）→ `ScLoadMore`；顶栏按钮只写在 `#actions`（由宿主 `ScAppBar` 经 `pageMeta` 渲染，不要再加 `active` 守卫 / Teleport），溢出菜单用 `ScPopupMenu`；页面级持续状态提示一律 `pushNotice` 注册到全局 `ScNoticeBar`，并在 `onDeactivated` / `onBeforeUnmount` 用 `dismissNotice` 撤销，不要在内容区自绘横幅（范例 `views/mobile/local/FoldersView.vue`）。
- 页面注册：先在 `src/pageKeys.js` 定义 key；桌面端页面在 `src/desktopNav.js` 注册（侧边菜单项或 `desktopPages` 非菜单页），新增菜单项时同步补齐三套 `menu.*` 文案；移动端页面在 `src/mobileNav.js` 的 `MOBILE_PAGES` 注册，并登记到对应分区的 `pages`/`extras`。两端表互相独立，`goTo` 按平台解析，key 写错不会跨端兜底。`MobileLayout.vue` 等只从 `pageKeys.js` 取值，不要再写死页面 key。约定：`secret`（不是 private）、`trash`、`folders`、`sync`、`logs`。
- 列表型页面（远端空间、回收站、同步日志、同步管理、同步任务）沿用统一布局：
  - 骨架样式（`.toolbar-group`、`.table-body`、`.table-footer`、`.footer-tools`、`.search-group/.search-input/.search-btn`、`.export-menu/.menu-item`、`.row-actions`、`.path-row/.path-input`、`.notice.success`）已提取到 `styles/main.css` 末尾的"列表页骨架"，视图内不要再抄一份 scoped 副本；只在需要差异（如更宽的搜索框）时写局部覆盖。链接式按钮用 `ScButton variant="link"`，移动顶栏操作用 `ScButton variant="on-primary" icon`（旧 `.appbar-btn` / `.link-btn` 全局类已移除）。
  - `ScPage fill` → 顶部工具栏（左侧操作按钮、右侧搜索）→ `ScTable` 撑满剩余高度 → 底部工具栏（左侧汇总 + 分页，右侧导出 / 列设置图标）。
  - 数据与分页用 `useTable`；列显隐 / 排序 / 宽度用 `useColumnSettings("xxx.columns", defaults)`；CSV/JSON 导出用 `useTableExport`，并按列设置顺序导出。
  - 一次只操作一条记录的动作（分享、复制链接、打开预览等）放表格末列 `actions`（`common.field.actions` + `.row-actions`），统一用 `ScButton icon` + `ScIcon` + `:title`/`:aria-label`（i18n 文案，悬停提示与无障碍），按钮 `@click.stop` 防止触发行勾选；列宽按图标数取 60 / 90 / 120（1 / 2 / 3 个）。顶部工具栏只保留刷新与批量操作（如批量撤销）；移动端对应左滑动作。
  - `ScIcon` 图标名统一用 **snake_case 名称**（默认 Material Symbols 官方名，rounded / FILL 1 实心，路径表 `components/scMaterialIcons.js` 自动生成、勿手改）；Material Symbols 缺失的图标在 `ScIcon.vue` 的 `CUSTOM_ICONS` 手写，包括品牌类（`atomgit`/`github`/`gitee`/`qq`/`wechat`）、补充的 MDI 通用图标（`file_image`/`file_table`/`note`/`sticker_check`，源自 `@mdi/js` 24×24）与原 2048 图标（`game_2048`，1024 画布）。空心态用 `:filled="false"`（目前仅 `favorite`）；不要再新增旧 kebab-case 名，dev 模式遇到未知图标会 `console.warn`。
  - 色彩约定：主题色与强调色均由用户独立选择、全局统一生效（`palettes.js` 的 `paletteSeeds` / `highlightSeeds`，配置存 `ui.palette` / `ui.highlight`，桌面设置与移动「我的 → 外观」各一项；两色色相环最小夹角 < 60° 时禁用冲突项并在切换主题色时自动避让）。优先复用令牌，不要在页面里单独定义色值：`--sc-primary` / `--sc-on-primary` 是唯一主色族（顶栏、主按钮、选中态，旧 `--accent*` / `--brand*` / `--sc-secondary*` 已删除）；`--sc-highlight` / `--sc-highlight-soft` 为强调色（与主题色并列的分类高亮）；`--sc-error` / `--sc-warning` / `--sc-success` 等是固定状态语义色，不随换肤变化、不参与分类，只随明暗模式调亮度。同步日志两端图标口径一致：文件类型图标中「文件」用主题色、「目录」用强调色；同步方向图标中「下载」用主题色、「上传」用强调色（`.file-mark.doc/down` 用 `--sc-primary*`，`.file-mark.dir/up` 用 `--sc-highlight*`；移动端 `LogsView` 行图标与 `dirColor` 同规则）。仅图片/视频遮罩、扫码遮罩、游戏棋盘的固定功能色允许例外，需集中到 `tokens.css`（如 `--sc-immersive-bg`、`--sc-overlay*`、`--sc-on-image*`、`--sc-thumb`、`--sc-swipe-muted`、`--sc-favorite`、品牌色）。
  - 远端空间用 `useRemoteExplorer({ space })`，搜索通过 `key` 参数提交到后端；需要行尾操作列时传 `extraColumns`，只给支持的页面启用（如公共/设备空间，私密空间不加）。
- 远端文件预览：
  - 图片用 `remoteMediaUrl(id)`（`Vf` → `/Api/NasFile/Vf/{id}`），音频 / 视频用 `remoteDownloadUrl(id)`（`Df` → `/Api/NasFile/Df/{id}`）；两者都是服务端直链、不需 `Authorization`，不要下载到本地或做本地代理。本地文件用 `convertFileSrc`。
  - 跨端共享的 `openFile.js`、移动端 `RemoteSpaceView` / 文档库 / 音乐详情已按上面分流；桌面 `PublicView.vue` 沿用单一 `Vf` 地址，不要改 desktop。
  - 文本用 `remoteText(id)` 取内容交给 `TextViewerView`；未知类型弹确认框，确认后 `remoteOpen(id, name)` 下载到临时目录并调用系统默认应用。
  - 桌面 `ImageViewerView` 接 `images`（字符串或 `{ path, name }`）与 `default-index`；音频/视频查看器接 `src`/`name`，不传 `src` 时退回 `MediaView` 的目录浏览模式。移动端查看器在 `views/mobile/viewer/`，按 Nas.Android 独立实现，不复用桌面组件；移动端 `ImageViewerView` 在未放大时按系统配置 `ui.image_swipe`（`vertical` 默认上下 / `horizontal` 水平）选一个主轴滑动翻页（左滑或上滑下一张，首次超阈值锁定到配置主轴，另一方向不响应），放大后仍是拖拽平移，加载提示延迟 180ms 显示并带转圈、文件名与序号；配置在移动端「我的 → 一般设置 → 图片切换方式」用 `ScChoiceDialog` 选择，前端响应式状态在 `preferences.js` 的 `preferences.imageSwipe`，后端 `config.rs` 的 `AppConfig::normalized()` 收敛非法值。远端空间**列表**的更名 / 删除入口目前暂隐藏（方案待定）：桌面端工具栏 `v-if="false"`、移动端左滑仅留「详情 / 分享」；文件查看器（双端图片 / 音频）的删除按钮仍正常显示，底层 `remoteDelete` 与对话框逻辑保留便于恢复。查看器删除按钮本地与远端共用同一个 `ScDialog` 确认框（文案为「移入回收站」，不是不可恢复）：本地走 `localDelete()`（`local_fs::delete_file()`），远端走 `remoteDelete([resId])`；服务端 `NasResFileService.DeleteAsync` 是统一软删除接口（`DELETE /Api/NasResFile?ids=...`，只按 user_id + ids，不按空间分路由），所以前端命令与 API 都**不传 space**（三个空间 Service 已不继承 `NasResFileService`，旧 `/Api/NasRes{Space}` 的 DELETE 已失效）；远端条目只需 `resId` 即可删，相册等无 resId 的条目按钮隐藏，删除后列表页重新激活时刷新。桌面 `ImageViewerView` 同样有删除按钮（底栏 `trash` 图标 + `ScDialog` 确认，复用上述文案与两条删除接口），本地/远端判定同移动端：本地项 `local=true` 且有 `path` 走 `localDelete()`，远端项有 `resId` 走 `remoteDelete([resId])`；删除成功后组件内用 `deletedKeys` 立即隐藏该项、向上抛 `delete({item,index})` 让父层刷新列表（`FilePreviewOverlay` 转发，各桌面页绑 `load`/`loadRecent`/`performSearch()`；文档库直接绑 `load`），最后一项删完自动关闭查看器。删除后两端都保持当前索引不动、让原本的下一张顶上来继续展示（删到末尾没有后续才回退到新末位）；桌面端注意索引不能由 `list.length` 的 watch 重置回 `activeIndex`（该 watch 只在首次从空列表加载时定位，删除项时保留当前索引）。回收站预览传 `:deletable="false"` 禁用删除按钮（软删除对回收站项无意义）。桌面查看器加载提示与移动端同套：`currentSrc`（远端 http 重试追 `_reload` 时间戳）延迟 180ms 出 spinner + 文件名 + `n / total`，加载中压暗旧图，失败态可重试；`img` 以 `:key="currentSrc"` 重建播放 `ip-fade-in` 淡入，避免直接换 src 的硬切。移动端 `VideoPlayerView` 进入即沉浸全屏（自动 `requestFullscreen`，控件 3 秒自动隐藏，返回/失活退出并恢复竖屏），右下角按钮是横竖屏切换（`screen_rotation_alt`）：Android 走 `set_screen_orientation` → `DisplayPlugin.setOrientation`（横屏 `SENSOR_LANDSCAPE`、竖屏 `UNSPECIFIED`），其它平台降级到 `screen.orientation.lock` 或提示不支持。移动端远端空间文件分享走系统分享面板：点击行尾/左滑 `share` 弹 `ScActionSheet` 二选一，「分享链接」按默认规则（不限次数、7 天、无备注）调 `createShare` 后经 `system_share_text` → `SharePlugin.shareText` 发 `ACTION_SEND` 文本（非 Android 降级 `navigator.share` 或复制链接），「分享文件」经 `remote_download_to_cache` 流式下到 `cache_dir/share` 后由 `system_share_file` → `SharePlugin.shareFile` 以 FileProvider `content://` 发文件本体（绕过次数与有效期，文案需明示）；桌面端仍用 `FileShareDialog` 保留次数/有效期/备注表单。移动端图片查看器的分享按钮复用同一套：远端带 `resId` 的图片弹 `ScActionSheet` 选「分享链接 / 分享文件」，本地图片直接用 `system_share_file` 发原图（`SharePlugin.exposeFile` 在 FileProvider 路径受限时复制到 `cacheDir/share` 兜底），无 `resId` 的 http/asset 图片降级 `navigator.share({ files })`。
- 桌面端文件预览一律走 `composables/useFilePreview.js` + `components/FilePreviewOverlay.vue` 弹层（`ImageViewerView` / `TextViewerView` / `VideoPlayerView` 只作为弹层内部播放器，不注册「文件预览」标签页；`views/common/openFile.js` 在桌面端只记录访问历史、不调用 `goTo`）；移动端走 `views/common/filePreview.js` 的 `openFilePreview()` + `goTo(VIEWER_PAGE_KEYS[kind])` 查看器页面。相册各分组 Tab、首页/搜索、同步、远端所有入口口径一致，新增分组 Tab、信息侧栏或弹窗均不得另起预览实现，也不得在预览之外新建标签页。
- 双端照片查看器信息侧栏（`views/{desktop,mobile}/viewer/PhotoInfoSidebar.vue`）用 `ScTabs` 按「信息 / 标签 / 备注 / AI」分 TAB，AI 以 `disabled: true` 灰显占位，后续接入只加面板并去掉 `disabled`；标签/备注 TAB 按 `fileMetaCaps` 显隐，切照片保持当前 TAB，独立「照片信息」对话框与信息 TAB 内的 `photoAutoTags` 维持现状。桌面 `.ip-top` 横跨预览窗口全宽、只保留一个关闭按钮，侧栏在 `.ip-body` 内与图片区并排且不带独立标题栏；移动端侧栏同步去掉标题栏，在 TAB 行右侧保留唯一关闭按钮。侧栏用局部深色令牌覆写（主背景 `#1e222a`、变体 `#262c36`，比沉浸式预览底色 `#171a20` 略亮以形成层次），`ScTabs` / `ScInput` / 标签 chip / 按钮自动跟随；Teleport 到 body 的独立弹窗不受影响。备注 TAB 只做只读展示 +「编辑备注」按钮，点击打开备注对话框，保存成功后以 `remarkVersion` 触发侧栏刷新；所有照片界面（含查看器侧栏）与远端文件的备注统一在 `FileMetaDialog` 内编辑，由对话框「保存」按钮显式落盘，取消/关闭丢弃草稿。
- 相册照片的「文件路径」显示 `nas_res_file.path` 虚拟路径，由 Nas.Net `ImageAlbumHelper.FillFileInfoAsync()` 按 `res_id` 批量回填 `NasDocImageDvo.path`（覆盖 `NasDocImageService` 及日期/地点/人像/标签分组所有查询；相册表头回填以 `NasAppPhotoHeaderService` 为准），客户端读取 `photoPath ?? path` 并过滤 `http(s)://` 旧链接，不额外发请求；EXIF 改为信息 TAB 底部默认收起的折叠区（有 EXIF 才显示、标题带项数、展开按 key/value 逐行展示，切换照片自动收起；`parseExifFields()` 覆盖 `ExifData` 全部标量字段），无 EXIF 不占位；信息区同时保留独立的拍摄时间与修改时间行（修改时间优先取 `updateTimes`，否则 `formatDateTime(updateTime)`）。桌面与移动端所有预览入口统一按 `...row` 透传原始行全部字段（`path` 给播放器显示原图、`photoPath` 保留服务端虚拟路径，本地行取 `realPath || path`），切勿在构造 `viewerImages` / `entries` 时只挑 `{name, path, resId, local}`，否则信息侧栏会缺大小、修改时间、路径等字段。
- 绑定页协议/条款：`public/terms.html`、`public/privacy.html` 是这两份文档的唯一来源，随 `dist` 打进安装包，绑定页用 `.dialog` + 同源 `iframe` 弹层展示（离线可读，不走 BrowserView）；网站部署也应从这里取。只有帮助中心走 `browserOpen`。
- 绑定页扫码：二维码内容为 `服务地址;设备码;设备密码`（与网页端 `Scm.Vue` 设备页生成的格式一致），前端用 `jsqr` 在 canvas 上解码后只回填表单、不自动提交。服务端没有二维码下发与轮询接口，不要改成在线校验。
- 文案：所有界面文案必须走 i18n，`messages/` 下按「模块.功能.资源」三段扁平 key 组织，通用文案优先复用 `common.*`，支持 `{name}` 插值；新增 key 必须同时补 zh-CN / zh-TW / en 三份。后端返回的错误文案为中文，可直接展示。
- 发布版 CSP 与内联样式：`index.html` 带首屏兜底的内联 `<style>` / `<script>`，Tauri 打包时会解析资产并给 `script-src` / `style-src` 注入 `nonce`；按 CSP 规范，指令里一旦出现 nonce，`'unsafe-inline'` 即被忽略，而 nonce 无法作用于 `style="…"` 属性，于是发行包里 Vue 的 `:style` 全被拦（dev 走 `devCsp` 不复现，只在发行模式暴露）。因此 `tauri.conf.json` 的 `app.security` 必须保留 `"dangerousDisableAssetCspModification": ["style-src"]`，只关样式注入、脚本侧继续靠 nonce 加固；不要改成 `true`——那会让 `script-src 'self'` 下的首屏内联脚本失效。
- 对外文档：`README.md`（中文）与 `README.en.md`（英文）内容一一对应，改动功能、命令、平台支持或链接时两份一起更新；界面里新增的对外信息（官网、更新源、演示账户、群号）要在两份 README 体现。
- 网络传输层（客户端 ↔ 服务端 HTTP 请求体 / 查询参数 / 响应字段）一律 snake_case，见「后端约定」的跨端命名契约；camelCase 仅限 Tauri Rust → JS 内部 IPC 与 Vue 侧状态（历史 DTO 兼容保留）。
- `src/api/index.js` 在非 Tauri 环境会直接 reject（`api.client.previewOnly`），不要在视图里绕过它直接 `invoke`。
- 全局搜索入口：`views/common/docSearch.js` 是跨页面请求的唯一通道，`openSearch(keyword)`（顶栏）写入关键词、`openDocSearch(kind)`（首页搜索栏 / 文档库）指定分类，两者都递增 `docSearch.requestId` 后由 `openSearch` 自身或调用方 `goTo(search)`；桌面 / 移动 `SearchView` 一律 `watch(() => docSearch.requestId)` 消费请求，`onMounted` / `onActivated` 按 `handledRequestId` 补消费一次（覆盖「页签尚未挂载」）。不要退回「写 keyword + 激活时消费」的一次性信号——KeepAlive 下搜索页签已激活时 `onActivated` 不会触发。`performSearch` 用 `searchSeq` 丢弃过期响应；`loadFolderMap` 走 `ensureFolders()` 缓存 promise，不得在激活钩子里 `await` 阻塞搜索。
- 移动端左滑列表用 `ScList` → `ScSwipeRow` → `ScListItem` 三层组合：点击只绑 `ScSwipeRow` 的 `@click`（`ScListItem` 的 `v-bind="$attrs"` 会让重复绑定冒泡后触发两次），`@action` 收到 `action.key` 字符串而非对象，左滑行配 `:arrow="false"`；单例互斥状态与 `closeOpenSwipe()` 来自 `composables/useSwipe`；可发现性统一走 `ScSwipeHint` 一次性引导（`composables/useSwipeHint`：首次出现 `ScSwipeRow` 时延迟提示「左滑列表项可查看更多操作」，点「知道了」或自行完成左滑后写 `nas.swipe_hint_shown` 不再出现），行尾不常驻左滑提示图标，同步目录 `FoldersView` 行尾也仅保留启停按钮、日志/编辑统一走左滑；左滑按钮统一「图标 + 小字」上下排布（默认宽 68px，`ScSwipeRow` 内 `ACTION_ICONS` 按 `action.key` 集中映射，支持 `action.icon` 覆盖如同步目录「日志」用 `article`，`label` 兼作 `aria-label`/`title`），与行尾图标化口径一致；详见 `docs/ui-components.md` §3「组合」。
- 移动端上滑分页用 `ScLoadMore`（平台专属，与桌面 `ScTable` 对称）：`<ScLoadMore :loading="loading" :has-more="canLoadMore" :count="items.length" @load="loadMore" />`，组件内自持哨兵并调 `composables/useLoadMore`，页面不要再写 `ref="sentinel"` 或三行条件分支；`count=0` 时只留哨兵不显文案，`margin-tabbar` 等 class 经 `$attrs` 透传。点按钮加载与「一次列完」仍用 `mobile.css` 的 `.mobile-more` 全局容器，`ScList` 内建 `loading`/`empty` 是整体态，不要与尾部追加态混用；详见 `docs/ui-components.md` §3「平台专属」。
- 卡片型列表用 `ScList variant="cards"` + `ScCard flush` + **内部 button**（`ScCard` 是 div，按钮放内部才键盘可达，`:active` 反馈也写 button 上），行型列表才用 `ScListItem`；卡片圆角 / 描边 / 阴影归 `ScCard`，不要用 `:deep()` 把 `ScListItem` 改造成卡片。移动端便签 / 令牌 / 全部应用三页已收敛，不要手写 `<ul class="app-list">` / `div.mobile-card` 组合；非列表的纯卡片外壳用 `ScCard bare`（旧 `.mobile-card` 已删除，短信 / 待办 / 令牌 / 联系人 / 便签共 19 处已迁移，各页 `display:flex` 行卡片与 inline style 原样保留）；`ScList` 的 `loading`/`empty`/`#empty` 内建态优先于页面 `v-if` + `.ap-empty`。详见 `docs/ui-components.md` §3 / §4。
- 页内选项卡一律 `ScTabs`（`v-model` + `items: { key, labelKey, disabled? }`，`labelKey` 走 `$t`），不要手写 `.tabs/.tab`；`SyncFolderEditor` 的 4 个编辑标签页已收敛。需要 sticky / 覆盖容器样式时给组件传 `class` 经 `$attrs` 落到根 `.sc-tabs`，页面写 `:deep(.sc-tabs.xxx)` 覆盖（特异性高于组件自身 `.sc-tabs[data-v]`），不要改组件内部样式。
- 下拉选择一律 `ScSelect`（`v-model` + `items: { value, labelKey | label, disabled? }` 或默认 `<option>` 槽，`v-model.number` 自动转数字；原生 class / 事件透传至根 `<select>`），不要再直接写 `<select class="select">`；全项目 45 处原生 select 已收敛，详见 `docs/ui-components.md` §3「基础控件」。
- 筛选 / 枚举值切换一律 `ScSegmented`（胶囊式单选组，`v-model` + `items: { key, labelKey, disabled? }`，`labelKey` 走 `$t`，`key` 为 `null` 表示「全部」），页内选项卡一律 `ScTabs`；两者契约同构但形态不同，不要混用，也不要再手写 `.seg/.seg-item`。`v-model` 已同步更新状态，`@change` 里只放重新请求 / 表单联动等副作用、**不要再做相等守卫**（值已更新会被误判为未变化）。桌面待办状态筛选与 `SyncFolderEditor` 远端节点切换均已收敛，`main.css` / `mobile.css` / `SyncFolderEditor.vue` 的旧 `.seg*` 规则已删除；详见 `docs/ui-components.md` §3 / §4。
- 锚定弹出菜单一律 `ScPopupMenu`（`items: { key, labelKey, disabled? }`、`align="start|end"`、`@select`）：触发形态由页面指定，不传 `#trigger` 用内置 `more` 图标，自定义触发写 `<template #trigger="{ bind }">` 并给按钮 `v-bind="bind"`（含 `aria-haspopup` / `aria-expanded` / `disabled` / `onClick`，否则丢 ARIA）；`.sc-popup-menu__caret` 供文字触发按钮使用。`AppBarMenu.vue` / `ScOverflowMenu.vue` / `ActionMenu.vue` 已删除，6 个移动 app 页与桌面 contacts/sms 共 4 处下拉菜单已全部收敛，`app.css` 的 `.ap-menu*` 规则已清理。返回键（`useBackHandler`）、外部点击、Escape 收起由组件内聚，页面不要重复注册；弹出层 `z-index:95`（高于 `ScFullscreenDialog` 50、低于 `ScDialog` 100）。详见 `docs/ui-components.md` §3 / §4。
- 弹层统一用 `ScDialog`（`v-model:open` 或 `:open + @close`，按钮放 `#actions` 槽，返回键由组件内 `useBackHandler` 接管）。遮罩 `z-index:100`（高于 `ScFullscreenDialog` 50），保证全屏编辑器内的「未保存确认」能叠在上层；页面不要为同一弹层重复注册 `useBackHandler`。`DialogShell.vue` 已删除；全项目手写弹层骨架已全量收敛到 `ScDialog`（移动端
  `.ap-dialog*` 与桌面 / common `.dialog-mask / .dialog / .dialog-title / .dialog-actions` 均已删除）：
  `mobile.css` 只留 `.ap-field / .ap-input / .ap-select / .ap-textarea / .ap-hint`，
  `main.css` 只留 `.dialog-text / .dialog-input` 内容类。自定义宽度用 `width` prop，
  需覆盖卡片样式时把 `class` 经 `$attrs` 落到组件根再写 `:deep(.sc-dialog)`；
  表单提交用 `<form id>` + 按钮 `form="id"`，新增卡片型弹层一律用 `ScDialog`；
  桌面整屏侧边筛选 / 设置面板用 `ScDrawer`（`v-model:open` / `title` / `width` / `placement` /
  `#actions`，遮罩 `z-index:40`，关闭语义同 `ScDialog`），不要把抽屉骨架写在页面里。
  跨端共用的编辑内容组件（如 `SyncFolderEditor`）只负责内容布局交互，不自带弹层骨架、不做
  `isMobile()` 判断；桌面由 `ScDialog`、移动端由 `ScFullscreenDialog` 各自包装，内容组件用
  `defineExpose` 暴露 `requestClose` / `askDelete` 供包装方转发关闭与 appbar 工具按钮。
  只被单一页面引用的页面专属子组件直接并入该页（`mobile/local/FoldersList.vue` 已整合进
  `FoldersView.vue`），不额外建一层 props / emit 转接；**通用交互原语例外**：
  语义可跨页复用的选择 / 菜单类组件仍抽成 `Sc*` 标准组件（如 `ChoiceDialog` → `ScChoiceDialog`）。
- 模态单选（显示当前值）一律 `ScChoiceDialog`（`v-model:open` + `items: { key, labelKey | label, disabled? }` + `value` + `@select`）：组件只发 `select`、**不改值、不自动关窗、不做相等守卫**，异步写配置成功后再由页面更新值与关窗（失败回滚 + 报错）；`role=radiogroup/radio` + 方向键导航、全 sc 令牌、移动端 44px 行高由组件内聚，关闭语义交给内层 `ScDialog`，页面不要重复注册 `useBackHandler`。与 `ScSegmented`（内联筛选 `v-model` + `@change`）、`ScPopupMenu`（锚定动作菜单、选中即收起）分工，不要混用。`views/mobile/profiles/ChoiceDialog.vue` 已删除，移动「我的」页外观 / 主题色 / 界面语言 3 处已收敛。详见 `docs/ui-components.md` §3 / §4。
- 轻提示统一走 `composables/useToast`（`showToast` / `toastSuccess` / `toastError` / `usePageToast`），宿主为 `ScToast`（原 `ToastHost.vue`，已更名并 sc 化），由 `App.vue` 绑定页与 `DesktopLayout` / `MobileLayout` 各挂载一次；页面不要重复挂载，类名一律 `sc-toast__*`，配色用 `--sc-error/-success/-warning-*`。

## 后端约定

- 新命令：写在 `commands/` 对应业务模块（`#[tauri::command] pub async fn`，返回 `AppResult<T>`），在 `lib.rs` 的 `invoke_handler` 注册，并在 `src/api/` 添加封装后由 `index.js` 导出。跨进程一律传字符串 id，Rust 内用 `parse_i64` 校验。
- 创建窗口（`WebviewWindowBuilder`）的命令必须是 `async`：同步命令在主线程执行，在 Windows 上会因 wry#583 死锁，窗口空白且标题栏无响应。内嵌浏览窗口 label 为 `browser`，不在 capabilities 的 `windows` 里，远端页面因此拿不到任何 Tauri 能力。
- HTTP：仅 `api.rs` 发请求；服务端统一信封 `{ code, message, data, state? }`，成功码 `CODE_OK = 200`，鉴权头 `Authorization`。
- **网络传输层命名（约定）**：客户端 ↔ 服务端 HTTP 的请求体字段、查询参数键、响应 `data` 字段默认全部 `snake_case`（`header_id` / `res_id` / `tag_id` / `shoot_time`），兼顾 .NET / Java / Go / Python / Rust 等不同技术平台；`src-tauri/src/api/` 的网络 DTO 禁止 `#[serde(rename_all = "camelCase")]`，仅在反序列化侧用 `alias` 兼容旧服务端 camelCase；查询参数变更须前后端同批发布（服务端先补 `[FromQuery(Name = "xxx_yyy")]` 过渡）。Tauri Rust → JS 内部 IPC 与 Vue 侧状态沿用 camelCase，不受此约束；服务端 snake_case DTO 透传给 JS 时保持原字段名（如 `FileTagRef`）。完整契约见 `docs/spec/api-snake-case-contract.md`，后端改进计划见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md`（IMP-03）。
- 弹层显隐：`ScDialog` / `ScFullscreenDialog` / `ScActionSheet` 等统一用 `defineModel("open")`，调用一律写 `v-model:open="xxx"`（或 `:open` + `@update:open`），**不要写 `v-model="xxx"`**——会绑到 `modelValue` 且静默失效（按钮点击无响应、无报错）；封装弹层内部透传同样用 `v-model:open`。
- 锚定菜单统一用 `ScPopupMenu`，组件内置全应用互斥（同一时刻仅一个菜单展开，打开新菜单自动收起旧菜单）；照片网格等重复实例场景不要各自维护展开状态。
- 文件级「标签」与「备注」在列表菜单中拆成两项、各开独立窗口：`FileMetaDialog.vue`（双端各自实现）用 `mode="tags" | "remark"` 控制标题与内容，窗口状态统一走 `composables/useFileMetaWindow.js`（`tagsOpen` / `remarkOpen` 独立，备注只支持单文件）；照片信息另以独立对话框展示（双端 `PhotoInfoDialog.vue` 只展示解析信息、不内联标签/备注）；照片查看窗口改为信息侧栏（双端各自 `PhotoInfoSidebar.vue`），按信息 / 标签 / 备注 / AI 分 TAB 并随当前照片切换。标签窗口打开即拉取并展示已打标签，chip 的关闭按钮直接解除关联、不设「管理标签」入口，输入框与添加按钮用 `ScInputGroup`，下方字典推荐区标题为「快速标签」（全量字典过滤单文件已打标签与关键词后最多平铺 `QUICK_TAG_LIMIT=10` 个，超出以 `files.meta.moreTags` 提示「还有 N 个，输入关键字筛选」；添加后经 `focusInput()` 把焦点交回输入框，方便连续打标），不展示「仅修改元数据」提示；批量打标时隐藏「已添加标签」列表只保留输入与快速标签；`FileTagsEditor.load(silent)` 在添加/移除标签成功响应返回后以 `silent=true` 静默替换数据（不置 `loading`、不卸载 chips 容器，避免闪动），仅首次打开与切换照片显示加载态；备注窗口默认可编辑、组件内不放保存/取消按钮，由对话框底部「取消 / 保存」确认落盘（`FileRemarkEditor.save()` 显式调用，不再防抖/失焦自动保存；取消或关闭丢弃草稿，失败保留对话框）。查看器信息侧栏与原图区横向并排（桌面 `.image-player` / 移动 `.image-viewer` 均 `flex-direction: row`），侧栏停靠右侧不覆盖、不压扁图片区；相册选择态在卡片左上角用实心主色勾选框提示已选中。
- **多语言与状态返回（约定）**：面向多语言场景，后端（Nas.Net / Scm.Net 接口与 Rust `commands`/`api` 层）**只返回机器可读状态，不返回中文提示文本**。信封 `code` 仅表达业务成功/失败（200 成功，失败统一 1000），`state` 是唯一业务语义载体（`api.state.{模块}.{对象}.{原因}`），含保留鉴权键 `api.state.unauthorized` / `api.state.forbidden`；HTTP 状态只管传输层。新增或修改接口统一抛 `BusinessException(NasApiState.Xxx)`（`Scm.Net` 已将其合并进 `BusinessException`，按 `api.state.` 前缀自动填 `State`，不下发中文），Rust 侧返回 `AppError::Api("api.state.xxx")`；状态键集中在 `Nas.Common/NasApiState.cs`，前端在 `src/i18n/messages/common/{zh-CN,zh-TW,en}.js` 补三语文案，`src/utils/format.js::errorText` 按 `error.state` 本地化。历史中文异常与 `code = 401/403` 仅作旧服务端兼容回退，新代码禁止新增面向用户的中文异常文本。完整契约见 `docs/spec/api-state-contract.md`，后端改进计划见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md`（IMP-01）。请求体字段命名一律对齐服务端 DTO 的 snake_case（见 `docs/spec/album/spec.md` §6 的 camelCase 踩坑备忘）。
- **跨端非空数据返回（约定）**：需要多端互通的调用，成功响应 `data` 尽可能不返回 `null`——无返回值的写操作统一 `{}`，集合为 `[]`，计数/布尔为零值，单对象无匹配返回默认空对象或抛 `BusinessException(NasApiState.NotFound)`；`Scm.Net/Scm.Core/Configure/Filters/AopActionFilter.cs` 在统一包装处把 `actionData == null` 归一化为 `{}`，新写接口如需回写 ID 或影响行数应直接返回结构化对象。客户端 `api.rs::unwrap_envelope` 遇 `data` 缺失或为 `null` 返回状态键 `api.state.response.data_missing`，不再返回中文提示；服务端内部方法、`FileResult`、HTTP 204 与明确标注允许「无结果」的历史接口例外。完整契约见 `docs/spec/api-non-null-contract.md`，后端改进计划见 `D:/workspace/Git/Nas.Net/Docs/improvement-plan.md`（IMP-02）。
- Long 传输：服务端对所有 Long 型字段默认序列化为字符串传输（含雪花 id），以适配浏览器等应用对 64 位整数精度支持不足的问题；客户端反序列化必须兼容字符串与数字（见 `api.rs` 的 `de` 模块），新增接口不要只按 JSON 数字解析。
- Rust → JS 字段命名：`#[tauri::command]` 返回的 DTO 若服务端为 snake_case（如 `FileTagRef` 的 `tag_id` / `res_id`），**不要加 `#[serde(rename_all = "camelCase")]`**，否则序列化给 JS 后字段名与前端读取不一致，会静默造成并集合并、判重失效；需要兼容时只在反序列化侧加 `alias`。
- 布尔传输：服务端默认不使用 JSON `bool` 属性，布尔语义统一通过 `ScmBoolEnum` 数值表示（`0` None / `1` False / `2` True）；客户端请求与响应均按该枚举数值处理（见 `src-tauri/src/sync/model.rs` 的 `boolean` 模块），不要直接收发 `true/false`。
- 时间传输：服务端默认不支持日期类型属性，时间统一用毫秒级 Long 时间戳（Unix 纪元毫秒）交互；结合 Long 传输规则，响应中通常表现为毫秒时间戳字符串，客户端请求按毫秒时间戳发送、响应按字符串与数字兼容解析（见 `api.rs` 的 `de` 模块），不要收发 ISO 日期字符串。
- 数据目录与多实例：默认使用启动目录下的 `data`（`--app-data <path>` 或 `NAS_DATA_DIR` 可覆盖，见 `startup.rs`），`nas.db`、`info.json`、`config.json`、`logs/`、`backup/`（数据库迁移备份）全在其中，因此从不同目录启动即得到互相独立的一套状态；`data/instance.lock` 独占句柄保证同一目录只跑一个实例。已移除 `single-instance` 插件，不要再引入全局单实例限制。
- 数据库：表名统一 `nas_*`（设置表为 `settings`），字段命名与旧版客户端保持一致（snake_case）；时间戳（含 `modify_time`、`create_time`、`update_time`、`last_time`、`next_time`）统一为**毫秒**。例外：本地业务表主键 `id` 普遍由 `db::next_id()` 生成，是微秒时间戳（`/1000` 得毫秒），不是自增序号；`nas_log_file.id` 兼作排序键与 backup 版本过期依据，但它是**日志创建时刻**，不要当业务时间字段用。
- 本地优先同步表（便签 / 待办 / 令牌 / 音乐歌单等）统一约定：① 主键 `id` 由 `db::next_id()` 本地生成，`nas_id` 只在服务端 Push 成功后回填（0 表示未同步），关联字段一律存本地 `id`，只在推送/拉取时换成对应的 `nas_id`（拉取时父记录缺失要先落父再落子）；② 时间字段分工固定：`modify_time` 为业务更新时间（仅业务字段变化时改）、`update_time` 为数据库行写入时间（每次写都更新）、`sync_time` 为同步成功时间（Push/Pull 后写回），不要把远端 `update_time` 当业务时间用；③ 布尔语义在本地库同样用 `ScmBoolEnum` 数值（`0` None / `1` False / `2` True，字段为 `i32`），不新增 Rust `bool` 列（`nas_app_notes` 的 `pinned` / `archived` 是历史例外，新表不要跟随）；`row_delete` 仍是 0/1 删除标记，不套用该枚举。
- 同步路径与副本：
  - 本地虚拟路径统一以 `nas:/` 开头（`sync::model::VIRTUAL_TAG`），本地根目录下保留 `.nas/tmp`、`.nas/backup`（覆盖前备份，形如 `{nas_id}/{log_id}`，按各版本 `log_id` 时间独立过期）、`.nas/trash`（逻辑删除副本，平铺 `{nas_id}{ext}`）；两者语义与保留期独立，由 `clean_backup` / `clean_trash` 分别清理，与 `data/backup` 中的数据库迁移备份无关。
  - 副本键取服务端资源 id（`nas_log_file.res_id` = `nas_res_file.nas_id`）；服务端保证增量日志返回 `res_id`，不要再退回 `item.id`（那是服务端日志编号）。文件与目录台账命中旧行时都要回填 `nas_id`（move 失败连同删除标记一起回滚），否则清理按 `nas_id` 查不到台账。
  - 逻辑删除改 `s_delete` / `is_delete`（`is_delete = p_delete || s_delete`，目录子记录 `p_delete`），`row_status` 仅表示记录是否有效、保持 `ENABLED`；常规查询统一补 `IsDelete.eq(0)`。顺序固定为「查 / 补建台账 → 先标记 → 再 move」，move 失败必须回滚标记；PHYSICAL 删除仍物理删行，不留无副本台账。
  - 移入副本不改文件修改时间；`clean_trash` 以 `nas_res_file.update_time`（删除发生时刻，毫秒）为依据，用 `deleted_res_times(conn, folder_ids)` 一次载入 `(folder_id, nas_id) -> time` Map 避免逐条查库；台账必须按目录下推过滤，多个同步目录共用同一本地根时一起传 folder id。查不到台账或名字不可解析的副本直接删除；**副本删除失败时本轮不 purge**，返回 false 让下轮重试。同批 `purge_deleted_res(conn, folder_ids, cutoff)` 只清指定目录的过期行；`clean_backup` 不查 DB、不依赖文件系统 mtime，顶层 `{nas_id}` 容器绝不参与时间解析。两份清理都要保留系统时钟跳变保护。
  - 清理触发：`scheduler` 用独立的 `clean_day` 记账，放在全量扫描**之前**（扫描失败当天仍重试）；删除同步目录配置时由 `sync_folder_delete` 调 `purge_folder_nas` 清掉该 root 的 `.nas`，否则该目录再无触发点。
  - 本地原始文件过期清理（`download::clean_local_files`，仅在仅上传 + 增量且开启 auto_clean 时触发）成功后连同该文件的台账行一起摘除，不留下指向已删文件的「幽灵行」——否则切到双向同步后会被全量扫描判成用户删除并上传。删除顺序固定为「先摘台账 → 再删文件 → 失败回滚台账」：失败窗口必须朝「行没了、文件还在」的方向倒，后者只会让文件被当成新文件重传一次，服务端按路径幂等更新（同 id）不会产生重复资源；删文件失败时补回台账，保留已清理候选状态供下轮重试，不要留下「文件没了、行还在」的不一致态。后续切到可下载模式后，远端扫描会因 `find_res_child` 缺失走插入分支，自动把文件下载回来。
  - 服务端返回的远端路径包含空间目录前缀（如 `/Public/...`、`/Devices/...`、`/Secret/...`），转虚拟路径必须用 `paths::remote_to_virtual(path, folder.remote_path)` 去掉同步目录前缀，不要直接 `normalize_virtual`。
  - 远端路径与本地路径之间只通过 `sync::paths` 的 `to_virtual` / `to_native` / `to_remote` 转换。
  - 目录选择器的展示路径必须沿用用户选中的原始写法：`checked_path` 的 `canonicalize` 结果只用于访问校验，Windows 上会带 `\\?\` 前缀并还原磁盘大小写；`local_fs::list_with_display` 负责把规范路径映射到展示路径。配置读写与 `sync::paths::native_root` 不做旧 `\\?\` 路径兼容。
- 删除本机文件统一走 `local_fs::delete_file()`（前端经 `local_delete` 命令 → `localDelete()`）：先 `checked_path(..., false)` 校验白名单，文件不存在时幂等返回成功（不抛异常），只删普通文件、不递归删目录；后续新增的删除功能默认调这个接口，不要在各处直接 `std::fs::remove_file`。同步引擎内部按台账顺序删除的链路（`download.rs` 等）保留自己的实现，不走此处。
- 同步引擎：`scheduler` 常驻后台按 tick 调度，`watcher` 监听本地变更（去抖 + 抑制窗口，自身写入不会回传；宽限期内 mtime 再变化按用户修改放行；单路径 rename From/To 要配对，不能退化成删+建），下载/上传按批处理与分块（默认批 20、块 5 MB），失败最多重试 `MAX_RETRY` 次。日志领取必须 CAS（`mark_log_doing` 返回是否领到），重新同步只针对终态（`handle = DONE`）记录；日志删除与按时间清理都排除 `RUNNING`（同步中），其余状态（待处理 / 暂停中 / 已完成）都可以清理。增量日志分页固定用 `folder.log_id` 作请求锚点，循环内推进的 cursor 只在最后写回，超限不写游标。下载成功后由 `download::process` 返回实际写盘路径并用 `local::remember_paths` 回写内存快照（含 `create_dir_all` 新建的父目录）；增量扫描命中台账（`nas_res_file`）且 `size` / `modify_time` 未变时也不得再入队上传。两道防线缺一不可，否则刚下载的文件会被父目录事件触发的扫描判为新增并回传；`full_scan` 与 `apply_created` 的判定必须一致。远端恢复目录只写顶层一条 `opt = RESTORE` 日志，`download` 侧要用 `remote::scan_subtree` 展开子树（先按 `res_id` 回填目录台账的 `nas_id`），否则本地只会留下空目录。修改这些行为时同步检查 `download.rs` / `upload.rs` / `transfer.rs`；改清理或删除行为时另查 `scheduler.rs` / `commands/sync.rs` 的触发点。
- 传输：`Transfer` 的并发上限由 `limit + active` 控制（不要按 `available_permits()` 调参）；一次传输内分片大小取快照，不能循环中重读。Range/206 响应必须严格等长，SHA-256 摘要缺失或格式不符直接拒绝；分片失败要 abort 其余任务并清理 temp/chunk 目录。
- 网络与日志：请求日志不输出 URL 查询串与 userinfo，带鉴权的请求同时标注 `Authorization` 头存在（值脱敏为 `***`，不落盘令牌/验证码）；开发环境（Debug 构建或 `NAS_ENV=development`）默认允许请求日志输出原始 `Authorization` 头值，`redact` 同步跳过该字段脱敏；`NAS_LOG_RAW_AUTH` 显式设置时优先，`=1`/`true`/`yes`/`on` 强制开启，`=0` 强制关闭——原始值含终端/用户验证码与令牌哈希，仅本地排查用，生产勿开；外部响应原文不进错误链（会落库并回前端）；`sync::logger` 有界队列、级别过滤、批量 flush 与轮转，日志目录默认最多保留 5 个文件（超出自动删除最旧文件，`NAS_LOG_KEEP_FILES` 可覆盖，设为 0 表示不限制），新增日志调用仍由它统一脱敏。Android 后台同步由 `__nasSync` JS Bridge 驱动前台 Service，直链 Vf/Df 需要 WebView 放行混合内容，自签 HTTPS 依赖用户安装的 CA。
- 媒体与大文件：不要新增“下载到本地再预览”的逻辑；预览走流式地址，只有“用系统应用打开”才落到系统临时目录。

## 代码风格

- 注释与提交说明使用中文；只为不直观的逻辑写注释，不复述代码。
- 视图内样式使用 `<style scoped>`，颜色/边框/字号优先使用 `:root` 变量（`--panel`、`--border`、`--muted`、`--sc-primary` 等），避免硬编码色值。
- 修改尽量小而聚焦：不顺手重构无关代码，不新增未使用的抽象。

## 提交前检查

1. `npm run build` 通过。
2. `cd src-tauri; cargo check` 无新增告警。
3. 涉及同步 / 路径 / 时间 / 数据库时执行 `cargo test --lib`。
4. 涉及 Rust 命令、插件权限或数据库迁移时，重启应用做一次手工回归。
