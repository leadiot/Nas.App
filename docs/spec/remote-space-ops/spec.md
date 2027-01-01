# 远端空间操作扩展方案（根目录建目录 / 全空间上传 / 移动 / 移动端能力化）

> 状态：T8–T12 已落地代码（含职责分层、移动日志口径与同步根保护），待双端联调与真机实测。
> 关联：[私密文件鉴权与手动上传](../secret-file-auth/spec.md)、[P3 远端文件操作](../p3-remote-file-ops/spec.md)、[老版本兼容索引](../../compat.md)。

## 1. 已确认范围

1. **私密空间允许在根目录创建目录**；
2. **上传**：放开私密根目录上传，同时给设备 / 公共空间添加手动上传（两者都要）；
3. **移动**：先做设备 / 公共文件「移入私密」闭环，再扩展为通用目录间移动（两者都要）；
4. **移动端 `RemoteSpaceView`**：不按空间横向复制拆分，改为「通用列表壳 + 按能力纵向抽取 composable」；已达分叉阈值的 `SecretView`（锁屏壳）与 `TrashView`（恢复/清空）保持独立；
5. **空间写权限**：设备根 `/Devices` 与设备节点 `/Devices/<终端>` 不可上传 / 新建 / 删改；同步根（`/Devices/<终端>/<同步根>`、`/Public/<同步根>`）自身不可删除 / 改名 / 移出，但其内部可正常上传 / 新建 / 移入；公共根 `/Public` 不可上传 / 新建 / 删改；私密空间无同步根，私密根 `/Secret` 允许新建 / 上传 / 移入，根下一级目录及文件允许改名 / 删除 / 移出。空间根节点本身同时是路径绑定锚点，固定不可删改。详见 §11 / §14。
6. **交互决议**：「移动到…」允许在非私密空间（公共 / 设备）间跨空间移动；进入私密仅由独立的「移入私密」操作承担，可选私密子目录；同名冲突必须覆盖确认；目标目录树支持懒加载分页；打开下行 `Move=14` 分支；三处口令表单抽公共 composable；从私密移出到其它空间需二次确认。详见 §12 / §13 / §16。

## 2. 现状核对（函数级）

| 项 | 现状 | 结论 |
|---|---|---|
| 新建目录开关 | `src/composables/useRemoteExplorer.js:128` `canCreate = stack.value.length > 1`；桌面三视图与移动 `RemoteSpaceView` 共用 | 三个空间的根目录均不能新建，需按空间放开 |
| 服务端新建目录 | `NasResFileService.AddAsync:170-177` 在 `dir_id` 非法时回退 `GetRootDirId()`（公共根 `NasEnv.PathPublic`）；`NasResPublicService` / `NasResDevicesService` / `NasResSecretService` 各自独立继承 `ApiService`，只有 `NasResSecretService.GetRootDirId():101` 取 `/Secret` 根 | 统一 `POST /Api/NasResFile/Add` 无法把 `dir_id=0` 解析为私密根，需私密专用新建入口 |
| 私密上传 | `NasResSecretFileController.ValidateSecretAuth:218-252` 已支持 `dir_id <= 0` 自动定位 `/Secret` 根；`Upload/Prepare|Check|Chunk|Merge|Commit` 均已校验 `IsTokenValid` | 服务端已支持私密根目录上传，仅前端 `canCreate` 挡住 |
| 设备 / 公共上传 | 无手动上传入口；服务端 `NasFileController.UploadSmall/Chunk/Merge` 仅同步协议临时通道、匿名且跨用户共用 | 需新增带 Terminal 鉴权、按 `{userId}/{hash}` 隔离的通用上传接口 |
| 移动 | `NasResFileService.MoveAsync:435-479` 物理移动代码全注释，直接 `return true`；`NasFileTransferRequest` 已有 `files: List<long>`、`path: long`（目标目录 id）、`overwrite`；客户端无 move 命令 | 服务端要从零做实，客户端补命令与入口 |
| 服务职责 | `NasResSecretService : ApiService` 仅注入 `IJwtTokenHolder` + `IResHolder`，管口令/令牌/私密分页与 `GetRootDirId()`；`NasResFileService : ApiService` 持有 `SugarRepository<NasResFileDao>`、`EnvConfig` 与 CRUD / `Add*Log`；`NasResSecretFileController : ApiController` 已承接私密专用端点编排 | 私密门禁归 `NasResSecretService`，物理移动归 `NasResFileService.MoveAsync`，双端不重复实现 |
| 移动日志基建 | `NasOptEnums.Move = 14` 已定义；`NasLogFileDao.src` 存来源路径（更名日志已用）；`AddFolderLog` 按 `ListParentDao(resDao)` 把同一条 `nas_log_file` 分发到多个 `nas_log_folder`；上行 `PostFileAsync` 已实现 `DoMoveFile(src → path)` | 移动统一记一条 `Move`，源/目标目录链分别分发；`PostHashAsync` 的 `Move` 分支已打开，下行 `GetLogAsync` + 客户端 `download.rs` 已支持 `opt::MOVE` |
| 表结构 | `NasResFileDao` 与 `SyncResFileDao` 映射同一张 `nas_res_file` 表（见 `secret-file-auth/spec.md` §10.2） | 移动只需更新单表记录及物理文件，无双表同步问题 |
| 空间根路径 | `NasEnv.PathDevices` / `PathPublic` / `PathSecret`；各空间 `GetRootDirId()` 按 `path` 查 `nas_res_file` 根行 | 通用上传 / 移动的目标 `dir_id=0` 可按空间解析到对应根 |
| 同步根绑定 | `SyncCfgFolderDao`（`nas_cfg_folder`）以 `res_id + remote_path + local_path` 绑定同步根目录；客户端 `src-tauri/src/sync/remote.rs:33` `resolve_root()` 在 `res_id > 0` 时直接返回该编号 | 同步根被移动或改名会造成路径折算错位与批量误删；须在 `MoveAsync` / `UpdateAsync` 服务端禁止，见 §5.5 |
| 移动端视图 | `RemoteSpaceView.vue` 623 行，按 `space` 分支约 10 处；`DeviceView.vue` / `PublicView.vue` 各 10 行薄壳；`SecretView.vue` 279 行（锁屏壳）、`TrashView.vue` 308 行（独立） | 已有一层拆分，差异主要在「能力」而非「空间」 |
| 桌面端视图 | `DeviceView.vue` / `PublicView.vue` 各 327 行，实质差异约 14 行 | 横向复制的维护成本已显现，移动端不沿用 |

## 3. 需求 1：私密根目录创建目录

### 服务端

在 `NasResSecretFileController` 新增 `POST Folder/Create`（继承 Terminal 鉴权）：

```json
{ "secret": "<解锁令牌>", "dir_id": "0", "name": "新建文件夹" }
```

