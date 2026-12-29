# 文件级 TAG 与备注说明规格

> 状态：客户端契约层、双端独立界面与 Nas.Net 服务端 T0 接口（DB Ver:18）均已落地，能力探测通过后自动启用打标与备注入口
> 日期：2026-12-27
> 范围：Nas.App（Tauri 2 + Rust + Vue 3）双端；适用于**所有远端文件类型**（图片、文档、音视频、压缩包等），与相册共享同一套标签体系
> 关联规格：`docs/spec/album/spec.md`（相册为文件级 TAG 的消费方之一）

## 1. 定位与决策

标签（TAG）和备注说明不是相册专属能力，而是**文件级通用元数据**。相册的「标签」分组只是这套元数据在 `kind = 41`（图片）上的视图；桌面与移动端的远端文件浏览、文件预览查看器同样可打标签与写备注。

| 项 | 结论 |
| --- | --- |
| 作用对象 | 远端文件（`nas_res_file.id`，即 `res_id`），不限文件类型；目录暂不支持 |
| 标签模型 | 标签字典 + 文件↔标签关联（多对多），复用服务端已有 `nas_res_tag` 字典表，新增关联表 |
| 备注模型 | **独立元数据表**，不改动 `nas_res_file` 主表，避免影响 `ver` 与双向同步语义 |
| 本次实现 | TAG 完整读写（T8）+ 备注说明完整读写（T9），**本期一起落地** |
| 前置能力 | 文件类型映射用户可维护：复用服务端已有 `scm_res_ext`，替换两端硬编码（T10，见 §7） |
| 客户端原则 | 强类型 Rust 命令 + `src/api/index.js` 统一导出，不做通用 `app_request` 转发 |
| 与 AI 的关系 | 远期 AI 自动标签写入同一套文件级标签（标注来源「自动」），AI 生成备注写入同一备注字段；不另建第二套 |

## 2. 服务端现状核对

源码位于 `D:\workspace\Git\Nas.Net`，演示服务 `http://demo.c-nas.net` 只读探测。

| 模块 | 现状 | 结论 |
| --- | --- | --- |
| `nas_res_tag`（`Nas.Dao/Res/NasResTagDao.cs`） | 字段 `namec`（长度 32、全局唯一）、`qty`（引用数量）；`NasResTagService` 提供 `GET /Pages`、`/List`、`/{id}`、`POST`、`PUT`、`DELETE`；演示服务 `/NasResTag/Pages`、`/List` 均 200，当前空数据 | **字典表与 CRUD 可用**；现已补 `qty` 维护、重命名保留 `qty`、删除字典时清理关联行 |
| 文件 ↔ 标签关联 | `NasResFileTagDao` / `NasResFileTagService`（DB Ver:18）已落地，含 `List`、`Files`、`POST`、`DELETE` | **已落地**，见 §3 |
| `nas_res_file`（`SyncResFileDao` / `NasResFileDao`） | 字段有 `name`、`label`（展示名称）、`path`、`hash`、`size`、`ver`、`modify_time`、`access_time` 等，**无 `remark` / `note` / `description` 字段**；`label` 在 `PrepareUpdate` 中空时会被回填为 `name`，不能当备注用 | 保持主表不变，备注由独立表 `nas_res_file_meta` 承载（**已落地**） |
| `nas_doc_image_tag`（已废弃） | 原 `image_id`（`nas_doc_image.id`，分析记录主键）+ `namec` + `qty`；`NasDocImageTagService.AddAsync` 按 `namec` 全局判重 | 已在 DB Ver:23 全量迁入 `nas_res_tag` + `nas_res_file_tag(source=2)`，并删除旧表与 `NasDocImageTagDao`/`Service`；照片详情「自动标签」改由 `GET /NasResFileTag/List?res_id=` 过滤 `source=2` 只读展示 |

## 3. 服务端实现（Nas.Net，DB Ver:18，已落地）

