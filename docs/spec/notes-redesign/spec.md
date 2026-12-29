# 便签功能全局重设计规格说明

## 定位与背景

便签定位收敛为「随手速记」：打开即写，写作区优先。

原数据模型中的 `folder / source / source_id（旧名 res_id） / os_params / color / reminder_time / priority / archived` 等属性，最初是为了兼容安卓系统便签并实现系统便签备份与完整迁移恢复。当前**读取不到系统便签**，该目标已不成立。但 `nas_app_notes` 与 `/NasSyncNotes/Push|Pull` 仍是桌面、Android、服务端三端共用契约，因此采用「**协议不动、兼容字段透传、界面极简**」的收敛策略，而非删表改协议。

## 已确认口径

| 项 | 结论 |
| --- | --- |
| 一级侧栏 | 筛选侧栏移除，不做独立折叠开关（列表开关收进「更多」菜单）；桌面主区为「便签列表 + 编辑器」两栏（列表栏弹性限宽、可折叠，极窄窗口改抽屉），移动端为便签流 + 全屏编辑器 |
| 全部 / 仅看置顶 | 收进「更多」菜单，列表头部与移动端小屏不再有分段筛选控件；选中项显示 ✓，筛选状态按设备记忆在 `scm_config`（键 `notes.onlyPinned`） |
| 默认格式 | 纯文本（`types=1`），编写时按需切换富文本 HTML（`types=2`）或 Markdown（`types=3`），切换时做内容兼容转换 |
| 归档 | 当前未使用，UI 零露出；字段保留原样透传 |
| 可见属性 | 正文、标题、置顶、目录；标题可手动编辑（≤256 字符），留空时由正文首行自动回填并兜底「未命名便签」，满足服务端 `[Required]`；置顶统一用图钉图标（`ScIcon` `push_pin`，实心 `PushPin` = 已置顶、空心 `PushPinOutline` = 未置顶），不再使用星标字符 |
| 同步与备份 | 收进「更多」菜单：手动同步、「从文件导入」与「导出为文件」；桌面端导入 / 导出均走系统原生文件对话框——导入用 `open` 选文件路径并经 `textRead` 解析 JSON，导出用 `save` 在格式下拉中选择 JSON / Markdown / TXT 并选路径、按最终路径扩展名生成内容后 `textWrite` 落盘；移动端沿用浏览器文件输入（选中文件后二次确认文件名再导入，取消不报错）与下载格式弹层；导出成功后 toast 显示保存路径（`Download/notes_<日期>.<格式>`）；列表不显示「未同步」徽标 |
| 目录 | 服务端建立 `scm_sys_notes_cat` 目录主档独立同步目录名与颜色（客户端本地表仍名 `nas_app_notes_cat`）；**目录名按用户唯一、颜色随目录**，同名不同色不允许存在；目录变更在线直连 `/NasSyncNotesCat/Push` 并以服务端 `nas_id` 落本地，非联网禁止创建/修改；便签 `cat_id` 存目录 `nas_id`，`folder` 仅作安卓兼容字段透传 |
| source / sourceId 口径 | 便签、联系人、短信的 `source`（来源**品牌代码**：`nas` / `xiaomi` / `oppo` / `huawei` 等，不同品牌对三类数据的属性定义不同，直接创建为 `nas`）与 `sourceId`（来源系统真实 ID，恢复时用于更新指定系统 ID，以区别于文件 `resId`）恢复为顶层字段，不写进 `os_params`、不双写；Pull 以顶层为准，仅历史原生数据在 `os_params` 中时兜底读取 |
| OS 属性口径 | 其余与操作系统相关且应用本身不支持的属性，一律只放 `os_params` 字符串字典，不占 Push 顶层、不双写；Pull 保持 `os_params` 优先、顶层兜底 |

设计稿：Ardot「便签功能全局重设计 · 双端布局与交互提案」 https://ardot.tencent.com/file/763149008332595

## 目录模型与同步

### 服务端（Scm.Net 框架 + Nas.Net）