- 复用 `ValidateSecretAuth(secret, dir_id)`：`dir_id <= 0` 自动定位 `/Secret` 根，>0 校验 `user_id + type=Dir + IsSecretPath(dir.path)`；
- 复用 `NasResFileService.AddAsync` 的事务口径：含软删查重（活行冲突 / 软删行复活）、`user_id + name + dir_id` 唯一索引冲突转业务提示、`AddCreateLog` 操作日志；
- `dao.path = NasUtils.CombinePath(parent.path, name)`，再次断言 `IsSecretPath(dao.path)`，并 `type = Dir`、按服务端目录规则设置 `kind`；
- 确保物理目录在服务端存在（`_EnvConfig.GetNasPath(dao.path, user.codes)`），与上传 Commit 的目录创建口径一致。

### 客户端

- `src-tauri/src/api/files.rs`：新增 `secret_create_folder`（POST JSON，带 Terminal 头与 `secret`）；
- `src-tauri/src/commands/remote.rs`：`remote_create_folder` 在 `space == Secret` 时改走 `secret_create_folder`，`dir_id` 传 `current.value.id || "0"` 并附 `secret`（其余空间维持原路径）；
- `src/composables/useRemoteExplorer.js`：`canCreate` 增加 `allowRootCreate` 选项（仅 `secret` 传 `true`）：`computed(() => allowRootCreate || stack.value.length > 1)`；`confirmDialog()` 的 `create` 分支保持传 `current.value.id || "0"`；
- 双端私密页根目录「新建文件夹」按钮随之可用，无需额外模板改动。

## 4. 需求 2：全空间手动上传

### 服务端：抽出通用上传能力

复用现有 `NasFileMergeHelper.MergeAsync`（数字序 + 连续性 + 单片 ≤ 5 MB + 合并后 SHA-256）与 `NasResSecretFileController` 的上传流程，抽到公共服务 `Nas.Server/Res/File/NasResUploadService.cs`，按目标空间做权限与路径校验：

| 目标空间 | 鉴权 | 目标 `dir_id` 校验 | 临时区 |
|---|---|---|---|
| `secret` | Terminal + `IsTokenValid(userId, secret)` | 支持 `0` → `/Secret` 根；非 0 要求 `IsSecretPath(dir.path)` 且本人 | `nas-secret-{userId}-{hash}` |
| `public` | Terminal 登录态 | 支持 `0` → `/Public` 根；非 0 要求 `IsSecretPath` 为 false、路径位于 `/Public` 下且本人 | `nas-upload-{userId}-{hash}` |
| `devices` | Terminal 登录态 | 支持 `0` → `/Devices` 根；非 0 要求路径位于 `/Devices` 下且本人 | `nas-upload-{userId}-{hash}` |

统一契约（可由现有 `NasResSecretFileController.Upload/*` 重命名为通用 `NasResUploadController`，或保留旧路由并委派到服务）：

- `POST Upload/Prepare` `{ space, secret?, dir_id, name, size, hash, chunk_size }` → `{ uploaded, merged, chunk_size, hash }`
- `POST Upload/Check` `{ space, secret?, hash }`
- `POST Upload/Chunk` `{ space, secret?, hash, index, total }` + 二进制分片
- `POST Upload/Merge/{hash}` `{ space, secret?, total, size }`
- `POST Upload/Commit` `{ space, secret?, dir_id, name, hash, size, overwrite }` → `{ id, name, path }`

统一约束：单文件上限 2 GB、`NasEnv.MAX_CHUNK_SIZE = 5 MB` 硬限、Prepare 校验余量 ≥ 2× 文件大小、Commit 事务入库与同名冲突按 `overwrite` 处理、失败回滚并保留已传分片供续传。非私密空间 Commit 须与台账同事务写入 `NasOptEnums.Create`（新建）或 `Change`（覆盖）同步日志并分发到对应同步 folder（`_writeService.AddCreateLog` / `AddChangeLog`），客户端增量拉取后下载新文件；私密空间不写明文同步日志。私密路径的 `no-store` / `no-referrer` 响应头继续保留。

客户端口径：手动上传定位为同步之外的临时补传，双端在客户端统一限制单文件 20 MB（桌面走 `remote_upload_files` 路径版，移动端走 `remote_upload_bytes` 的 `input[type=file]` base64 版，共用同一上传协议）；超过 20 MB 的文件提示改走同步功能，服务端 2 GB 上限保持不变。

### 客户端

- `src-tauri/src/api/files.rs`：上传五段 API 泛化为 `space` + 可选 `secret`，URL 由 `space` 决定（复用既有 `api_url`）；
- `src-tauri/src/commands/remote.rs`：`secret_upload_files` 泛化为 `remote_upload_files(space, secret, dir_id, paths)`；私密强制要求 `secret` 非空，设备 / 公共传空；三空间均**不落本地临时副本**，保持流式 SHA-256、4 并发、3 次退避重试、Channel 进度、上传前后 `size + mtime` 复核；
- `src/api/index.js`：新增 `remoteUploadFiles(space, dirId, paths, secret, onEvent)`，`secretUploadFiles` 保留为私密薄封装；
- 前端入口：桌面 `DeviceView` / `PublicView` / `SecretView` 与移动 `RemoteSpaceView` 统一在工具条显示「上传」按钮（含根目录），用 `@tauri-apps/plugin-dialog` 选文件，完成后 `load()` 刷新；私密仍要求已解锁。

## 5. 需求 3：设备 / 公共空间移动

### 5.1 职责分层（已确认）

**私密规则归私密服务，文件搬运归文件服务**，不把整套物理移动塞进 `NasResSecretService`：

| 层 | 落点 | 职责 |
|---|---|---|
| 私密门禁与业务编排 | `NasResSecretService.MoveInAsync` | `IsTokenValid` + `IsSecretPath` + 源/目标归属校验，委托下层执行 |
| 通用移动引擎 | `NasResFileWriteService.MoveAsync(NasFileTransferRequest)` | 物理移动、目录级联重写、事务回滚、操作日志，一次实现供 T10 / T11 共用 |
| 入口 | `NasResSecretFileController.MoveIn` / `NasResFileController.Move` | Terminal 鉴权与参数解析，不含业务逻辑 |

- **后续重构（方案 B）**：`NasResFileWriteService`（纯业务服务）承载 `AddAsync`、`CheckMoveAsync` / `MoveAsync`、`UpdateChildPaths`、`EnsureNotSyncRoot` 与 `Add*Log`，供 `NasResFileService`、`NasResUploadService`、`NasResSecretService` 共同注入；`NasResFileService` 保留全部 public 方法签名薄委派，动态 WebAPI 路由不变。避免纯服务反向依赖动态 WebAPI 类，也避免把动态服务注册进 DI。
- `NasResSecretService` 不注入 `EnvConfig` / `SugarRepository<NasResFileDao>`，避免与 `NasResFileWriteService` 职责交叉或产生两份物理移动实现；`IsTokenValid`、`GetRootDirId`、`_tokenVersions` 等私密门禁仍集中在此服务，与 `GetPagesAsync` 口径一致。
- **引擎内硬校验**：`MoveAsync` 自身对「目标路径命中 `NasEnv.IsSecretPath` 但无有效私密令牌」直接拒绝，不依赖调用方的 `if` 分支；防止后续新增调用方把公共文件塞进私密空间（与 `vf/df` 旧路径绕过同源）。
- 若为了与现有 `Folder/Create`、`Upload/Commit` 风格一致，将 `MoveIn` 编排直接写在 `NasResSecretFileController` 亦可，但底层仍须委托 `MoveAsync`，且上述硬校验留在引擎内。