### 3.1 数据表

两张 DAO 均继承 `ScmDataDao`（含 `id` / `row_status` / `create_time` / `update_time` 等通用字段），唯一索引由 `nas-init.sql` 与 `nas-upgrade.sql` Ver:18 建立；新装库由 `NasDbHelper.OnCreate` 的 CodeFirst 建表，存量库由 `OnUpgrade` 执行 Ver:18 脚本。

```sql
-- 文件 ↔ 标签关联（新增）
nas_res_file_tag (
  id        BIGINT PK,
  res_id    BIGINT NOT NULL,   -- nas_res_file.id
  tag_id    BIGINT NOT NULL,   -- nas_res_tag.id
  source    INT    NOT NULL DEFAULT 1, -- 1 手动 / 2 自动(AI 或分析)
  create_time BIGINT,
  UNIQUE(res_id, tag_id)
)

-- 文件备注（新增，独立表，不动 nas_res_file 主表）
nas_res_file_meta (
  res_id    BIGINT PK,         -- nas_res_file.id
  remark    VARCHAR(1000) NULL,
  update_time BIGINT,
  update_user BIGINT
)
```

**为什么备注不直接加到 `nas_res_file`**：`nas_res_file` 带 `ver` 且是双向同步（`NasFolderService` / `SyncResFileDao`）的核心台账，改主表字段会触发 `PrepareUpdate` 的 `ver += 1` 与同步语义变化，风险高；独立表只存元数据，删除/同步/重命名原文件时按 `res_id` 关联，互不影响。

**标签字典维护**：`NasResTagService.AddAsync` 已按 `namec` 全局判重（符合「字典唯一」语义）；增删 `nas_res_file_tag` 关联行时由服务端同步维护 `nas_res_tag.qty`（按 `source` 或全量统计口径需服务端明确，客户端不依赖 `qty` 作为权威值）。

### 3.2 接口建议

沿用统一信封 `{ code, message, data, state? }`、网络传输层（请求体 / 查询参数 / 响应字段）统一 `snake_case`（见 `docs/spec/api-snake-case-contract.md`）、Long 字符串兼容。

| 动作 | 路由 | 入参 | 说明 |
| --- | --- | --- | --- |
| 标签字典列表 | `GET /Api/NasResTag/List` 或 `/Pages` | `key` | **已存在**，用于标签选择器与分组入口 |
| 新建标签字典 | `POST /Api/NasResTag` | `{ namec }` | **已存在**，重名报「已存在相同名称的标签！」，前端本地先判重 |
| 重命名标签 | `PUT /Api/NasResTag` | `{ id, namec }` | **已存在**，改名后所有关联文件自动同步显示 |
| 删除标签 | `DELETE /Api/NasResTag?ids=` | 逗号分隔 id | **已存在**，服务端需同时清理关联行（当前未做） |
| 查单文件标签 | `GET /Api/NasResFileTag/List?res_id=` | `res_id` | 返回 `id, tag_id, namec, source` |
| 按标签查文件 | `GET /Api/NasResFileTag/Files?tag_id=&page=&limit=&kind=` | `tag_id`, `kind` 可选 | 相册传 `kind=41`；需支持分页与私密空间路径过滤 |
| 给文件打标签 | `POST /Api/NasResFileTag` | `{ res_id, tag_id }` 或 `{ res_id, namec }` | 后者支持「输入新标签并直接打标」；幂等，已存在则跳过 |
| 移除文件标签 | `DELETE /Api/NasResFileTag?ids=` | 关联记录 id 逗号分隔 | **只解除关联，不删原文件、不删字典标签** |
| 查文件备注 | `GET /Api/NasResFileMeta?res_id=` | `res_id` | 返回 `remark` |
| 保存文件备注 | `PUT /Api/NasResFileMeta` | `{ res_id, remark }` | 空串表示清空；长度上限 1000 |

