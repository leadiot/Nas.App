# Scm.Net / Nas.Net 服务端改造说明：用户可维护的文件后缀映射（T0 / T10）

> 交付对象：Scm.Net 框架团队、Nas.Net 服务端团队
> 提出方：Nas.App 客户端
> 日期：2026-12-27
> 关联规格：`docs/spec/file-metadata/spec.md` §7、`docs/spec/album/spec.md` P0
> 对应客户端任务：T10（可维护文件类型映射，前置能力）
> 状态：**Scm.Net（仅 CRUD 校验）、Nas.Net（默认规则预置、读取分类缓存、存量 `kind` 重算）与 Nas.App 客户端配套（§4.1 离线快照、移除内置兜底、同步引擎接入）均已落地并通过构建/单测验证**；剩余框架 DLL 发布与后台按钮对接、真机联调

## 1. 目的与范围

让用户在 Nas.Net 后台自行维护「文件后缀 → 文件大类（`ScmFileKindEnum`）」映射，替换服务端与客户端当前写死的后缀判定；客户端拉取同一份规则用于预览分流与图标展示，保证两端口径一致。

**职责边界（架构约定）**：
- **Scm.Net（框架层）**：仅负责 `scm_res_ext` 的后缀维护事项（CRUD 增改校验、状态/删除、以及只读列表 `/Api/ScmResExt/List`）；不预置任何业务默认规则，也不决定后缀归属哪类业务文件。
- **Nas.Net（业务层）**：由 `NasHelper` 统一负责默认规则预置、读取 `scm_res_ext` 并决定业务如何使用（分类缓存、同步写 `nas_res_file.kind`、图片分析入口、存量重算）。

**结论：复用已有 `scm_res_ext` 表与后台「后缀管理」菜单，不新建表、不新增客户端维护页。** 后台改造完成后，客户端无需发版即可启用（客户端 T10 已按本文契约落地，规则为空时回退内置判定）。

**能力边界**：用户可维护的是「后缀代码 `codec` → 已有 `ScmFileKindEnum` 枚举值」的映射，例如把 `.heic` / `.raw` 归入 Image(41)、把 `.log` 改归 Code(32)。**不能通过这张表发明新的文件大类**（如「设计稿」「CAD 图纸」），自定义大类涉及同步、筛选、分析、图标全链路改造，本期不做。

## 2. 现状核对

以下基于 `D:\workspace\Git\Nas.Net` 源码与本地 `Nas.Net/dev/scm.db` 实测。

| 位置 | 现状 | 问题 |
| --- | --- | --- |
| `Nas.Server/NasHelper.cs` | 内置 NAS 业务默认规则并负责幂等预置，读取 `scm_res_ext` 的 Enabled 规则覆盖默认到内存缓存；`getKind(ext)` 归一化后查字典，`IsValid` / `IsImage` 等统一走 `getKind` | 改造前硬编码 8 类后缀且存在重复（`txt` / `json` / `m4a` / `aac` / `mov`），`getKind` 未做大小写与点号归一化；现已消除 |
| `Nas.Server/Sync/Folder/NasFolderService.cs::GetFileKind`（2477 行） | 同步扫描、新增、移动、恢复统一调 `NasHelper.getKind(ext)` 写入 `nas_res_file.kind` | 调用点可直接复用，无需改动；是用户规则生效的主入口 |
| `Nas.Server/Sync/Folder/NasFolderService.cs:2662`、`Doc/ImageAnalysis/ImageAnalysisBackgroundService.cs:244`、`Doc/ImageAnalysis/ImageAnalysisService.cs:125` | 图片分析入口调 `NasHelper.IsImage(ext)` | 规则接入后自动生效；新归入 Image 的后缀会进入图片分析队列 |
| `Nas.Server/NasHelper.cs::RecalcFileKinds`、`Nas.Server/Res/File/NasResFileService.cs::RecalcKindAsync` | 已提供存量 `nas_res_file.kind` 重算（`/Api/NasResFile/RecalcKind`），只改 `kind` 不动 `ver` | 后台「后缀管理」页按钮对接该接口即可完成闭环 |
| `Nas.Dao/Helper/NasDbHelper.cs:73` | 已有菜单 `adm-fes-ext`「后缀管理」，路径 `/adm/res/ext`，组件 `scm/res/ext` | 管理界面在，但未接入文件判定链路 |
| `scm.db::scm_res_ext` | 字段 `id, kind, codec, namec, sign, org_id, app_id, mime, remark, row_status, create_time, create_user, update_time, update_user`；表定义见下；`Scm.Core/Res/Ext/ScmResExtService.cs` 已存在并动态暴露 `/Api/ScmResExt/List` | 改造前 0 条数据、无 `codec` 唯一索引、Nas.Net 未读取；现 Scm.Net 补齐增改校验，Nas.Net 预置 148 条默认规则并读取分类（见 §3.2 / §3.4 / §3.7） |