### 5.2 阶段一：移入私密（对应任务 T10）

**服务端做实 `NasResFileWriteService.MoveAsync(NasFileTransferRequest)`**（由 `NasResFileService.MoveAsync` 薄委派暴露动态路由）

- 入参语义维持现有定义：`files` 为源 `nas_res_file.id` 列表，`path` 为目标目录 `id`，`overwrite` 为冲突策略；
- 逐项校验：所有源与目标目录 `user_id == 当前用户`、活行；目标 `type == Dir`；禁止把目录移入自身或其子孙；禁止移动同步 folder 根及其祖先（§5.5）；同源同目录跳过；
- 物理移动：按 `src.path` / `dstPath = NasUtils.CombinePath(targetDir.path, src.name)` 取 `_EnvConfig.GetNasPath(path, user.codes)`，文件用 `System.IO.File.Move`，目录用 `Directory.Move`，目标已存在按 `overwrite` 覆盖或拒绝；跨卷回退为复制 + 校验 + 删源；
- 事务内更新 `nas_res_file`：文件改 `path` / `dir_id` / `modify_time`；目录级联重写全部子孙 `path` 与 `dir_id`（复用 `UpdateAsync` 的级联口径）；按 §5.4 写一条 `Move` 日志；任一失败整批回滚（含已完成的物理移动回退与日志）。

**`NasResSecretService.MoveInAsync`**

- 校验 `IsTokenValid(userId, secret)`，复用 `ValidateSecretAuth(secret, dir_id)` 口径（`dir_id <= 0` → `/Secret` 根）；
- 源 `ids` 必须 `user_id == 当前用户` 且 `!IsSecretPath(src.path)`，否则拒绝（防止把私密文件再移到私密或提权）；
- 逐项校验通过后委托 `NasResFileWriteService.MoveAsync`；分享记录无需额外清理，`NasAppShareHelper.ResolveFileAsync` 已拒绝私密路径。

**入口 `POST /Api/NasResSecretFile/MoveIn`**

```json
{ "secret": "<解锁令牌>", "ids": ["123", "124"], "dir_id": "0" }
```

- Controller 只做 Terminal 鉴权与参数解析，调用 `NasResSecretService.MoveInAsync`。

**客户端**

- `api/files.rs` 新增 `secret_move_in`；`commands/remote.rs` 新增 `remote_move_in_secret(secret, ids, dir_id)`；`lib.rs` 注册；
- 桌面 `DeviceView` / `PublicView`、移动 `RemoteSpaceView`（`space !== "secret"`）选中项新增「移入私密」；点击后弹出私密口令面板（复用移动 `SecretView` 的输入与 `secretUnlock` 流程，令牌仅存内存）→ 调接口 → 刷新列表；口令失效走现有 `onUnauthorized → lock()`。

### 5.3 阶段二：通用目录间移动（对应任务 T11）

- 服务端 `POST /Api/NasResFile/Move`（或复用已映射的 `MoveAsync` 动作）：入参 `{ ids, dir_id, overwrite, secret? }`；目标私密时要求 `secret` 并走 `NasResSecretService` 门禁，其余空间仅 Terminal 鉴权；`MoveAsync` 的引擎内硬校验兜底，跨空间移动按目标空间校验路径归属；
- 客户端 `remote_move(space, ids, target_dir_id, secret?)` + 目标目录选择器（弹层列出可选目录树，含当前空间根目录；跨空间目标按产品需要决定是否开放）；
- 双端设备 / 公共 / 私密页选中项新增「移动到…」，私密目标要求先解锁；
- **私密空间移动入口拆分（用户确认）**：原「移动到…」（目标树仅公共 / 设备、离开私密前二次确认）在私密页改标「移出私密」（`files.private.moveOutSecret`）；另增「移动到…」（`MOVE_WITHIN_SECRET` / `TOOLBAR_ACTION.MOVE_WITHIN_SECRET`），目标树仅列私密空间（`SECRET_TARGET_SPACES`），不弹离开私密确认，走 `remoteMove` + 有效私密令牌完成重选目录；双端工具条与顶栏「更多」菜单口径一致。

### 5.4 移动日志规则（已确认）

**普通移动统一记一条 `NasOptEnums.Move`（=14），不按同目录 / 跨目录拆成两种语义；仅跨私密边界时拆为来源 `Delete` / 目标 `Create`。**

| 场景 | `opt` | `src` | `path` | `nas_log_folder` 分发 |
|---|---|---|---|---|
| 同目录改名 | `Rename = 13`（或并入 `Move`） | 旧完整路径 | 新完整路径 | 按新父目录链 |
| 同目录 / 跨目录移动（两端均非私密） | `Move = 14` | 源完整路径 | 目标完整路径 | 源链 + 目标链各一条，指向同一条 `nas_log_file` |
| 移入私密（非私密 → 私密） | `Delete = 1` | 空 | 源完整路径（明文） | 仅源链，客户端删除本地原文件；私密侧不发明文日志 |
| 移出私密（私密 → 非私密） | `Create = 11` | 空 | 目标完整路径（明文） | 仅目标链，客户端下载新文件；私密侧不发明文日志 |
| 私密内移动 | `Move = 14` | `***` | `***` | 脱敏，无同步 folder 分发 |

- **依据**：`NasOptEnums.Move = 14` 已定义，`AddRenameLog` 已用 `NasLogFileDao.src` 表达「从哪来」，上行 `NasFolderService.DoMoveFile`（`:1304`）的语义就是 `dto.src -> dto.path`。普通移动不拆 Delete + Create，以保留移动原子性与来源、避免同一同步根下先删后建导致重复下载；但移入私密后文件已脱离同步范围，脱敏 `Move` 日志中的 `***` 无法让客户端定位并删除本地原文件，因此跨私密边界必须拆为单侧 Delete / Create（目录的 Delete 由客户端 `delete_dir` 级联处理子孙台账）。
- **跨目录分发**：`AddFolderLog` 目前只按移动后的 `resDao.dir_id` 追溯 `ListParentDao`，源目录所在同步文件夹会漏事件。`Move` 分支需额外按 `src` 解析源父目录链，给同一条 `nas_log_file` 补写 `nas_log_folder` 分发记录（`nas_log_file` 类注释已明确「同一个操作日志可能会有多个目录侦听」）。
- **事务与脱敏**：日志写入放在移动事务内，任一步失败整批回滚且不留日志；私密侧不写明文路径与文件名，避免 `/Secret/...` 落进日志表。
- **下行现状**：`NasFolderService.PostHashAsync`（`:683-764`，原文档误记为 `GetFileAsync`）此前仅处理 `Create` / `Change`；现已打开 `NasOptEnums.Move` 分支并复用 `DoMoveFile(token, dto, result)`。服务端发起的移动写入 `Move=14` + `src/path` 后，由 `GetLogAsync` 下发，客户端 `sync/download.rs` 已按 `opt::MOVE` 做本地物理移动与台账改写。