> 查询参数已收敛：文件标签列表、文件备注查询的 `res_id` 与按标签查文件的 `tag_id` 均按 IMP-03-b 成对迁移完成（服务端 `[FromQuery(Name = "res_id"/"tag_id")]` + 客户端 `file_meta.rs` / `photo.rs` 同批切换，需两端同批更新）。**请求体、查询参数与响应字段现均为 snake_case**。

**落地口径补充**：
- `GET /Api/NasResFileTag/List?res_id=` 在 `res_id` 缺省时返回 `[]`（供客户端能力探测）；`POST /Api/NasResFileTag` 对 `(res_id, tag_id)` 幂等，传 `namec` 时自动建字典，`source` 默认 1（手动）、支持 2（自动）。
- `GET /Api/NasResFileTag/Files` 排除 `/secret` 私密空间与已删除文件，支持 `kind`（相册传 41）与分页，同时下发 `id` 与 `res_id` 以兼容相册 `PhotoItem` 与文件级 `TaggedFile`。
- `DELETE /Api/NasResFileTag?ids=` 与 `NasResTagService.DeleteAsync` 分别维护字典 `qty` 与清理孤儿关联；`NasResTagService.UpdateAsync` 只更新 `namec`，避免重命名清零 `qty`。
- `GET /Api/NasResFileMeta?res_id=` 无记录时返回 `{ res_id, remark: "", update_time: 0 }`，遵循跨端非空数据契约；业务错误统一抛 `BusinessException(NasApiState.*)` 状态键，不下发中文文本。

**删除原文件时的清理**：软删 `nas_res_file` 后，标签关联与备注可保留（回收站恢复后元数据不丢），或由服务端在彻底清空回收站时级联清理 `nas_res_file_tag` / `nas_res_file_meta`；客户端不主动删除元数据。

## 4. 客户端设计

### 4.1 Rust 契约层

- 新增 `src-tauri/src/api/file_meta.rs`：强类型 DTO（`ResTag`, `FileTagRef`, `FileRemark`）+ 请求函数（`file_tag_dict`, `file_tag_create`, `file_tag_rename`, `file_tag_delete`, `file_tag_list`, `file_tagged_files`, `file_tag_add`, `file_tag_remove`, `file_remark_get`, `file_remark_set`），全部走 `api.rs` 的统一封装，遵循 `de::text` / `de::i64_or_string` 兼容规则。
- 新增 `src-tauri/src/commands/file_meta.rs`：`#[tauri::command]` 薄封装，参数校验（`resId` 非空、标签名 1~32 字、备注 ≤ 1000 字），返回 `AppResult<T>`；在 `lib.rs::invoke_handler` 注册。
- `src/api/index.js` 增加 `fileTag*` / `fileRemark*` 封装并统一导出；**不实现**通用 `app_request`。
- 已落地（批次 2）：`api/file_meta.rs` + `commands/file_meta.rs` 共 12 个命令，含 `file_meta_capabilities`（按路由是否返回 JSON 探测 T0 端点，未就绪时入口隐藏）、`session.js` 启动/绑定/切换服务器/登出时刷新或清空能力缓存、共享 `src/composables/useFileMeta.js` 与三语 `files.meta.*` 文案。

### 4.2 双端独立 UI 组件（界面代码分开）

**桌面端与移动端界面代码完全分开**，各自维护一套文件元数据界面，禁止跨端 import `.vue` 视图、也不在 `views/common/` 放共用界面；仅共享 Rust 契约层、`src/api/index.js`、composable 逻辑、i18n 与纯工具函数（如 `src/utils/fileTypeRules.js`）。