- `ScmDbHelper.VER` 13 → 14 → 15，`DATE = 2026-12-29`：两份 `scm-init.sql` 与两份 `scm-upgrade.sql` 追加 `Ver:14`，建 `scm_sys_notes_cat` 表及 `IDX_scm_sys_notes_cat_sync_time` / `IDX_scm_sys_notes_cat_id` 索引，并把 `scm_sys_notes_terminal` / `scm_sys_contacts_terminal` / `scm_sys_sms` 三张表的 `res_id` 列改名为 `source_id`；`Ver:15` 合并同用户存量同名目录（保留 `id` 最小的一条并把其下便签 `cat_id` 归到保留目录、推进 `sync_time`），建部分唯一索引 `IDX_scm_sys_notes_cat_user_name (user_id, namec) WHERE row_delete = 0`。
- `NasSyncNotesCatService.CreateCat` / `UpdateCat` 按 `user_id + namec`（排除 `row_delete=YES` 与自身 `id`）查重，同名抛 `BusinessException("目录名称已存在！")`；名称统一 `Trim()` 后落库，删除目录沿用原名不参与查重。
- 便签目录主档归属 Scm.Net 框架：`ScmSysNotesCatDao`（`[SugarTable("scm_sys_notes_cat")]`，命名空间 `Com.Scm.Sys.Notes`，继承 `ScmUserDataDao, ISyncDao`）替代原 Nas.Net 的 `NasAppNotesCatDao`。`SyncAppNotesCatDto`（`name / color / od / terminal_id`，继承 `NasSyncDataDto`）与 `NasSyncNotesCatService` 留在 Nas.Net，动态 WebAPI 暴露 `/NasSyncNotesCat/Pull|Push`；按 `user_id` 共享目录，LWW + 标记删除；删除目录时级联把其下 `scm_sys_notes.cat_id` 归为 `ScmEnv.DEFAULT_ID` 并推进 `sync_time`。
- `NasDbHelper.VER` 20 → 21 → 22，`DATE = 2026-12-29`：两份 `nas-init.sql` 移除旧 `nas_app_notes_cat` 索引并补目录名唯一索引；两份 `nas-upgrade.sql` 的 `Ver:20` 收敛为说明，`Ver:21` 幂等确保 `scm_sys_notes_cat` 存在，将曾由 `Ver:20` 创建的存量 `nas_app_notes_cat` 目录迁入并删除旧表与旧索引；`Ver:22` 与 Scm.Net `Ver:15` 同口径合并存量同名目录并建唯一索引，保证无论由哪个 DbHelper 升级都收敛到同一约束。
- `SyncAppNotesDto` 增加独立字段 `public long cat_id`；`NasSyncNotesService.UpdateNotes` 将非法 `cat_id` 归一为 `ScmEnv.DEFAULT_ID`（`1000000000000000001`），Create 路径由 `ScmSysNotesDao.CheckNotNull()` 归一。
- `Scm.Net` 的 `source` 字段注释统一为品牌代码口径（默认 `nas`），`ScmSysNotesService` / `ScmSysContactsService` / `ScmSysSmsService` 的 `SOURCE_WEB` 常量值由 `"Nas.Web"` 调整为 `"nas"`。
- `folder` 保留原字段不解释，避免影响 Android 系统便签兼容。

### 客户端本地库（Nas.App）

