# 远端空间操作扩展方案（根目录建目录 / 全空间上传 / 移动 / 移动端能力化）

> 状态：T8–T12 已落地代码（含职责分层、移动日志口径与同步根保护），待双端联调与真机实测。
> 关联：[私密文件鉴权与手动上传](../secret-file-auth/spec.md)、[P3 远端文件操作](../p3-remote-file-ops/spec.md)、[老版本兼容索引](../../compat.md)。

## 1. 已确认范围

1. **私密空间允许在根目录创建目录**；
2. **上传**：放开私密根目录上传，同时给设备 / 公共空间添加手动上传（两者都要）；
3. **移动**：先做设备 / 公共文件「移入私密」闭环，再扩展为通用目录间移动（两者都要）；
4. **移动端 `RemoteSpaceView`**：不按空间横向复制拆分，改为「通用列表壳 + 按能力纵向抽取 composable」；已达分叉阈值的 `SecretView`（锁屏壳）与 `TrashView`（恢复/清空）保持独立。

## 2. 现状核对（函数级）

| 项 | 现状 | 结论 |
|---|---|---|
| 新建目录开关 | `src/composables/useRemoteExplorer.js:128` `canCreate = stack.value.length > 1`；桌面三视图与移动 `RemoteSpaceView` 共用 | 三个空间的根目录均不能新建，需按空间放开 |
| 服务端新建目录 | `NasResFileService.AddAsync:170-177` 在 `dir_id` 非法时回退 `GetRootDirId()`（公共根 `NasEnv.PathPublic`）；`NasResPublicService` / `NasResDevicesService` / `NasResSecretService` 各自独立继承 `ApiService`，只有 `NasResSecretService.GetRootDirId():101` 取 `/Secret` 根 | 统一 `POST /Api/NasResFile/Add` 无法把 `dir_id=0` 解析为私密根，需私密专用新建入口 |
| 私密上传 | `NasResSecretFileController.ValidateSecretAuth:218-252` 已支持 `dir_id <= 0` 自动定位 `/Secret` 根；`Upload/Prepare|Check|Chunk|Merge|Commit` 均已校验 `IsTokenValid` | 服务端已支持私密根目录上传，仅前端 `canCreate` 挡住 |
| 设备 / 公共上传 | 无手动上传入口；服务端 `NasFileController.UploadSmall/Chunk/Merge` 仅同步协议临时通道、匿名且跨用户共用 | 需新增带 Terminal 鉴权、按 `{userId}/{hash}` 隔离的通用上传接口 |
| 移动 | `NasResFileService.MoveAsync:435-479` 物理移动代码全注释，直接 `return true`；`NasFileTransferRequest` 已有 `files: List<long>`、`path: long`（目标目录 id）、`overwrite`；客户端无 move 命令 | 服务端要从零做实，客户端补命令与入口 |
| 服务职责 | `NasResSecretService : ApiService` 仅注入 `IJwtTokenHolder` + `IResHolder`，管口令/令牌/私密分页与 `GetRootDirId()`；`NasResFileService : ApiService` 持有 `SugarRepository<NasResFileDao>`、`EnvConfig` 与 CRUD / `Add*Log`；`NasResSecretFileController : ApiController` 已承接私密专用端点编排 | 私密门禁归 `NasResSecretService`，物理移动归 `NasResFileService.MoveAsync`，双端不重复实现 |
| 移动日志基建 | `NasOptEnums.Move = 14` 已定义；`NasLogFileDao.src` 存来源路径（更名日志已用）；`AddFolderLog` 按 `ListParentDao(resDao)` 把同一条 `nas_log_file` 分发到多个 `nas_log_folder`；上行 `PostFileAsync` 已实现 `DoMoveFile(src → path)` | 移动统一记一条 `Move`，源/目标目录链分别分发；下行 `GetFileAsync` 目前仅处理 `Create`/`Change`，见 §9 |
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