- **桌面端 `src/views/desktop/file/`**：`FileTagsEditor.vue`（打开即加载并展示已打标签，chip 上的关闭按钮直接解除关联；`ScInputGroup` 拼合输入与「添加标签」，下方给「快速标签」快捷添加；支持单文件与批量打标，批量场景隐藏「已添加标签」列表仅保留输入与快速标签，无「管理标签」入口，也不展示「仅修改元数据」提示）、`FileRemarkEditor.vue`（默认可编辑的多行文本框，不自动保存，通过 `defineExpose({ save })` 由对话框按钮触发落盘；支持 `readonly` 只读展示）、`FileMetaDialog.vue`（`ScDialog`，按 `mode="tags" | "remark"` 分别打开独立标签窗口与备注窗口，备注模式底部为「取消 / 保存」，点保存才写入，取消/关闭丢弃草稿；每次打开重新挂载编辑器拉取最新数据）。
- **移动端 `src/views/mobile/file/`**：同名组件各自实现，交互形态按平台设计，同样采用「已打标签 chip + 关闭移除 + `ScInputGroup` 添加」与「备注默认可编辑、由对话框保存按钮确认落盘」口径，`FileMetaDialog.vue` 的备注模式用 `#footer` 放「取消 / 保存」。
- **照片信息与查看器侧栏（双端共用信息组件）**：`views/common/PhotoInfoContent.vue`（以桌面端布局与样式为准）只渲染后台解析结果与 EXIF，由公共独立对话框 `views/common/PhotoInfoDialog.vue`（普通 `ScDialog`，相册「信息」入口）与双端查看器侧栏 `views/{desktop,mobile}/viewer/PhotoInfoSidebar.vue` 共用；侧栏用 `ScTabs` 按「信息 / 标签 / 备注 / AI（灰显占位）」分 TAB，随当前照片切换而更新，查看器底栏/工具栏的「照片信息」按钮切换侧栏显隐；「备注」TAB 只做只读展示 +「编辑备注」按钮，点击打开备注对话框，保存后以 `remarkVersion` 刷新只读内容，桌面另转发 `metaChanged` 刷新相册网格备注角标。
- 共享窗口状态 composable：`src/composables/useFileMetaWindow.js`（`tagsOpen` / `remarkOpen` 各自独立、共享目标 `metaIds`；备注仅单文件可用）。
- 列表标识：两端各自在文件表格 / 网格的有标签或备注条目上显示小图标角标，桌面鼠标悬停、移动长按显示摘要。

### 4.3 双端入口（覆盖所有文件类型）

标签与备注在菜单中**各占一项、各开独立窗口**（备注仅单文件可用；批量场景只提供「标签」，且批量标签窗口不显示已有标签列表）。相册选择态在卡片左上角用实心主色勾选框提示已选中。

| 入口 | 桌面端 | 移动端 |
| --- | --- | --- |
| 远端文件列表（设备 / 公共 / 私密 / 回收站） | 行尾「标签」「备注」两个图标按钮 | `ScSwipeRow` 左滑「标签」「备注」两项、详情弹层两个按钮 |
| 批量操作条 | 选中多项后「批量打标签」 | 选中多项后「批量打标签」 |
| 文件预览查看器（图片） | 底栏「照片信息」按钮切换右侧信息 TAB 栏（信息 / 标签 / 备注只读 + 编辑备注按钮 / AI） | 底栏「照片信息」按钮切换右侧信息 TAB 栏（同桌面口径） |
| 相册网格与信息对话框 | 卡片 `⋮` 菜单「标签」「备注」「信息」三项、选择条按能力显示；「信息」以独立对话框仅展示照片信息 | 长按菜单 / 选择条「标签」「备注」「信息」三项；「信息」以独立全屏页仅展示照片信息 |

打标签与写备注**只改元数据**，绝不触发重命名、移动或删除原文件；**明确覆盖私密空间文件**（设备 / 公共 / 私密 / 回收站均可用），按用户当前解锁状态访问，标签与备注同样遵守空间权限。这与相册「排除私密空间」的口径互不冲突：相册是公开照片视图，文件级元数据是全空间能力。