```sql
CREATE TABLE "scm_res_ext"(
  "id" bigint NOT NULL PRIMARY KEY,
  "kind" tinyint NOT NULL,
  "codec" varchar(32) NOT NULL,
  "namec" varchar(64) NOT NULL,
  "sign" varchar(256) NOT NULL,
  "org_id" bigint NOT NULL,
  "app_id" bigint NOT NULL,
  "mime" varchar(128) NULL,
  "remark" varchar(256) NULL,
  "row_status" tinyint NOT NULL,
  "create_time" bigint NOT NULL,
  "create_user" bigint NOT NULL,
  "update_time" bigint NOT NULL,
  "update_user" bigint NOT NULL
);
```

## 3. 改造清单

### 3.1 规则流转

```mermaid
flowchart LR
  A["后台后缀管理页<br/>/adm/res/ext"] --> B["scm_res_ext<br/>Scm.Net 仅 CRUD 维护"]
  N["Nas.Net 启动预置<br/>NasHelper.Ensure"] --> B
  B --> C["存量 kind 重算<br/>只改 kind，不动 ver"]
  B --> D["Nas.Net NasHelper<br/>用户规则覆盖业务默认 + 缓存"]
  D --> E["同步写 nas_res_file.kind<br/>GetFileKind"]
  D --> F["图片分析<br/>IsImage"]
  B --> G["GET /Api/ScmResExt/List<br/>Nas.App 拉取规则"]
```

### 3.2 表约束与后台管理页校验（Scm.Net 已落地，仅 CRUD 职责）

`Scm.Core/Res/Ext/ScmResExtService.cs` 的 `AddAsync` / `UpdateAsync` 已加服务端校验（前端仍建议同步提示）：

1. `codec` 规范化：去前导 `.`、去首尾空格、转小写，非空且 ≤ 32 位，否则报「后缀代码必须为 1~32 位！」；
2. `codec` 唯一：按规范化后的 `codec` 全表判重，重复报「已存在相同编码的后缀！」；**数据库唯一索引仍建议补上**（`codec` 全局唯一或 `(org_id, app_id, codec)` 唯一），防止并发或绕过服务写入；
3. `kind` 白名单：仅允许 `Byte(20) / Exe(21) / Dll(22) / Font(23) / Text(30) / Logs(31) / Code(32) / Media(40) / Image(41) / Audio(42) / Video(43) / Office(50) / Archive(60)`，拒绝 `None / Dir / Folder / Device / Backup / Temp / Unknown` 与任何新大类；
4. 仅 `row_status = Enabled` 的规则生效；
5. 管理页（Scm.Vue）仍建议标注「用户规则优先于默认规则」，并展示 `codec / kind / namec / mime / row_status`。

### 3.3 `NasHelper.cs`：读取规则 + 业务默认兜底 + 缓存（Nas.Net 已落地）

- `NasHelper` 内的 `Rules` 提供 148 条业务默认映射作为底表，`Reload(ISqlSugarClient)` 读取 `scm_res_ext` 的 `row_status = Enabled` 规则覆盖同名 `codec`（`codec` 统一小写去点），用户规则优先；
- `getKind(ext)` 先归一化 `ext`（`Trim().TrimStart('.').Trim().ToLowerInvariant()`）再查缓存字典，未命中返回 `None`；`IsValid(doc, ext)` / `IsImage` / `IsAudio` / `IsVideo` / `IsOffice` / `IsScript` / `IsArchive` / `IsText` 统一改为 `getKind(ext) == doc`，消除字典遍历顺序依赖；
- `_ExtList` 保留为兼容字段（由 `BuildExtList()` 从同一份 `Rules` 生成，已去重），实际分类一律走 `getKind`；
- **缓存与失效**：启动 `SqlSetup` 中调用 `NasHelper.Ensure(sugarScope)` 完成预置并全量加载；`setup()` / `getKind()` 按 `CacheTtl = 1 分钟` 懒刷新（经 `AppUtils.ServiceProvider` 获取 `ISqlSugarClient`），后台改规则后无需重启即可收敛；另提供无参 `NasHelper.Reload()` 供主动刷新；查库失败时保留上次缓存不抛错；
- 验证：`dotnet build Nas.Net.sln` 0 错误；在 `scm.db` 副本上验证 `Ensure` 两次均 148 条、`getKind(".TXT") = Text`、`heic → Image`、`ts → Video`、新增用户规则覆盖与禁用后回退均通过。