统一约束：单文件上限 2 GB、`NasEnv.MAX_CHUNK_SIZE = 5 MB` 硬限、Prepare 校验余量 ≥ 2× 文件大小、Commit 事务入库与同名冲突按 `overwrite` 处理、失败回滚并保留已传分片供续传。私密路径的 `no-store` / `no-referrer` 响应头继续保留。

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
| 通用移动引擎 | `NasResFileService.MoveAsync(NasFileTransferRequest)` | 物理移动、目录级联重写、事务回滚、操作日志，一次实现供 T10 / T11 共用 |
| 入口 | `NasResSecretFileController.MoveIn` / `NasResFileController.Move` | Terminal 鉴权与参数解析，不含业务逻辑 |

- `NasResSecretService` 不注入 `EnvConfig` / `SugarRepository<NasResFileDao>`，避免与 `NasResFileService` 职责交叉或产生两份物理移动实现；`IsTokenValid`、`GetRootDirId`、`_tokenVersions` 等私密门禁仍集中在此服务，与 `GetPagesAsync` 口径一致。
- **引擎内硬校验**：`MoveAsync` 自身对「目标路径命中 `NasEnv.IsSecretPath` 但无有效私密令牌」直接拒绝，不依赖调用方的 `if` 分支；防止后续新增调用方把公共文件塞进私密空间（与 `vf/df` 旧路径绕过同源）。
- 若为了与现有 `Folder/Create`、`Upload/Commit` 风格一致，将 `MoveIn` 编排直接写在 `NasResSecretFileController` 亦可，但底层仍须委托 `MoveAsync`，且上述硬校验留在引擎内。

### 5.2 阶段一：移入私密（对应任务 T10）

**服务端做实 `NasResFileService.MoveAsync(NasFileTransferRequest)`**

- 入参语义维持现有定义：`files` 为源 `nas_res_file.id` 列表，`path` 为目标目录 `id`，`overwrite` 为冲突策略；
- 逐项校验：所有源与目标目录 `user_id == 当前用户`、活行；目标 `type == Dir`；禁止把目录移入自身或其子孙；禁止移动同步 folder 根及其祖先（§5.5）；同源同目录跳过；
- 物理移动：按 `src.path` / `dstPath = NasUtils.CombinePath(targetDir.path, src.name)` 取 `_EnvConfig.GetNasPath(path, user.codes)`，文件用 `System.IO.File.Move`，目录用 `Directory.Move`，目标已存在按 `overwrite` 覆盖或拒绝；跨卷回退为复制 + 校验 + 删源；
- 事务内更新 `nas_res_file`：文件改 `path` / `dir_id` / `modify_time`；目录级联重写全部子孙 `path` 与 `dir_id`（复用 `UpdateAsync` 的级联口径）；按 §5.4 写一条 `Move` 日志；任一失败整批回滚（含已完成的物理移动回退与日志）。

**`NasResSecretService.MoveInAsync`**

- 校验 `IsTokenValid(userId, secret)`，复用 `ValidateSecretAuth(secret, dir_id)` 口径（`dir_id <= 0` → `/Secret` 根）；
- 源 `ids` 必须 `user_id == 当前用户` 且 `!IsSecretPath(src.path)`，否则拒绝（防止把私密文件再移到私密或提权）；
- 逐项校验通过后委托 `NasResFileService.MoveAsync`；分享记录无需额外清理，`NasAppShareHelper.ResolveFileAsync` 已拒绝私密路径。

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
- 双端设备 / 公共 / 私密页选中项新增「移动到…」，私密目标要求先解锁。

### 5.4 移动日志规则（已确认）

**统一记一条 `NasOptEnums.Move`（=14），不按同目录 / 跨目录拆成两种语义，也不记「删除 + 创建」两条。**

| 场景 | `opt` | `src` | `path` | `nas_log_folder` 分发 |
|---|---|---|---|---|
| 同目录改名 | `Rename = 13`（或并入 `Move`） | 旧完整路径 | 新完整路径 | 按新父目录链 |
| 同目录 / 跨目录移动 | `Move = 14` | 源完整路径 | 目标完整路径 | 源链 + 目标链各一条，指向同一条 `nas_log_file` |
| 移入私密 | `Move = 14` | 源完整路径 | `/Secret/...` | 同上，私密路径 / 文件名脱敏 |