### 4.4 相册联动调整

- 相册「标签」分组统一走文件级 `GET /NasResFileTag/Files?tag_id=&kind=41`，标签分组列表取 `GET /NasResTag/List`，保证与远端文件视图的标签口径一致（旧的 `/NasDocImageTag/Images` 回退已移除）。
- 图片分析自动标签已在 DB Ver:23 迁入 `nas_res_file_tag(source=2)`；照片信息对话框与查看器信息侧栏按 `res_id` 读 `GET /NasResFileTag/List` 并过滤 `source=2`，作为「自动标签」只读展示，可与手动文件标签并列，但不参与手动增删。`nas_doc_image_tag` 表及其 DAO/Service 已删除。
- 相册「分类（自建相册）」保持独立：相册（`NasAppPhotoHeader`）解决「按相册归类」，TAG 解决「跨文件类型的多维标记」，两者互补不合并。

## 5. 任务与分期

| 任务 | 内容 | 依赖 |
| --- | --- | --- |
| **T8 文件级 TAG 通用能力** | 服务端 `nas_res_file_tag` 表与接口（T0）→ Rust `api/file_meta.rs` + `commands/file_meta.rs` + `src/api/index.js` → 桌面与移动**各自**的 `FileTagsEditor.vue` / `FileMetaDialog.vue` → 各端远端列表、批量操作条、查看器入口 → 相册标签分组切换数据源 → 三语文案 | T0 标签关联表与接口 |
| **T9 文件备注说明（本期落地）** | 服务端 `nas_res_file_meta` 表与接口（T0）→ `file_remark_get/set` → 各端独立的 `FileRemarkEditor.vue`（默认可编辑、对话框保存按钮显式落盘）→ 与同端 T8 共用 `FileMetaDialog.vue` 组件但按 `mode` 分独立窗口与菜单入口；列表角标与摘要展示 | T0 备注表与接口 |
| **T10 可维护文件类型映射（前置）** | 复用 `scm_res_ext`，服务端 `NasHelper` 改为查表优先 + 内置兜底、开放只读接口、提供存量 `kind` 重算；客户端去掉写死的后缀映射（见 §7） | T0 `scm_res_ext` 接入 |

**降级策略**：服务端 T0 未就绪前，客户端可先完成 Rust 契约层、双端界面组件与三语文案，但入口按服务端能力开关隐藏；`scm_res_ext` 为空时一律回退内置规则，保证与当前行为一致。

## 6. 与远期 AI 规划的衔接

- `docs/spec/album/spec.md` §7 L2「自动场景 / 物体标签」产出的标签写入 `nas_res_file_tag` 且 `source = 2`，与用户手动标签（`source = 1`）共用同一套字典与视图，前端chip区分「自动 / 手动」，用户可一键采纳或移除。
- §7 L3「VLM 相册助手 / 自动生成描述」产出的文字写入 `nas_res_file_meta.remark`（或独立 `ai_summary` 字段），在备注面板中标注来源；同样遵守「只建议不自动覆盖用户手写备注」。
- 标签字典和备注均为文件级，AI 能力不局限于照片，后续可扩展到文档、音视频的自动标签与内容摘要。

## 7. 前置能力：可维护的文件类型映射（复用 `scm_res_ext`）

### 7.1 现状核对