### 3.4 只读接口 `GET /Api/ScmResExt/List`（Scm.Net 已存在，无需新增）

由 `Scm.Core/Res/Ext/ScmResExtService.cs::GetListAsync` 经动态 Web API 自动暴露，无需新增 Controller：

| 项 | 实际契约 |
| --- | --- |
| 路由 | `GET /Api/ScmResExt/List`（`DefaultApiPrefix = "api"`，`GetListAsync` 去 Async 后缀） |
| 过滤 | `row_status = ScmRowStatusEnum.Enabled`，可选 `org_id / app_id / key`，按 `id` 升序 |
| 返回 | `List<ScmResExtDvo>`，含 `id, kind, kind_name, codec, namec, sign, org_id, org_name, app_id, app_name, mime, remark`；客户端 DTO 只消费 `id, kind, codec, namec, mime, sign` |
| 信封与命名 | `{ code, message, data }`；响应 `snake_case`；Long 以字符串或数字均可（客户端兼容） |
| 鉴权 | 与 `/Api/NasResTag/List` 一致，复用客户端登录 token |

### 3.5 存量 `nas_res_file.kind` 重算（Nas.Net 已落地）

修改映射后，已入库文件的 `kind` 不会自动变化，需后台主动重算。核心逻辑在 `Nas.Server/NasHelper.cs::RecalcFileKinds(ISqlSugarClient, int batchSize = 500)`，由 `Nas.Server/Res/File/NasResFileService.cs::RecalcKindAsync` 动态暴露为 `POST/GET /Api/NasResFile/RecalcKind?batchSize=500`，返回 `{ scanned, changed, skipped }`：

- 范围：`type = Doc(20)`、`is_delete = False(1)`、`row_status = Enabled` 的记录，按 `name` 取扩展名后调用 `NasHelper.getKind` 重算；目录与已删除记录不动；
- 未命中任何规则（`None`）或与当前 `kind` 相同时跳过，保持原值（避免误伤未知后缀的存量文件）；
- **只更新 `kind` 字段**：`Updateable<NasResFileDao>().SetColumns(a => a.kind == kind).Where(a => a.id == row.id)`，禁止走 `PrepareUpdate`，不动 `ver`、`update_time`、路径、哈希与同步状态；
- 按主键游标（`id > lastId`）分批推进，默认 500 条/批（上限 2000），避免大库一次性长事务；开始前先 `Reload` 保证本轮规则一致；
- 验证：`dotnet build Nas.Net.sln` 0 错误；`scm.db` 副本实测 `scanned=34 / changed=33 / skipped=1`，`.heic` 由 0→41 且 `ver=5` 不变、`.txt` 由 50→30 且 `ver=3` 不变、未知后缀保持 50、已删除记录与目录均不变。

### 3.6 下游调用点确认（无需改动）

`NasFolderService.GetFileKind` 与三处 `NasHelper.IsImage(ext)` 均直接依赖 `NasHelper`，按 3.3 改造后自动生效：把 `.heic` / `.raw` 等映射到 `Image(41)` 后，新同步照片会自然进入相册与后台图片分析队列。

### 3.7 预置业务默认规则（Nas.Net 已落地，Scm.Net 不参与）

默认规则、预置与读取分类统一整合在 `Nas.Server/NasHelper.cs`；在 `Nas.Net/Configure/Startup/ScmStartup.cs::SqlSetup` 中于 `NasDbHelper.InitDb()` 之后调用 `NasHelper.Ensure(sugarScope)`（幂等预置 + 加载缓存）。**默认规则归属业务层**：Scm.Net 作为通用框架只负责 `scm_res_ext` 的 CRUD，不向所有接入方注入 NAS 业务后缀偏好。