### 5.5 同步 folder 根目录保护（已确认）

**任何同步 folder 的根目录及其祖先目录，一律禁止移动、改名。** 服务端为唯一可信校验点，前端同步禁用。

- **原因**：`nas_cfg_folder` 以 `res_id + remote_path + local_path` 硬绑定同步根（`SyncCfgFolderDao.cs:178,52,59`）；客户端 `src-tauri/src/sync/remote.rs:33` `resolve_root()` 在 `folder.res_id > 0` 时直接返回该编号，全量 / 增量扫描均以该 `res_id` 为根折算 `remote_path` 与本地路径。一旦同步根被移动或改名：
  - `res_id` 仍指向旧节点，但 `nas_res_file.path` 已变，两端路径折算错位；
  - 下行日志按旧 `remote_path` 前缀匹配失效，触发批量误删、整目录重下；
  - `local_path` 与 `remote_path` 失去对应关系，双向同步产生孤儿文件。
- **校验落点**：`NasResFileWriteService.MoveAsync` 与 `NasResFileService.UpdateAsync`（更名）共用同一个断言 `NasResFileWriteService.EnsureNotSyncRoot(userId, srcDao)`，避免经「移动」或「更名」两条路径绕过：
  1. 查当前用户启用中的同步配置：`user_id == userId && row_status == Enabled`（口径同 `NasFolderService.ListFolderDao:2193`、`NasResTrashService.ListFolderDao:708`）；
  2. 对每个待移动 / 改名的源目录，命中以下任一即拒绝：`src.id == cfg.res_id`、`src.path == cfg.GetStoragePath(cfg.remote_path)`，或 `cfg.GetStoragePath(cfg.remote_path)` 位于 `src.path` 之下（即待移动目录是同步根的祖先，会把同步根一并带走）；
  3. 命中抛业务提示「该目录为同步目录根（或其上级），不能移动或改名」，须在物理移动、级联重写与日志写入之前执行，整批拒绝且不留半移动状态。
- **不影响的范围**：同步根内部的子目录与文件可自由移动 / 改名，也可移出同步根；把文件移入同步根或其子目录同样合法——限制只针对「被移动 / 改名的源本身是同步根或同步根的祖先」。
- **前端口径**：选中项操作菜单与目标目录选择器对命中的同步根隐藏 / 禁用「移动」「移动到…」「重命名」并提示原因；服务端仍做最终兜底校验（含绕过前端直接调接口的场景）。

## 6. 需求 4：移动端 `RemoteSpaceView` 能力化重构

**结论：不复制成 4 份视图，按能力纵向抽取。**

- `RemoteSpaceView.vue` 保留通用列表壳：目录栈、分页/触底加载、搜索、选择、路径导航、行渲染；
- 按能力抽 composable（与 `useRemoteExplorer` 同级，放在 `src/composables/`）：
  - `useRemoteUpload(space, getSecret)`：文件选择、校验/分片进度、根目录可上传开关、锁屏中止；
  - `useRemoteMove(space, getSecret)`：移入私密、通用移动、口令面板状态；
  - `useSecretTicket(getSecret)`：收敛现有 `ensureTicket` / 票据缓存与到期清理；
- 各空间通过 `capabilities` 配置或具名 slot 装配能力，例如 `secret: { upload: true, move: true, ticket: true, share: false }`、`public/devices: { upload: true, move: true, secretMoveIn: true, share: true }`；
- 保留 `SecretView.vue`（锁屏壳）与 `TrashView.vue`（恢复/清空）独立，二者交互模型已与列表浏览分叉；
- **后续拆分判据**：某空间专有逻辑超过组件约 30%，或出现独立生命周期（锁屏、编辑态、恢复态）时，才把该空间拆成独立视图并复用上述 composable，避免把通用列表代码复制多份。
- **移动端操作入口收敛**：顶栏只常驻「刷新」，其余动作收进 `ScPopupMenu`「更多」——创建目录、上传、移动到、移入私密（非私密空间）、锁定（私密空间），分隔线后常驻「选择 / 全选 / 反选 / 退出选择」（`divider` 项须与菜单项分开定义，避免被当作 `<hr>` 吞掉）。多选态可由列表长按行（450ms，位移 ≤8px，同时勾选该行）或菜单「选择」进入；「全选」取 `useTable::toggleAll`（已全选时置灰）、「反选」对当前已加载 `items` 取差集，三项未进入选择态或列表为空时置灰；「退出选择」仅由菜单承载，顶栏与底部不再放重复退出按钮；另可通过返回键退出选择态，点行切换勾选。勾选后「移动到 / 移入私密」依赖 `useRemoteExplorer::selectedIds` 与 `canModifySelection`，未勾选时菜单置灰，移动成功后自动退出选择态。左滑仅保留详情 / 分享 / 改名 / 删除，移除重复的移动两项；选择态下禁用左滑与创建目录 / 上传 / 锁定。

## 7. 任务拆解

| 任务 | 内容 | 依赖 |
|---|---|---|
| T8 | 私密根目录新建目录（服务端 `Folder/Create` + 客户端 `canCreate` 按空间放开） | 无 |
| T9 | 通用上传服务与三空间上传入口（复用分片与大文件细则） | T8 |
| T10 | `MoveAsync` 做实（含私密目标硬校验与单条 `Move` 日志）+ `NasResSecretService.MoveInAsync` + `MoveIn` 接口 + 设备/公共「移入私密」 | 无 |
| T11 | 通用目录间移动 + 目标目录选择器 | T10 |
| T12 | 移动端 `RemoteSpaceView` 能力化重构 + 双端构建与单元测试 | T8–T11 |

## 8. 验收要点