- `DB_VER` 31 → 32 → 33 → 34，`DB_VER_DATE = 2026-12-29`。
- `from < 32` 迁移：建 `nas_app_notes_cat` 表（客户端本地表名不变，仅服务端目录主档归属 Scm.Net 的 `scm_sys_notes_cat`）；`nas_app_notes` 增加 `cat_id bigint DEFAULT 0`；`from < 12` 的历史迁移 INSERT 显式补 `cat_id = 0`。
- `from < 33` 迁移：`nas_app_notes` / `nas_app_contacts` / `nas_app_sms` 三张表的 `res_id` 列改名为 `source_id`（与文件资源 `res_id` 区分）。
- `INDEX_SQL` 新增 `IDX_nas_app_notes_cat_id`、`IDX_nas_app_notes_cat_sync_time`。
- `nas_app_notes_cat` 字段：`id / name / color / od / nas_id / modify_time / row_delete / sync_time / sync_handle / sync_result / sync_message / row_status / create_time / update_time`。`color` 为预设色板 hex（`#6BA8A0` 等），空串表示无色条。
- **目录名唯一**：`from < 34` 迁移合并存量同名目录（保留 `id` 最小的一条，重复目录标逻辑删除、便签改挂保留目录的 `nas_id` 并标待同步），`INDEX_SQL` 建部分唯一索引 `IDX_nas_app_notes_cat_name (name) WHERE row_delete = 0`；`save_note_cat` / `find_active_cat_by_name` 与 `note_cat_save` 前置同名校验，`apply_remote_note_cat` 遇多设备并发同名目录时以远端为准、本地旧目录标删并迁移便签。`reset_notes_cat_id` 兼容本地目录 id 与服务端 `nas_id` 两种历史口径。
- 客户端把 `ScmEnv.DEFAULT_ID` 与 `<= 0` 统一归一为 `0`（未分类）。

### 命令与同步

- 新增命令 `note_cat_list / note_cat_save / note_cat_delete`；前端 `src/api/index.js` 对应 `noteCatList / noteCatSave / noteCatDelete`。
- **目录在线直创**：`note_cat_save` / `note_cat_delete` 先 `require_terminal` 再调用 `/NasSyncNotesCat/Push`，网络失败直接返回「目录操作需要联网」错误，绝不在本地生成无 `nas_id` 的记录；拿到服务端返回值后用 `apply_remote_note_cat(..., true)` 落库，本地 `nas_id` 即服务端雪花 ID。目录删除同样走 Push（`row_delete=YES`），由服务端与本地共同把名下便签 `cat_id` 归 `0` 并标记待同步。
- `NoteItem.cat_id` 以字符串返回、前端全程按字符串传递（避免 19 位雪花 ID 精度丢失）；`NoteInput.cat_id` 兼容数字与字符串，`0 / "" / null` 归未分类。
- `note_sync` 顺序：上传待同步便签 → 按 `notes.cat.remote_time` 增量拉取目录 → 按 `notes.remote_time` 增量拉取便签。目录变更已在线提交，不再有本地待上传目录队列。
- **服务端同步主键口径**：`SyncAppNotesDto.id` / `SyncAppContactsDto.id` / `SyncAppSmsDto.id` 为客户端本地编号，与服务端主表主键（`ScmSysNotesDao` / `ScmSysContactsDao` / `ScmSysSmsDao`）不同；`Clone` 回写主表实体时必须保留原 `id`，否则 `UpdateAsync` 按错误主键更新落空、上传仍返回 Accepted 但主表停留旧内容。便签 / 联系人 Pull 返回的 `nas_id` 与 `sync_time` 必须以终端表 `scm_sys_notes_terminal` / `scm_sys_contacts_terminal` 为准，与 Push 的 `nas_id` 查找及 `sync_time` 增量过滤保持同一口径，避免增量拉取生成重复记录或用旧内容覆盖本地。

## source / sourceId 与 OS 属性透传规则

`source` 与 `sourceId` 在三类同步中均恢复为顶层字段（HTTP 线协议 `source` / `source_id`，Tauri IPC、前端与 Android 桥接层 `source` / `sourceId`），**不双写到 `os_params`**：

