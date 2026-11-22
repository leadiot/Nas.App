# Nas.Net 桌面端迁移计划

> 目标：将 Windows WPF 客户端（Nas.Wpf + Nas.Net）迁移为 Tauri 2 + Rust + Vue 3 的跨平台桌面端，协议与本地数据保持兼容。
> 状态日期：2026-11-21

## 1. 现状与目标

| 项 | 原客户端 | 新客户端 |
| --- | --- | --- |
| 外壳 | WPF（.NET / Windows 专有） | Tauri 2（Win / macOS / Linux） |
| UI | XAML + Dvo 绑定 | Vue 3 + 组合式状态 |
| 业务 | Nas.Net（约 17.3k C#） | Rust 模块（按功能拆分） |
| 网络 | Scm.Client（HttpClient） | reqwest + 统一签名头 |
| 本地库 | SqlSugar / `scm.db`（版本 9） | SeaORM / SQLite（表结构对齐） |
| 同步 | NasFolderSync 等（约 8k 行） | Rust 异步任务 + 定时器 |

已完成：Tauri 骨架、窗口配置、配置读写、SQLite 初始化、命令注册、左侧导航 + 多页签、占位页面；P1 核心基础层（会话持久化、鉴权客户端、绑定/刷新/登出、目录映射表）已完成。

## 2. 关键契约（迁移必须保持一致）

- API 前缀：`http://{host}/Api`，文件前缀：`http://{host}/Data`
- 鉴权头：`Authorization: Terminal {base64(terminal_id:terminal_codes:user_id:user_codes:unix_time:md5(前串:access_token))}`
- 响应信封：`{ code, message, data }`，`code == 200` 为成功
- 设备绑定：`POST /Terminal/Bind`，参数 `types`（Windows=20）、`codes`、`pass`、`mac`、`os`、`dn`、`dm`
- 令牌刷新：`POST /Terminal/Refresh`，参数 `terminal_id`、`access_token`、`refresh_token`
- 会话文件：`{data_dir}/info.json`，续期规则为到期前 5 分钟标记待刷新
- 初始化目录：`GET /NasFolder/Init`
- 文件接口：`/NasFile/Check/{id}`、`/NasFile/Chunk`、`/NasFile/Merge/{id}`、`/NasFile/File`、`/NasFile/Vf/`、`/NasFile/Df/`
- 远端目录：`/NasResPublic/Pages`、`/NasResSecret/*`、`/NasResDevices/*`、`/NasResTrash/*`
- 同步接口：`/NasFolder/Init`、`/NasFolder/File`、`/NasFolder/Hash`、`/NasFolder/Folder`、`/NasFolder/Log`、`/NasFolder/LatestLogId/{id}`

## 3. 阶段计划

### P0 环境基线（阻塞中）

- 安装 VS Build Tools 的「使用 C++ 的桌面开发」工作负载（当前机器只有 VS 18 Community，无 VC 工具与 Windows SDK，`link.exe` 缺失）
- 验收：`cargo check` 通过；`npm run tauri dev` 弹出主窗口

### P1 核心基础层（已完成）

- `session.rs`：`TerminalInfo` 读写 `info.json`、过期计算、登出
- `api.rs`：URL 拼接、鉴权头、统一信封、`/Terminal/Bind`、`/Terminal/Refresh`
- `platform.rs`：客户端类型（Windows=20 / macOS=40 / Linux=30）、MAC、设备名、系统描述
- 本地表 `nas_cfg_config`（`name -> value`）及查询命令 `folder_config_list`
- 命令：`terminal_status`、`terminal_bind`、`terminal_refresh`、`terminal_logout`
- `AppState` 增加共享 `reqwest::Client`（300 秒超时）
- 验收：绑定后可落盘 token；重启读取会话；刷新与登出可用；错误信息可读

### P2 登录与设备绑定界面（进行中）

- 已实现：绑定页（服务地址 / 12 位设备码 / 16 位设备密码）、启动分流（loading / bind / ready）、自动刷新令牌、退出登录
- 已实现：绑定成功后调用 `/NasFolder/Init`，把 `name -> id` 写入 `nas_cfg_config`
- 已实现：菜单与页签循环依赖修复；浏览器验证绑定页正常渲染、无控制台错误
- 待实现：`OperatorWindow` 账号密码 / OIDC 登录（原客户端仅在 `LoginMode=Operator` 时启用）
- 待联调：真实服务端绑定链路（当前构建环境缺少 MSVC 链接器，Rust 侧尚未编译运行）
- 验收：绑定与免登录链路可用；三种登录方式可用；错误提示与原客户端一致

### P3 主框架与文件浏览