1. 设备根 / 设备节点、公共根均不可新建（按钮置灰、直接调接口也被拒绝）；公共 / 设备同步根与私密根、内部子目录可新建并正常刷新可见、可再建子目录；
2. 私密根目录可直接上传，小文件与大文件（>40 MB 多片）内容与源文件逐字节一致，旧 `vf/df` 401、新端点 200；
3. 公共根目录与子目录、设备子目录均可上传，分片断点续传、2 GB 上限、余量校验生效；设备一级目录上传按钮禁用，绕过前端直调 `Upload/Prepare|Commit` 同样返回 `api.state.devices.root_readonly`；非私密空间 Commit 生成 `Create`/`Change` 同步日志并分发到对应同步 folder，客户端增量同步后本地出现新文件（或更新覆盖文件）；
4. 设备 / 公共文件「移入私密」需先验证口令，物理文件与 `nas_res_file.path` / `dir_id` 同步更新，目录移动级联正确，旧路径 401、新端点 200；
5. 禁止把目录移入自身子孙，禁止跨用户移动，冲突按 `overwrite` 处理，任一步失败整批回滚且无孤儿记录；同步 folder 根目录及其祖先目录不可移动或改名（绕过前端直调 `MoveAsync` / `UpdateAsync` 同样拒绝），同步根内的子目录与文件移动、移入同步根不受影响；
6. 通用移动在同空间内正常，目标为私密时要求口令；直接调 `MoveAsync` 把公共文件移入私密而无令牌时被引擎硬校验拒绝；
7. 普通移动每次仅写一条 `NasOptEnums.Move` 日志，`src` 为源完整路径、`path` 为目标完整路径，跨目录时源链与目标链各有一条 `nas_log_folder` 分发；移入私密向来源链写明文 `Delete`（客户端本地移除原文件）、移出私密向目标链写明文 `Create`（客户端下载新文件），私密侧不写明文日志，失败回滚不留日志；
8. 锁屏后私密令牌、票据、上传任务与预览缓存均清空；
9. 移动端设备 / 公共 / 私密页操作入口与桌面端口径一致，无重复列表代码复制；
10. 移动端顶栏「更多」菜单含创建目录 / 上传 / 移动到 → 移入私密（设备、公共）或 移动到 → 移出私密（私密）/ 更名 / 删除 / 锁定（私密）及选择 / 全选 / 反选 / 退出选择，刷新常驻；长按行或菜单「选择」可进入多选态，全选 / 反选只对当前已加载条目生效且未进入选择态时置灰；勾选后移动到 / 移入私密 / 移出私密 / 删除生效，恰好勾选 1 项时更名生效，操作成功后退出选择态，未勾选时这几项置灰；更名 / 删除同样遵循条目级写权限，删除项以危险色标注；左滑保留单条详情 / 分享 / 改名 / 删除，无重复移动入口。

## 9. 风险与兼容

- `MoveAsync` 做实后，服务端其它调用方（若有）会首次真正移动文件，需确认无依赖「空操作」的旧流程；
- 下行 `Move=14` 分支已打开（`PostHashAsync` 复用 `DoMoveFile`）；`PostFileAsync` 的 `dto.src` 路径折算仍注释，若客户端经该入口提交移动日志，需先统一 `src` 折算口径；
- 跨盘移动（`File.Move` 不支持跨卷）需回退为「复制 + 校验 + 删除源」，并纳入事务回滚；
- 相册与缩略图索引依赖 `path`，目录移动级联后需按现有增量维护口径校准；
- 设备 / 公共上传与移动端能力化重构涉及两端共用组件，改动后需 `cargo test --lib`、`dotnet build`、`vite build` 全通过，并在 `npm run tauri dev` 中实测桌面与移动端。

## 10. 落地核对（实际路由与文件）

| 层 | 文件 / 端点 | 说明 |
|---|---|---|
| 服务端上传 | `Nas.Server/Res/File/NasResUploadService.cs`、`Nas.Net/Controllers/NasResUploadController.cs` | 通用上传服务 + `/Api/NasResUpload/Upload/{Prepare,Check,Chunk,Merge/{hash},Commit}`；`NasFileMergeHelper` 移入 `Nas.Server/Res/File` 并改为 public，公共与私密合并共用；旧 `/Api/NasResSecretFile/Upload/*` 保留并委派到服务 |
| 服务端建目录 / 移入私密 | `Nas.Net/Controllers/NasResUploadController.cs`、`NasResSecretFileController.cs`、`Nas.Server/Res/File/NasResUploadService.cs` | `POST /Api/NasResUpload/Folder/Create` 三空间通用建目录（复用 `ValidateAuth`）；旧 `POST /Api/NasResSecretFile/Folder/Create` 薄委派；`POST /Api/NasResSecretFile/MoveIn` |
| 服务端移动引擎 | `Nas.Server/Res/File/NasResFileWriteService.cs`、`Nas.Server/Res/File/NasResFileService.cs`、`Nas.Server/Res/Secret/NasResSecretService.cs` | `MoveInAsync` 做私密门禁与编排，`NasResFileWriteService.MoveAsync`（由 `NasResFileService.MoveAsync` 薄委派暴露 `POST /Api/NasResFile/Move`）做物理移动 / 级联 / 同步根保护 / 单条 `Move` 日志双链分发 / 整批回滚；`UpdateAsync` 同样执行同步根保护；`AddAsync` / `UpdateAsync` / `DeleteAsync` 执行设备根层级写保护 |
| 客户端 API / 命令 | `src-tauri/src/api/files.rs`、`commands/remote.rs`、`api.rs`、`lib.rs` | `create_folder`（三空间统一）、`secret_move_in`、`move_items`、`remote_dir_children`（按 `space + dir_id` 懒加载直接子目录，`dir_id="0"` 返回空间根项）、`remote_upload_files(space, secret, dir_id, paths, ...)` |
| 前端能力 | `src/composables/useRemoteCapabilities.js`、`useRemoteUpload.js`、`useRemoteMove.js`、`useRemoteExplorer.js` | 层级谓词 `isWriteParentBlocked`（父目录写）/ `isEntryModifyBlocked`（目录删改）统一驱动按钮，`canUploadHere` 统一双端上传开关；`isDevicesRootLayer` / `isSpaceRootPath` 从 `path` 派生层级，与服务端静态策略对齐；`SecretPasscodeDialog.vue` 与 `MoveTargetDialog.vue` 双端共用，口令令牌仅存内存 |
| 前端树组件 | `src/components/ScTree.vue`、`ScTreeNode.vue`、`src/views/common/scExamples/TreeExample.vue` | 通用懒加载单选树：容器持有展开态与子节点缓存，节点递归展示；`MoveTargetDialog` 双端共用，设备根与终端一级目录不可选但可展开 |
| 验证 | `dotnet build Nas.Net`、`cargo test --lib`、`vite build` | 0 警告 0 错误、265 passed、构建通过；双端联调待执行 |

## 12. 交互决议（用户确认 2 / 3 / 4 / 5 / 8 / 9）

| # | 决议 | 落地 |
|---|---|---|
| 2 | 「移动到…」允许跨空间（不含私密） | `MOVE_TARGET_SPACES` 只列 `public` / `devices`（设备根层级只读，不作为目标展示）；进入私密不走「移动到」，一律由「移入私密」完成。服务端 `MoveAsync` 目标或源涉及私密路径时引擎内硬校验 `secret`，从私密空间移出时仍需有效令牌 |
| 3 | 「移入私密」可选子目录 | `requestMoveInSecret` 打开仅私密空间的目录树供选择（默认根目录项），未解锁先弹口令面板；`NasSecretMoveInRequest.dir_id` 沿用，服务端 `ValidateAuth` 校验私密归属 |
| 4 | 同名冲突需要覆盖确认 | 新增 `POST /Api/NasResFile/CheckMove` 与 `remote_move_check`，与 `MoveAsync` 共用 `BuildMovePlanAsync` 预检；`MoveTargetDialog` 确认目标后若有冲突，弹 `ConflictConfirmDialog` 列出同名项，确认后以 `overwrite=true` 执行（服务端仍做覆盖前源存在校验与整批回滚） |
| 5 | 文件较多时支持分页查询 | 文件列表沿用 `useTable` 分页 / 触底加载；目标目录树采用懒加载（`ScTree` + `remote_dir_children`）：仅按 `space + dir_id` 分页返回直接子目录，不做全树扫描；每个父节点由服务端按 `type=目录` 过滤后直接分页（每页 `DIR_CHILDREN_PAGE_SIZE`=500），`has_more` 由 `total_items` 直接推断（不再全量扫描），返回 `{ items, total, hasMore }`；展开节点逐层加载，超出部分由树内「加载更多」翻页 |
| 8 | 打开下行 `Move=14` 分支 | `PostHashAsync` 打开 `NasOptEnums.Move` 分支复用 `DoMoveFile(token, dto, result)`；`GetLogAsync` + `sync/download.rs` 已支持 `opt::MOVE` |
| 9 | 抽离口令表单 | 新增 `useSecretPasscodeForm.js`，`SecretPasscodeDialog.vue` / `SecretLockCard.vue` / `mobile/remote/SecretView.vue` 共用状态查询、长度与一致性校验、解锁提交；新增 `RemoteMoveDialogs.vue` 收敛四个视图的移动弹层绑定 |