| 字段 | 口径 |
| --- | --- |
| `source` | 内容来源**品牌代码**，开放集合（与服务端 `[StringLength(16)]` 对齐），如 `nas` / `xiaomi` / `oppo` / `vivo` / `huawei` / `honor` / `samsung` / `oneplus` / `realme` / `meizu` / `apple` / `microsoft` / `google` 等；应用内直接创建统一为 `nas`，系统导入按设备品牌记录（Android 桥接层传 `Build.MANUFACTURER`）。不同品牌对便签、联系人、短信的属性定义可能不同，品牌代码用于区分属性 schema，其余品牌属性放 `os_params`；空值、仅有操作系统名的泛化值（`android` / `System Contacts` / `System Sms`）及非法自由文本均归 `nas`，常见 ROM / 系统 / 历史名称映射到品牌代码（`MIUI Notes` → `xiaomi`、`ColorOS` → `oppo`、`iOS` → `apple`、`Windows` → `microsoft`） |
| `sourceId` | 来源系统中的真实 ID（如 Android 便签 / 短信 `_ID`、通讯录 `contact._ID`），配合 `source` 唯一定位来源记录，用于恢复到原系统时更新指定系统记录而非新建副本；Nas.App 直接创建且尚无系统 ID 时可为空（联系人 / 短信沿用本地稳定编号）。旧名 `resId` 已全部更名，避免与文件资源 `resId` 混淆 |

Pull 解析：`source` / `sourceId` 以顶层为准，仅顶层为空且历史原生数据写在 `os_params` 时回退读取 `source` / `sourceId`；其余 OS 属性仍按 `os_params` 优先、顶层兜底。Push 组装：顶层取自本地 `source` / `source_id`，`os_params` 不再包含 `source` / `sourceId`。客户端 Pull DTO 与前端导入导出已移除 `resId` / `res_id` 兼容别名，仅保留 `sourceId` 的 camelCase 兼容；本地 `db` 层通过 `api::app_source::normalize` 统一把来源归一为品牌代码（空值默认 `nas`）。
服务端 `SyncAppNotesDto` / `SyncAppContactsDto` / `SyncAppSmsDto` 的顶层来源编号统一为 `source_id`，已移除 `res_id` 兼容字段与同步服务中的双向归一 / 回填逻辑；Pull / Rejected 响应仅回填 `source_id`。Scm.Net 的 `scm_sys_notes_terminal` / `scm_sys_contacts_terminal` / `scm_sys_sms` 三张表 DAO 属性与数据库列已由 `res_id` 更名为 `source_id`（`ScmDbHelper.VER` 14），Nas.Net 同步服务直接读写 `source_id`；文件资源等其它 long 型 `res_id` 不受影响。客户端本地库 `DB_VER` 32 → 33 同样将三张表的 `res_id` 列改名为 `source_id`。

其余以「本应用界面是否支持」划线，应用本身不支持的系统属性一律只放 `os_params`（`Dictionary<string,string>`），不占 Push DTO 顶层、不双写：

| 模块 | Push 顶层（应用支持） | 收进 `os_params`（应用不支持） |
| --- | --- | --- |
| 便签 | `client / types / title / content / cat_id / pinned / source / source_id` + 同步通用字段 | `folder / color / dateCreated / dateModified / reminderTime / archived / priority` |
| 联系人 | `name / first_name / middle_name / last_name / name_prefix / name_suffix / nickname / company / title / department / website / note` + `phones / emails / addresses / im_address / dates / source / source_id` + 同步通用字段 | `photoUri / photoThumbUri` |
| 短信 | `type / address / body / date / source / source_id` + 同步通用字段 | `deliveryDate / person / thread_id / protocol / read / status / seen / subject / serviceCenter / locked / errorCode / dateSent / creator / priority / replyPathPresent / lockedAs` |

服务端 `[Required]` 字段（`SyncAppNotesDto.title`、`SyncAppContactsDto.name`、`SyncAppSmsDto.address/body`）与 Android 端主表核心字段均保留在顶层，不挪入 `os_params`。

## 双端交互