- **依据**：`NasOptEnums.Move = 14` 已定义，`AddRenameLog` 已用 `NasLogFileDao.src` 表达「从哪来」，上行 `NasFolderService.DoMoveFile`（`:1304`）的语义就是 `dto.src -> dto.path`。拆成 Delete + Create 会丢掉移动原子性与来源，审计误报为两次操作；目录移动时 Delete 将源目录及子孙软删而 Create 仅记根一条，级联容易不一致；同一同步根下客户端先删后建，大文件可能重复下载。
- **跨目录分发**：`AddFolderLog` 目前只按移动后的 `resDao.dir_id` 追溯 `ListParentDao`，源目录所在同步文件夹会漏事件。`Move` 分支需额外按 `src` 解析源父目录链，给同一条 `nas_log_file` 补写 `nas_log_folder` 分发记录（`nas_log_file` 类注释已明确「同一个操作日志可能会有多个目录侦听」）。
- **事务与脱敏**：日志写入放在移动事务内，任一步失败整批回滚且不留日志；目标为私密时日志中的路径与文件名脱敏，避免 `/Secret/...` 明文落进日志表。
- **下行现状**：`NasFolderService.GetFileAsync`（`:731-763`）目前仅处理 `Create` / `Change`，`Delete` / `Rename` / `Move` 分支注释掉；是否打开下行 `Move` 分支见 §9，不阻塞本批服务端日志口径。

### 5.5 同步 folder 根目录保护（已确认）

**任何同步 folder 的根目录及其祖先目录，一律禁止移动、改名。** 服务端为唯一可信校验点，前端同步禁用。

- **原因**：`nas_cfg_folder` 以 `res_id + remote_path + local_path` 硬绑定同步根（`SyncCfgFolderDao.cs:178,52,59`）；客户端 `src-tauri/src/sync/remote.rs:33` `resolve_root()` 在 `folder.res_id > 0` 时直接返回该编号，全量 / 增量扫描均以该 `res_id` 为根折算 `remote_path` 与本地路径。一旦同步根被移动或改名：
  - `res_id` 仍指向旧节点，但 `nas_res_file.path` 已变，两端路径折算错位；
  - 下行日志按旧 `remote_path` 前缀匹配失效，触发批量误删、整目录重下；
  - `local_path` 与 `remote_path` 失去对应关系，双向同步产生孤儿文件。
- **校验落点**：`NasResFileService.MoveAsync` 与 `UpdateAsync`（更名）共用同一个断言 `EnsureNotSyncRoot(userId, srcDao)`，避免经「移动」或「更名」两条路径绕过：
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

## 7. 任务拆解

| 任务 | 内容 | 依赖 |
|---|---|---|
| T8 | 私密根目录新建目录（服务端 `Folder/Create` + 客户端 `canCreate` 按空间放开） | 无 |
| T9 | 通用上传服务与三空间上传入口（复用分片与大文件细则） | T8 |
| T10 | `MoveAsync` 做实（含私密目标硬校验与单条 `Move` 日志）+ `NasResSecretService.MoveInAsync` + `MoveIn` 接口 + 设备/公共「移入私密」 | 无 |
| T11 | 通用目录间移动 + 目标目录选择器 | T10 |
| T12 | 移动端 `RemoteSpaceView` 能力化重构 + 双端构建与单元测试 | T8–T11 |

## 8. 验收要点