- 服务端 `GET /Api/NasResUpload/RootDirs` 返回三空间真实根目录编号，供「移动到」（`public` / `devices`）与「移入私密」（`secret`）定位根项；客户端 `Space::root_path()` 与服务端 `NasEnv.Path*` 对齐。
- **数十万文件规模下的目标选择器**：原 `remote_dir_tree` 全树遍历（上限 5000 目录）在目录量大时首屏慢、且扁平分页会切断父子层级；现由 `remote_dir_children` 按 `space + dir_id` 懒加载直接子目录，`ScTree` 逐层展开并支持每层「加载更多」，只请求用户实际展开的分支。设备空间根与终端一级目录由 `isDevicesRootLayer` / `isSpaceRootPath` 判定为不可选但可展开，服务端 `NasResSpacePolicy` 仍做最终硬校验。全局跨层级目录名搜索需要服务端新增递归检索接口，本次未包含。
- `MoveAsync` 新增设备根层级目标与源校验（复用 `EnsureNotDevicesRootLayer`），防止绕过前端把文件移入设备一级目录。

## 11. 空间根层级写权限口径（用户确认）

| 空间 | 根层级位置 | 创建 | 删除 | 修改（改名） | 上传 |
|---|---|---|---|---|---|
| `devices` | `/Devices`，直接子项为设备节点 | ✗ | ✗ | ✗ | ✗ |
| `public` | `/Public` | ✗ | ✗ | ✗ | ✗ |
| `secret` | `/Secret` | ✓ | ✗（根节点自身）/ ✓（根下一级条目） | ✗（根节点自身）/ ✓（根下一级条目） | ✓ |

- **写权限口径（用户确认）**：设备根 `/Devices` 与设备节点 `/Devices/<终端>`、公共根 `/Public` **不可上传 / 新建 / 删改**（设备节点与同步根由同步注册生成）。
- **私密空间无同步根约束**：`/Secret` 根允许新建 / 上传 / 移入；根下一级目录及文件（`/Secret/<条目>`）与更深层级允许改名 / 删除 / 移出。根节点 `/Secret` 自身仍是路径锚点，仅限制对根节点自身的改名 / 删除 / 移出（`api.state.space.root_readonly`）。
- 同步根（`/Devices/<终端>/<同步根>`、`/Public/<同步根>`）**自身不可删除 / 改名 / 移出，但其内部可正常上传 / 新建 / 移入**；同步根内部与更深层级完全可写。
- 同层文件（非目录条目）不受删改限制（规则表 `DirectoryOnly`）。
- **打标签**遵循同一套条目级写权限（`canModifyEntry`），且**只有文档**（`FILE_TYPE.DOC`）可打标签；批量入口要求选择集中至少含一个文档，目录不参与标签。
- `/Devices`、`/Public`、`/Secret` 三个根节点本身同时是路径绑定锚点，固定不可删除 / 改名 / 移动。
- 删除 / 改名入口本次已开放：桌面工具栏与移动端顶栏「更多」菜单、左滑按 `useRemoteCapabilities` 的 `rename` / `delete` 与 `useRemoteExplorer::canModify`（设备根层级为 false）统一驱动，服务端仍有硬校验。
- 服务端统一校验点（不依赖前端）：所有写校验只查 `Nas.Server/Res/File/NasResSpacePolicy.cs` 的静态规则表（详见 §14），层级由 `NasEnv` 纯路径谓词推导，不持久化到 `nas_res_file`：
  - `NasResUploadService.ValidateAuth`（上传默认 `Operation.Upload`、建目录传 `Operation.Create`）；
  - `NasResFileWriteService.AddAsync`（`Create`）、`BuildMovePlanAsync`（目标 `MoveTarget` + 源 `MoveSource`）；`NasResFileService.UpdateAsync`（`Rename`）、`DeleteAsync`（`Delete`）。
- **层级只读目录（用户确认）**：设备三级目录（`/Devices/Windows/Temp`）与公共 / 私密二级目录（`/Public/Test`）只限制**该目录自身**——不能作为新建 / 上传 / 移入的父目录，目录本身不可改名 / 删除 / 移出；同层文件与更深层级不受影响。规则在策略表中以 `DirectoryOnly` 标记，条目级操作（Rename / Delete / MoveSource）仅在条目确为目录时命中。
- 失败分别抛 `NasApiState.DevicesRootReadonly = "api.state.devices.root_readonly"`、`DevicesDirReadonly = "api.state.devices.dir_readonly"`、`SpaceRootReadonly = "api.state.space.root_readonly"`、`SpaceDirReadonly = "api.state.space.dir_readonly"`，三语包一一对应。

## 13. 余下歧义决议（用户确认 6 / 7 / 10 / 11 / 12）

| # | 决议 | 落地 |
|---|---|---|
| 6 | 未设口令时「移入私密」维持先设口令 | 不在目标选择流程顺带设置口令，`requestMoveInSecret` 先弹 `SecretPasscodeDialog` |
| 7 | 2 GB 单文件上限维持仅手动上传生效 | 同步上传沿用旧口径，`NasResUploadConst.MAX_UPLOAD_SIZE` 仅作用于 `/Api/NasResUpload/*` |
| 10 | 根目录与设备一级目录不可删改；本次开放删除 / 改名入口 | `NasResSpacePolicy` + `NasApiState.SpaceRootReadonly` 服务端硬校验；`useRemoteCapabilities` 的 `rename` / `delete` 与 `useRemoteExplorer::canModify` 驱动双端入口（桌面工具栏 + 移动端顶栏菜单与左滑） |
| 11 | 从私密移出到公共 / 设备需二次确认；另提供仅私密目录的「移动到」 | `useRemoteMove` 的 `leaveSecretOpen` 与 `RemoteMoveDialogs` 中的 `files.remote.leaveSecretTitle` / `leaveSecretConfirm` 弹层仅由「移出私密」（`MOVE`）触发；私密「移动到」（`MOVE_WITHIN_SECRET`）目标树限 `SECRET_TARGET_SPACES`，不弹该确认 |
| 12 | 上行 `Move=14` 折算口径暂不统一 | `PostHashAsync` 下行 Move 分支保持打开；`PostFileAsync` 的 `dto.src` 折算维持注释，待客户端上行移动日志启用时再统一 |