- 内置 **148 条**按 `ScmFileKindEnum` 分组的默认后缀规则，覆盖原 `NasHelper._ExtList` 8 类全部后缀，按首次出现顺序去重（`txt / json → Text(30)`、`ts → Video(43)`、`m4a / aac → Audio(42)`、`mov → Video(43)`），并补齐客户端内置表中常见但服务端缺失的后缀（`md / avif / raw / rtf / epub / toml / ps1 / bat / m4v / xz` 等），保证客户端移除内置兜底后不退化；`BuildDefaults()` / `BuildExtList()` / 预置写入均从同一份 `Rules` 生成，避免规则重复维护；
- **启动幂等**：按 `codec` 判重，只补齐缺失项，不覆盖用户已维护（含禁用）的规则；不改动 `ScmDbHelper.VER` 与 SQL 升级脚本，新旧库均可平滑生效；
- **主键兜底**：`UidUtils.NextId()` 在 UID 未初始化时会返回 0，故在 `PrepareCreate` 后校验 `IsValidId()`，无效时回退到表内最大主键（不低于 `1000000000000001000`）递增，避免主键冲突；
- 验证：`dotnet build Nas.Net.sln` 0 错误；`dotnet build Scm.Net.sln` 0 错误；`scm.db` 副本上连续两次 `Ensure` 均为 148 条（幂等）。

## 4. 客户端已就绪契约（对齐说明）

| 客户端文件 | 现状 |
| --- | --- |
| `src-tauri/src/api/file_types.rs` | `res_ext_rules()` 固定请求 `/Api/ScmResExt/List`，DTO `ResExtRule { id, kind, codec, namec, mime, sign }`；返回 `{ rules, stale }`，内置进程缓存与按 `host + server_id` 隔离的离线快照 |
| `src/utils/fileTypeRules.js` | `codec` 去点转小写、去重、过滤 `kind > 0`；缓存服务端规则并暴露 `rulesStale()`；启动/绑定/切服/联网恢复时全量拉取，登出时经 `res_ext_rules_clear` 清空内存与快照；无规则按「未知」处理 |
| `src/enums.js::FILE_KIND` | 协议常量基线不变，相册仍以 `kind = 41` 查询，不受映射维护影响 |

**刷新时序**：全量拉取、全量替换；后台改规则后无需重启，客户端在联网恢复（`verifyInBackground()` 成功）、重新启动、重新绑定或切换服务器时自动刷新覆盖快照。无主动推送与增量协议，取舍见 §4.2。

### 4.1 客户端配套（已落地，消除多份内置兜底冲突）

改造前客户端存在 `media.js`、`fileIcon.js`、`sync/filter.rs::kind_of` 与服务端 `NasHelper.Rules` 共 4 份内置后缀表，口径并不一致（如 `.txt` 服务端 `Text(30)`、Rust `filter.rs` `Office(50)`；`.raw` 服务端原无、Rust `Image(41)`）。现已收敛为服务端单一规则源：

1. **离线快照（已落地）**：`api/file_types.rs` 在 `/Api/ScmResExt/List` 成功时原子写盘到 `data_dir/res_ext_rules-<hash>.json`（按 `host + server_id` 隔离，key 加 host 归一化）；请求失败时按「同 key 进程缓存 → 同 key 磁盘快照」降级并返回 `stale=true`，无快照返回空数组且不抛错，不阻塞离线启动。`session.js::verifyInBackground()` 联网成功后调用 `loadFileTypeRules(true)` 强制全量刷新覆盖快照；`logout` 同时经 `res_ext_rules_clear` 与 `terminal_logout` 清除缓存与快照；切换服务器使用新 key，不会串用旧服务器快照。
2. **移除客户端内置表（已落地）**：删除 `media.js` 的 `IMAGE_EXT / AUDIO_EXT / VIDEO_EXT / TEXT_EXT` 与 `fileIcon.js` 的 `OFFICE_EXT / ARCHIVE_EXT`；`mediaKind()` 直接走 `serverPreviewKind()`，`iconByName()` 仅按 `KIND_ICON[kindOfExt(name)]` 取图标，无规则时按「未知」处理（图标 `draft`、不预览分流）。
3. **同步引擎接入（已落地）**：`lib.rs::setup` 注入快照目录；`sync/filter.rs::kind_of` 优先调用 `api::file_types::kind_of_ext()` 读同一份进程缓存/快照，内置 `extensions_for_kind` 仅作无规则时的兜底，使本地分类过滤与服务端 `kind` 同源。
4. **发布顺序**：必须先发布 Scm.Net CRUD 校验 DLL 与 Nas.Net 默认规则预置（启动自动补齐 `scm_res_ext`、确认 `/Api/ScmResExt/List` 返回 148 条默认规则），再发客户端移除内置表的版本；否则在线规则为空会导致预览分流与图标全面退化为未知。
5. **预览分流以 kind 优先 + 默认后缀兜底（后续调整）**：`mediaKind(kind, name)` / `normalizeKind(kind, name)` 以服务端下发的 `FILE_KIND` 为第一依据映射为 `image / audio / video / text`；仅当 `kind=0`（缺失）时按文件名后缀兜底，顺序为在线用户规则（`/Api/ScmResExt/List`）→ 客户端内嵌的 `NasHelper.Rules` 默认后缀表副本（`defaultFileKinds.js`）。`fileIcon.js` 在 `kind=0` 时也复用同一份兜底；`/Api/ScmResExt/List` 异常不再阻断预览与图标分类。