1. 私密根目录可新建目录，刷新后可见、可进入、可再建子目录；设备 / 公共根目录行为不变；
2. 私密根目录可直接上传，小文件与大文件（>40 MB 多片）内容与源文件逐字节一致，旧 `vf/df` 401、新端点 200；
3. 设备 / 公共根目录与子目录均可上传，分片断点续传、2 GB 上限、余量校验生效；
4. 设备 / 公共文件「移入私密」需先验证口令，物理文件与 `nas_res_file.path` / `dir_id` 同步更新，目录移动级联正确，旧路径 401、新端点 200；
5. 禁止把目录移入自身子孙，禁止跨用户移动，冲突按 `overwrite` 处理，任一步失败整批回滚且无孤儿记录；同步 folder 根目录及其祖先目录不可移动或改名（绕过前端直调 `MoveAsync` / `UpdateAsync` 同样拒绝），同步根内的子目录与文件移动、移入同步根不受影响；
6. 通用移动在同空间内正常，目标为私密时要求口令；直接调 `MoveAsync` 把公共文件移入私密而无令牌时被引擎硬校验拒绝；
7. 每次移动仅写一条 `NasOptEnums.Move` 日志，`src` 为源完整路径、`path` 为目标完整路径；跨目录时源链与目标链各有一条 `nas_log_folder` 分发，失败回滚不留日志，移入私密时日志不泄露 `/Secret/...` 路径与文件名；
8. 锁屏后私密令牌、票据、上传任务与预览缓存均清空；
9. 移动端设备 / 公共 / 私密页操作入口与桌面端口径一致，无重复列表代码复制。

## 9. 风险与兼容

- `MoveAsync` 做实后，服务端其它调用方（若有）会首次真正移动文件，需确认无依赖「空操作」的旧流程；
- 下行 `NasFolderService.GetFileAsync` 当前只处理 `Create` / `Change`，`Move` 分支仍注释；若期望服务端发起的移动同步到其它客户端，需另开下行 `Move` 分支并评估与 `DoMoveFile`（按 `dto.src` / `dto.path` 做物理移动）的适配，本批不改动既有下行行为；
- 跨盘移动（`File.Move` 不支持跨卷）需回退为「复制 + 校验 + 删除源」，并纳入事务回滚；
- 相册与缩略图索引依赖 `path`，目录移动级联后需按现有增量维护口径校准；
- 设备 / 公共上传与移动端能力化重构涉及两端共用组件，改动后需 `cargo test --lib`、`dotnet build`、`vite build` 全通过，并在 `npm run tauri dev` 中实测桌面与移动端。

## 10. 落地核对（实际路由与文件）

| 层 | 文件 / 端点 | 说明 |
|---|---|---|
| 服务端上传 | `Nas.Server/Res/File/NasResUploadService.cs`、`Nas.Net/Controllers/NasResUploadController.cs` | 通用上传服务 + `/Api/NasResUpload/Upload/{Prepare,Check,Chunk,Merge/{hash},Commit}`；`NasFileMergeHelper` 移入 `Nas.Server/Res/File` 并改为 public，公共与私密合并共用；旧 `/Api/NasResSecretFile/Upload/*` 保留并委派到服务 |
| 服务端建目录 / 移入私密 | `Nas.Net/Controllers/NasResSecretFileController.cs` | `POST /Api/NasResSecretFile/Folder/Create`、`POST /Api/NasResSecretFile/MoveIn` |
| 服务端移动引擎 | `Nas.Server/Res/File/NasResFileService.cs`、`Nas.Server/Res/Secret/NasResSecretService.cs` | `MoveInAsync` 做私密门禁与编排，`MoveAsync`（`POST /Api/NasResFile/Move`）做物理移动 / 级联 / 同步根保护 / 单条 `Move` 日志双链分发 / 整批回滚；`UpdateAsync` 同样执行同步根保护 |
| 客户端 API / 命令 | `src-tauri/src/api/files.rs`、`commands/remote.rs`、`api.rs`、`lib.rs` | `secret_create_folder`、`secret_move_in`、`move_items`、`remote_dir_tree`、`remote_upload_files(space, secret, dir_id, paths, ...)`；`remote_create_folder` 按空间分流 |
| 前端能力 | `src/composables/useRemoteCapabilities.js`、`useRemoteUpload.js`、`useRemoteMove.js`、`useRemoteExplorer.js` | 能力表驱动三空间按钮与左滑操作；`SecretPasscodeDialog.vue` 与 `MoveTargetDialog.vue` 双端共用，口令令牌仅存内存 |
| 验证 | `dotnet build Nas.Net`、`cargo test --lib`、`vite build` | 0 警告 0 错误、264 passed、构建通过；双端联调待执行 |