## 14. 静态写权限策略（用户确认：按空间固定的静态规则）

**决策：不在 `nas_res_file` 增加 `level` 或权限字段。** 层级是 `path` 的派生值，新增 / 更名 / 移动 / 目录级联重写都会维护 `path`，持久化层级会造成双写漂移；上传判的是父目录、删改判的是条目自身，两者天然差一层，静态语义锚点用路径谓词表达更直接。若将来需要按单个目录自定义只读 / 禁上传（动态规则），再加跟随 `res_id` 的 `perm_mask` 或独立策略表，而非层级数字。

**单一策略入口**：`Nas.Server/Res/File/NasResSpacePolicy.cs` 用一张 `(space, layer, operation) → state` 静态规则表承载全部空间写权限，按优先级首条命中；未命中即允许。`NasEnv` 只保留 `IsUnderPath` / `IsDirectChildOf` / `IsDevicesRoot` / `IsRemoteSpaceRoot` 纯路径谓词。

| 空间 | 层级 | Create / Upload / MoveTarget（判父目录） | Rename / Delete / MoveSource（判条目） | 失败状态键 |
|---|---|---|---|---|
| devices | `/Devices` 根 | ✗ | ✗ | `api.state.devices.root_readonly` |
| devices | `/Devices/<终端>` 设备节点 | ✗ | ✗（仅该目录；同层文件 ✓） | `api.state.devices.root_readonly` |
| devices | `/Devices/<终端>/<同步根>` | ✓ | ✗（仅该目录；同层文件 ✓） | `api.state.devices.dir_readonly` |
| devices | 同步根内部及更深层级 | ✓ | ✓ | — |
| public | `/Public` 根 | ✗ | ✗ | `api.state.space.root_readonly` |
| public | `/Public/<同步根>` | ✓ | ✗（仅该目录；同层文件 ✓） | `api.state.space.dir_readonly` |
| public | 同步根内部及更深层级 | ✓ | ✓ | — |
| secret | `/Secret` 根 | ✓ | ✗（仅根节点自身；根下一级条目 ✓） | `api.state.space.root_readonly`（仅根节点自身） |
| secret | `/Secret/<条目>` 及更深层级 | ✓ | ✓ | — |

服务端 6 个校验点全部只调 `NasResSpacePolicy.Require`：`NasResUploadService.ValidateAuth`、`NasResFileWriteService.AddAsync` / `BuildMovePlanAsync`（目标与源）、`NasResFileService.UpdateAsync` / `DeleteAsync`。前端 `useRemoteCapabilities` 与 Rust `Space` 的层级判定对齐同一矩阵；调整静态权限只需改策略表与对应能力表，无需数据库迁移。

## 15. DI 注册边界

`Nas.Server` 中继承 `ApiService` / `AppService` 的类实现 `IApiService` / `IAppService`（带 `[DynamicWebApi]` + `IDynamicWebApi`），由 `AddDynamicWebApi()` 的 `DynamicWebApiControllerFeatureProvider` 识别为动态 WebAPI 控制器，MVC `ActivatorUtilities` 按请求实例化——**仅作为动态路由入口**时只要求其构造参数在 DI 中已注册，不要求自身注册。

但**只要某个 Nas 服务（无论是否继承 `ApiService`）被手写 Controller 或其它服务构造注入，就必须在 `Nas.Net/Configure/Startup/ScmStartup.cs` 的 `// 自定义服务` 处显式注册**，否则激活手写 Controller 时抛 `Unable to resolve service for type ...`。当前三项：

```csharp
services.AddScoped<NasResFileWriteService>();
services.AddScoped<NasResUploadService>();
services.AddScoped<NasResSecretService>(); // ApiService 派生类，被 NasResSecretFileController 注入
```

其中 `NasResFileWriteService` 为纯业务服务，承载物理写与日志；`NasResUploadService` 被 `NasResUploadController` 与 `NasResSecretFileController` 注入；`NasResSecretService` 承载私密门禁与「移入私密」编排，虽是动态路由入口，仍因 `NasResSecretFileController.MoveIn` 注入而需登记。不要把内部服务加入 `appsettings.json` 的 `Project.Service`（会额外暴露为动态 WebAPI 控制器）。后续新增「被手写 Controller 注入的 Nas 服务」按同一位置注册即可。

## 16. 回收站永久清空的辅助元信息与相册分析台账口径

- **回收站不提供打标签 / 写备注入口**：桌面 `TrashView.vue` 移除批量标签与行内标签 / 备注按钮及 `FileMetaDialog`；移动端 `TrashView.vue` 原本无此入口。软删除期间既有标签关联、备注与相册分析台账全部保留，恢复后仍可见。
- **永久清空时同步清理辅助元信息**：`NasResTrashService.PostClearAsync` 的文档与目录清空路径在物理删除 `nas_res_file` 台账的同时，调用公共 `NasResFileAuxRefHelper.RemoveByResIdsAsync`，按 `res_id` 清理 `nas_res_file_tag` 关联行并按 `tag_id` 分组递减 `nas_res_tag.qty`（带 `qty >= count` 防护），同时删除 `nas_res_file_meta` 备注行；目录清空在事务内处理级联子孙文档。
- **单一实现（辅助元信息）**：`NasResFileAuxRefHelper` 统一承载文件级辅助元信息清理：`RemoveByResIdsAsync` 供永久删除场景同时清理标签与备注，`RemoveTagsByRefIdsAsync` 供 `NasResFileTagService.DeleteAsync`（主动移除标签）复用同一份 qty 维护逻辑，避免两处口径漂移。
- **永久清空时同步清理相册分析台账**：`NasDocImageRefHelper.RemoveByResIdsAsync` 按 `res_id` 物理删除 `nas_doc_image` 及其 `nas_doc_image_color` / `nas_doc_image_face` 子行，并回退：
  - `nas_doc_image_date.qty`：按 `create_date` / `shoot_date` 递减（仅统计启用状态图片，与 `NasDocImageLocationHelper.Rebuild()` 口径一致）；
  - `nas_doc_image_location.qty`：按 `location_id` 递减；自定义封面 `cover_res_id` 指向被删资源时由 `NasDocImageLocationHelper.ResetInvalidCoversAsync` 失效回退（置 0 后取组内最新一张启用状态照片，与 `Rebuild()` 一致）；
  - `nas_doc_image_face_group.qty` / `face_id`：由 `NasDocImageFaceGroupHelper.RemoveFacesAsync` 递减计数，代表人脸被删时改指向同组剩余人脸，组内无人则 `face_id=0, qty=0`；`ImageAnalysisService.ResetAsync` 复用同一份逻辑。
  - `nas_doc_image_cat` 为静态分类字典，不受影响；`nas_doc_image_tag` 已随历史迁移 DROP。