- 桌面便签列表栏弹性限宽：`clamp(240px, 26%, 320px)`，与编辑器间距 12px；窗口 ≤1000px 时收窄为 `clamp(200px, 28%, 260px)`、间距 8px 并隐藏摘要行，保证编辑区始终占主要宽度。「更多」菜单提供列表展开 / 折叠项（窄屏为「便签列表」），状态按设备记忆在 `scm_config`（键 `notes.listExpanded`）；窗口 ≤760px 时列表改由左侧 `ScDrawer` 承载（默认不占用编辑区），菜单项打开抽屉，选中便签后自动关闭，由 `matchMedia("(max-width: 760px)")` 驱动切换。
- 桌面、移动列表卡片左侧显示 3px 目录色条（仅配置过颜色的目录显示，默认目录无色条），置顶图钉；移动端列表卡片底部右侧用**来源品牌代码 TAG**（`source`，默认 `nas`）替代目录文字 TAG，目录仍由色条表达；移除优先级竖条、归档与未同步徽标。
- **移动端列表左滑操作**：卡片由 `ScSwipeRow` 承载，左滑露出「置顶 / 取消置顶」（品牌色，图钉图标）与「删除」（危险色）两个按钮，删除保留二次确认；选择模式下禁用左滑，改用勾选。
- 列表头部仅保留搜索与「更多」；更多菜单含「查看：全部 / 仅看置顶」（带 ✓ 选中标识且记忆）、目录管理、手动同步、导入导出；不设「设置目录 / 颜色」（该入口仅在编辑器标题行目录按钮）。选择模式下菜单仅含全选、反选、退出选择与导出，隐藏「同步」。
- **新建入口选类型，移除类型下拉框**：桌面顶栏「新建」按钮改为带 `add` 图标触发的 `ScPopupMenu`，选择「纯文本 / 富文本 / Markdown」后即创建对应类型便签（`Ctrl+N` 仍默认纯文本）；移动端 `ScFab` 传 `items` 使用 `ScPopupMenu` 文字菜单选类型，空态点击展开同一菜单。双端编辑器均不再保留类型下拉框。
- **双端标题栏（ScInputGroup）**：编辑器顶部以 `ScInputGroup` 拼合标题行——左侧目录按钮（显示当前目录名与色条，点击打开「设置目录 / 颜色」），中间标题文本框（`app.notes.titlePlaceholder`，≤256 字符，优先使用手填标题、留空自动从正文首行回填），右侧置顶按钮（实心 / 空心图钉）；标题行之后不再附加常驻按钮，桌面删除走列表项删除入口并保留二次确认。
- **目录管理统一收进弹出菜单**：桌面端从编辑栏常驻按钮移入顶栏「更多」弹出菜单，移动端保留在列表「更多」与编辑器右上角弹出菜单；两端均不设独立常驻「目录管理」按钮。
- **移动端编辑器右上角弹出菜单与底部保存**：`ScFullscreenDialog #actions` 放置 `ScPopupMenu`（`more_vert` 触发，仅含「目录管理、删除」；「置顶 / 取消置顶」「设置目录 / 颜色」已由标题行 `ScInputGroup` 两侧按钮承载，菜单不再重复），不再用居中 `ScDialog` 窗口菜单；保存按钮位于 `#footer` 底部通栏，顶栏不再有保存按钮。**同步只在列表全局「更多」中出现，编辑器不再重复放置**。
- 「设置目录 / 颜色」支持自由输入 + 已有目录候选 + 6 色预设色板；输入已有目录名时直接吸附到原目录并沿用其颜色，不新建同名不同色目录；「目录管理」支持重命名、改色与删除，改名撞名提示「目录名称已存在」（三语 `app.notes.folderNameDuplicate`）并恢复原值，删除前二次确认并说明便签不会被删；弹层提示「目录需联网管理」。导入优先按便签 `catId` 匹配目录、退回按名称匹配。

## 暂缓 / 待验证

- Android 端是否识别 `types=2` HTML 与顶层 `cat_id`：当前工作区无 `Nas.Android` 源码，需实机验证；若 Android 仅按纯文本展示 HTML，需再协调格式策略。
- 移动端 WebView `contenteditable` 光标与输入法兼容性需实机验证。
- 多设备同时重命名同一目录时的 LWW 冲突按服务端 `sync_time` 裁决，不做字段级合并。