| 位置 | 实际情况 |
| --- | --- |
| `Nas.Server/NasHelper.cs` | 静态 `_ExtList` 硬编码 8 类后缀（`Byte/Text/Image/Audio/Video/Office/Archive/Code`），`getKind(ext)` 遍历字典取首个命中；`IsImage/IsAudio/...` 均读该表。已存在重复后缀：`txt`（Text + Office）、`json`（Text + Code）、`m4a`/`aac`（Audio 内重复）、`mov`（Video 内重复），命中顺序不稳定 |
| `Nas.Server/Sync/Folder/NasFolderService.cs::GetFileKind` | 同步扫描、新增、移动、恢复时统一调 `NasHelper.getKind(ext)` 写入 `nas_res_file.kind`；`NasResFileService` / `NasResDevicesService` 等按 `opt=2&kind=` 过滤 |
| `scm_res_ext`（`Nas.Net/dev/scm.db`） | 字段 `id, kind, codec, namec, sign, org_id, app_id, mime, remark, row_status,...`，**`kind` 直接对应 `ScmFileKindEnum`**；后台已有「配置管理 → 文件类型 → 后缀管理」菜单（`/adm/res/ext` → `scm/res/ext`）与增删改查页面 |
| 实际使用 | 表当前 **0 条数据**，全仓 C# 代码无任何读取；即界面在，判定链路未接 |
| Nas.App 客户端 | `src/enums.js::FILE_KIND` 是协议常量；`src/utils/media.js` 写死 `IMAGE_EXT / AUDIO_EXT / VIDEO_EXT / TEXT_EXT` 用于预览分流；`src/utils/fileIcon.js` 按 kind + 扩展名映射图标 |

### 7.2 结论：复用 `scm_res_ext`，不要另建表

`scm_res_ext` 的 `kind` + `codec` + `mime` + `namec` 与服务端 `nas_res_file.kind` 同源，后台管理界面已就绪，是最小成本且不会产生双套规则的做法。

**能力边界（需明确）**：用户可维护的是「**后缀代码 `codec` → 已有 `ScmFileKindEnum` 枚举值**」的映射（例如把 `.heic` / `.raw` 归到 Image `41`，把 `.log` 改归 Code `32`），**不能通过这张表发明新的文件大类**（如「设计稿」「CAD 图纸」）。若要自定义大类，需新建自定义类型字典并改全链路（同步、筛选、分析、图标），成本高，列为远期可选项，本期不做。

### 7.3 服务端改造（T0 / T10）

1. `NasHelper.setup()` 改为**从 `scm_res_ext` 加载用户规则**（`row_status = Enabled`，按 `codec` 建唯一索引，用户规则优先于内置兜底），并保留 `_ExtList` 作为内置默认表；提供缓存与变更失效机制，避免每次扫描查库。
2. `getKind(ext)` / `IsValid` / `IsImage` 等统一走合并后的规则表，消除内置表重复后缀导致的顺序依赖；`NasFolderService.GetFileKind` 无需改调用点。
3. 开放只读接口 `GET /Api/ScmResExt/List`（沿用已有服务，返回 `{ kind, codec, namec, mime, sign }`），供客户端拉取当前生效规则。
4. 提供后台「按新规则重算 `nas_res_file.kind`」动作：修改映射后，已入库文件的 `kind` 不会自动变，需对未删除记录按 `name` 重算；否则只有新同步/新上传文件生效。重算只改 `kind`，不动 `ver` 与同步状态。

### 7.4 客户端改造（T10）

- `src/enums.js::FILE_KIND` 保留为协议常量基线（服务端筛选仍用 `kind = 41` 等数值）。
- 新增 `src/composables/useFileTypeRules.js`（或并入 `src/api/index.js`）：启动时拉取 `ScmResExt/List` 并缓存，导出 `kindOf(name)`、`iconOf(row)`、`previewKind(name)`；`src/utils/media.js` 与 `src/utils/fileIcon.js` 改为「服务端规则优先、内置列表兜底」，不再各自写死一份。
- 相册 `kind=41` 口径不变：用户把新后缀映射到 Image 后，新同步的照片自然进入相册与后台图片分析队列。
- 管理入口延用服务端后台「后缀管理」，客户端本期不另做维护页；规格文档同步说明该配置入口位置。
- 给 Nas.Net 服务端的完整改造说明见 `docs/spec/file-metadata/nas-net-t0-res-ext.md`（含现状核对、表约束、接口契约、存量重算与验收清单）。