- **派生缓存与台账的删除顺序**：`NasDocImageRefHelper` 在删除人脸行之前取出 `face_image` 文件名并返回，调用方在事务内完成台账清理、事务外调用 `NasDerivedCache.DeleteForResFiles(thumbRoot, userCodes, faceRoot, resIds, faceImages)` 精确删除缩略图与人脸裁剪图，避免先删台账导致缓存查不到、或先删缓存导致台账残留。
- **两条永久删除链路统一**：`NasResTrashService`（回收站清空）与 `NasFolderService`（同步下行 `dss == Delete` 物理删除）均接入同一份 `NasDocImageRefHelper`；`NasFolderService` 物理删除 `SyncResFileDao` 与 `NasResFileDao` 同属 `nas_res_file` 表、共享主键。

## 17. 桌面单行工具栏与更名口径

- **单行不换行**：所有共用 `.toolbar` / `.toolbar-group` 的列表页统一 `flex-wrap: nowrap`，保持 `overflow: visible` 以免裁切弹出菜单；桌面窗口最小宽度 800px 足够容纳常驻项。`.toolbar-text` 单行省略且不挤压动作组。
- **溢出动作收进「更多」**：新增通用 `ScToolbarActions.vue`（`actions` + `primaryKeys` + `@select`），动作仅以 key 标识、文案全部走 `labelKey` 状态化渲染。动作键与远端常驻项集中在 `src/enums.js` 的 `TOOLBAR_ACTION` / `REMOTE_TOOLBAR_PRIMARY_KEYS`。
- **远端三视图单一来源**：`useRemoteToolbarActions.js` 统一生成设备 / 公共 / 私密的动作清单与分发；常驻「上级 / 新建文件夹 / 上传」，其余按顺序「移动到 → 移入私密（设备、公共）/ 移动到 → 移出私密（私密）/ 添加标签 / 更名 / 删除」进入「更多」菜单并保留各自的禁用与危险态。同步日志页的「清空」同样收进「更多」。
- **更名同步 `label`**：`nas_res_file.label` 为展示名称，与 `name` 同步。`NasResFileService.UpdateAsync` 在 `Adapt` 后强制 `dao.label = model.name`；Rust `rename_item` 的 PUT 载荷同步写入 `label`；同步下行 `NasFolderService` 的 `UpdateResDirDao` / `UpdateResFileDao` 与复制覆盖路径同步更新 `label`，避免界面仍显示旧名。

## 18. JWT 中间件忽略规则与上传鉴权上下文

- **现象**：私密空间已解锁、创建目录正常，但手动上传的 `Prepare` 等端点返回 `api.state.secret.locked`；Debug 日志显示 `【NasSecret.Token】:reject user mismatch (tokenUser=..., cached=1): userId=1000000000000000001`。
- **根因**：`userId=1000000000000000001` 正是 `UserDto.SYS_ID`，即 `new ScmToken()` 的默认 `user_id`——上传请求中 `IJwtTokenHolder` 是空上下文。`Scm.Net/Scm.Core/Configure/Middleware/JwtMiddleware.cs` 的 `_ignoreUrl` 含宽泛子串 `"/upload/"`（原为静态资源 `/upload/...` 放行），`/Api/NasResUpload/Upload/*` 与 `/Api/NasResSecretFile/Upload/*` 路径经 `.ToLower()` 后同样命中，被直接 `return _next(context)` 跳过令牌注入；而 `Folder/Create` 路径不含 `"/upload/"`，故建目录正常。同时 `NasResUploadConst.GetUserId` 原先仅判断 `token.user_id <= 0`，空上下文回退为 `SYS_ID` 后被误报成 `secret.locked`。
- **修复**：
  - `JwtMiddleware.IsIgnoreApi` 对 `/api/` 前缀一律不忽略，业务 API 强制解析并注入令牌上下文；`JwtMiddleware.Invoke` 改为 `async Task` + `await _next(context)`，确保 `finally { holder.Clear(); }` 在整条请求管线完成后执行，不再提前清理 `AsyncLocal`。
  - `NasResUploadConst.GetUserId` 增加空上下文判定（`id` 为空且 `terminal_id <= 0` 且 `digest` 为空），空上下文直接抛 `api.state.unauthorized`，不再回退为 `SYS_ID`。
- **方案决议（A）**：经影响面评估，用户确认保留全部三项改动（不做接口改名绕开）。全仓核对后，原先命中 `"/upload/"` 子串的 `/api/` 路径仅 10 个：`NasResUploadController` 的 `Upload/{Prepare,Check,Chunk,Merge,Commit}` 与 `NasResSecretFileController` 的同样 5 个旧端点；均为受全局 `RequireAuthorization()` 保护的业务接口，跳过的只是已认证用户上下文注入，未登录请求认证层原本就拒绝。不改名可避免新旧客户端 / 服务端 404 不兼容，也避免宽泛忽略规则残留后被后续新增端点再次踩中。
- **部署要求**：`Nas.Net` 通过 `Libs/net11.0/Scm.Core.dll` 引用基础库；需先编译 `Scm.Net` Release 并同步 `Scm.Core.dll` 到 `Nas.Net/Libs/net11.0/`（及服务器运行目录），再编译发布 `Nas.Net`，服务器必须同时更新 `Scm.Core.dll` 与 `Nas.Net.dll` / `Nas.Server.dll`，否则上传端点仍被旧忽略规则跳过。
- **回查基准（改动前实现）**：
  - `Scm.Net/Scm.Core/Configure/Middleware/JwtMiddleware.cs`（HEAD `02ad2e93`）：`IsIgnoreApi` 仅 `if (url == null) return false;` 后直接遍历 `_ignoreUrl` 做 `url.Contains(item)`；`Invoke` 为非 `async` 的 `public Task Invoke(HttpContext context)`，各分支直接 `return _next(context)` / `return Handle*Token(...)`，`finally { holder?.Clear(); }` 在管线完成前执行。
  - `Nas.Net/Nas.Server/Res/File/NasResUploadConst.cs`（HEAD `16087fa`）：`GetUserId` 仅 `if (token == null || token.user_id <= 0) throw new BusinessException(NasApiState.Unauthorized);`。
  - 两个仓库的改动均尚未提交，可直接用 `git diff` 逐项比对；部署产物基准为 `Nas.Net/Libs/net11.0/Scm.Core.dll`（已由 `Scm.Net.sln -c Release` 同步）。
- **验证与回退方法**：部署并重启后重新解锁私密空间，再执行上传；`NasSecret.Token` 日志中的 `userId` 应为真实用户而非 `1000000000000000001`，`NasResUpload.SecretAuth` 不再出现拒绝。若需回退，按最小影响顺序：① 仅回退 `JwtMiddleware.Invoke` 的 `async`/`await` 为原 `return _next(context)` 写法（保留 `IsIgnoreApi` 收窄与 `GetUserId` 防护，即方案 B）；② 回退 `IsIgnoreApi` 的 `/api/` 判断则必须同时恢复 `Scm.Core.dll` 并重新编译同步；③ 回退 `GetUserId` 空上下文判定会恢复 `SYS_ID` 静默回退，需谨慎。每次回退后均需重新编译 Release、同步 `Scm.Core.dll`、重启服务端。