### 4.2 同步协议取舍：不做增量同步服务

**结论：客户端维持「全量拉取、全量替换」，不在 Nas.Net 新增 NasExt 增量同步服务，也不新增变更日志表或版本游标。**

| 维度 | 理由 |
| --- | --- |
| 数据量 | 当前 148 条，全量响应约 10~20 KB；增量协议需变更日志/游标/墓碑，成本与出错面远大于节省的带宽 |
| 问题定位 | 客户端滞后源于「何时去拉」（后台改完不通知、离线恢复不补拉），不是「拉多少」；补触发时机即可，响应体仍可全量替换 |
| 职责边界 | Scm.Net 仅 CRUD，Nas.Net 负责读取分类；若 Nas.Net 再开一个面向客户端的 NasExt 读接口，会与 `/Api/ScmResExt/List` 形成双读入口，而 `file_types.rs` 已固定对接后者，徒增口径分叉 |
| 正确性风险 | 增量需处理删除墓碑、禁用/启用、`update_time` 精度与并发写、离线快照合并、多实例一致性；全量覆盖天然规避这些状态问题 |

后续如需进一步降低滞后与流量，按投入从低到高演进，**均不新增服务**：

1. **补齐触发时机（本期配套）**：§4.1 第 1 点的离线快照 + `verifyInBackground()` 联网成功强制刷新，必要时加 5~10 分钟低频轮询；
2. **条件请求（可选）**：`ScmResExtDvo` 继承 `ScmDataDvo` 已有 `update_time`，可基于 `max(update_time) + count` 生成弱 `ETag`，客户端带 `If-None-Match`，未变更返回 `304`、变更仍返回全量列表；不改接口路径、不加表、不加服务；
3. **SignalR 推送 / 真增量（不推荐本期）**：CRUD 在 Scm.Net 框架层，跨仓库挂钩或维护变更日志的耦合成本对几百条规则不成立。

## 5. 验收清单

按顺序验证，每步均通过才算 T0 后缀管理就绪：

1. **规则落库与接口**：管理页新增 `heic → 41`，`GET /Api/ScmResExt/List` 返回该条且 `row_status = Enabled`；重复 `codec` 被拒绝；
2. **新文件判定**：同步一个 `.heic` 文件 → `nas_res_file.kind = 41`，且进入图片分析队列；
3. **存量重算**：调用 `/Api/NasResFile/RecalcKind` → 旧 `.heic` 文件 `kind` 变为 `41`，`ver` 与同步状态不变；后台「后缀管理」页按钮待对接；
4. **覆盖与回退**：新增 `log → 32` 覆盖内置的 Text，新 `.log` 归 Code；禁用/删除该规则后 `.log` 回到内置判定；
5. **客户端联动**：客户端重启后规则生效，图片预览分流与相册 `kind=41` 口径一致。

## 6. 风险与注意事项

- **缓存一致性**：后台改规则后，NasHelper 缓存最多 1 分钟自动收敛，客户端需重启/重绑/联网恢复后全量重拉；多实例部署时各实例独立刷新，最终一致；
- **重算不动 `ver`**：这是最关键的约束，重算必须绕过 `PrepareUpdate`，否则会被双向同步识别为远端变更；
- **图片分析范围扩大**：把新后缀映射到 Image(41) 后，历史/新增该类文件会进入 EXIF 与 AI 分析队列，需评估后台分析负载；
- **内置表兜底语义**：`scm_res_ext` 预置规则与改造前 `NasHelper._ExtList` 的命中顺序保持一致，避免升级后既有文件类型判定发生回归；后续客户端移除内置表时，须先确保服务端默认规则已覆盖全部常用后缀。
- **多份内置兜底冲突**：服务端已统一到 `scm_res_ext` + `NasHelper.Rules`，但客户端三份内置表尚未移除，按 §4.1 收敛前两端仍可能给出不同分类，属于过渡期已知限制。