- 导航补齐：目录管理、同步日志、本地目录、远端（设备/公共/私密/回收站）、系统配置、关于
- 本地目录：Rust 文件系统 API + 系统目录选择器
- 远端目录：分页浏览、上传/下载、新建/重命名/移动/删除
- 私密空间：口令状态/校验/设置；回收站：列表/恢复/清空
- 验收：文件操作闭环，路径与展示规则一致

### P4 同步引擎（风险最高）

- 迁移 `NasFolderSync`（661 行）、`NasLocalSync`（1638 行）、`NasRemoteSync`（1862 行）、`NasWatcher`（263 行）、`NasUploader`（255 行）、`NasDownloader`（205 行）
- 能力：变更监听、长轮询、分片上传/下载、断点续传、冲突策略、删除策略、周期调度
- 验收：双端一致性用例集（新增/修改/删除/冲突/断网恢复）全部通过

### P5 同步日志与目录管理

- 日志表 `nas_log_file` 的查询、筛选、重试、清理
- 目录配置 `nas_cfg_folder` 的增删改查与启停
- 验收：日志与目录配置可完整管理

### P6 辅助功能

- 笔记、文本编辑器、GTD、任务、图片查看器、音视频播放（优先 HTML5，必要时 libmpv）、内嵌浏览器
- 已完成：笔记（本地 `nas_note`）、文本编辑器（本机文件读写），见 `docs/spec/p6-notes-editor/`
- 已完成：GTD 待办（本地 `gtd_task`，状态筛选/切换、过期高亮），见 `docs/spec/p6-gtd-tasks/`
- 已完成：图片查看、音频播放、视频播放（本地目录 + HTML5），见 `docs/spec/p6-media-viewers/`
- 已完成：内嵌浏览器（独立浏览窗口），见 `docs/spec/p6-browser/`
- 说明：「任务」与 GTD 待办合并实现，不单独建模块
- 待完成：无（P6 范围）
- 验收：各功能在三大平台可运行

### P7 桌面集成与发布

- 托盘、单实例、开机自启、自动更新、安装包与签名
- 已完成：托盘、单实例、开机自启（配置页开关），见 `docs/spec/p7-desktop-integration/`
- 已完成：自动更新接入（`tauri-plugin-updater` + `tauri-plugin-process`，配置页手动检查、启动静默检查）
- 已完成：发布配置 `src-tauri/tauri.release.conf.json`（开启 updater 产物、NSIS 打包）
- 待完成：自动更新端到端验证与安装包签名，需发布环境提供更新源、minisign 私钥与 Windows 证书
- 验收：三个平台安装包可安装、升级、卸载

## 4. 数据迁移

- SQLite 表结构对齐 `NasDbHelper` 版本 9：`nas_cfg_config`、`nas_cfg_folder`、`nas_res_file`、`nas_log_file`
- 支持导入旧 `scm.db`（只读复制后升级），字段类型按 SqlSugar 映射转换为 SeaORM
- `info.json` 可直接复用（字段名保持一致）
- `nas_cfg_config` 由 `/NasFolder/Init` 重建，无需人工迁移
- 已完成：首次启动自动探测旧版 `scm.db`（文档目录、常见安装目录，可用 `NAS_LEGACY_DB` 指定），只读快照导入并按实体重建 `nas_res_file`/`nas_log_file`，同时复用 `info.json`

## 5. 技术映射

| 原实现 | 新实现 |
| --- | --- |
| ScmClient / ScmTerminal | `api.rs` + `session.rs` |
| SqlSugar | SeaORM（SQLite） |
| NLog | 待定：`tracing` + 文件输出 |
| WPF MediaElement | HTML5 video/audio |
| WebView2 | Tauri 内嵌窗口 |
| 托盘 / 单实例 / 自启 | `tauri-plugin-tray`、`tauri-plugin-single-instance`、`tauri-plugin-autostart` |
| 自动升级 | `tauri-plugin-updater` |

## 6. 风险与对策

| 风险 | 影响 | 对策 |
| --- | --- | --- |
| 缺少 MSVC 工具链 | Rust 无法编译 | P0 先补齐，未补齐前只做可静态校验的改动 |
| 同步引擎体量大 | 迁移周期长、回归难 | 先固化协议与用例，再按「上传 → 下载 → 冲突 → 调度」切片 |
| 私密空间口令逻辑 | 安全相关 | 先复刻状态机，再补测试 |
| 平台差异（路径/文件名/MAC） | 行为不一致 | 统一封装 `platform.rs`，按平台实现 |
| 播放器能力 | 格式支持下降 | 优先 HTML5，必要时引入 libmpv |

## 7. 每个改动的验收基线

- 前端：`npm run build` 通过
- 后端：`cargo check`（环境就绪后）+ `cargo clippy`
- 手工冒烟：首页信息、配置读写、会话绑定/刷新/登出
- 迁移期间不改动原 WPF 工程，保持可对照
