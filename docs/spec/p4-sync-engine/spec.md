# P4 同步引擎迁移规格说明

## 1. 目标

将旧版 WPF 客户端（`NasFolderSync` / `NasLocalSync` / `NasRemoteSync` / `NasWatcher` / `NasUploader` / `NasDownloader`）的目录同步能力迁移到 `Nas.App`：

- 复用旧协议、旧本地库表结构与既有 `nas_cfg_folder` 配置，不修改原 WPF 工程。
- 支持仅上传、仅下载、双向同步，全量与增量两种模式。
- 支持本地文件监听、远端增量日志轮询、分片上传/下载、断点续传、失败重试、冲突与删除策略。
- 同步任务由后台异步任务执行，前端可查看状态、手动扫描/启停。

## 2. 范围

包含：

- `nas_res_file` 实体、建表与 DB 访问层。
- 同步协议客户端（目录/文档/日志/同步操作/文件上传下载）。
- 每个目录配置一个同步任务：本地扫描、文件监听、远端扫描、增量日志、上传/下载队列。
- 调度、重试、冲突/删除策略、状态回写。
- 手动触发命令与同步状态事件；`SyncView.vue` 从占位页改为任务状态页。

不包含：

- P6 辅助功能（笔记、播放器等）。
- 服务端改动。
- 旧客户端的行为修复（除本规格「待确认」中明确修正的项）。

## 3. 协议与常量

沿用 `api.rs` 的鉴权头与响应信封（`code == 200` 成功）。

### 3.1 NasEnv 常量

| 常量 | 值 | 用途 |
| --- | --- | --- |
| `VirtualTag` | `nas:/` | 虚拟绝对路径前缀 |
| `WebSeparator` | `/` | 服务端路径分隔符 |
| `DirSeparator` | 平台分隔符 | 本地路径分隔符 |
| `DEF_CLIENT_DIR_ID` | `1` | 虚拟根目录的本地 `dir_id` |
| `TempFileExt` | `.nas` | 上传临时文件后缀 |
| `MAX_CHUNK_SIZE` | `5 * 1024 * 1024` | 分片大小 |
| `BUFFER_SIZE` | `81920` | 流缓冲 |
| `LatestLogIdUrl` | `/NasFolder/LatestLogId/` | 最新日志编号 |
| `LogUrl` | `/NasFolder/Log` | 增量日志分页 |
| `DirUrl` | `/NasFolder/Dir` | 远端目录分页 |
| `DocUrl` | `/NasFolder/Doc` | 远端文档分页 |
| `SyncByFileUrl` | `/NasFolder/File` | 文件级同步操作 |
| `SyncByHashUrl` | `/NasFolder/Hash` | 摘要级同步操作 |
| `CheckUploadUrl` | `/NasFile/Check/` | 分片检测 |
| `ChunkUploadUrl` | `/NasFile/Chunk` | 分片上传 |
| `MergeUploadUrl` | `/NasFile/Merge/` | 分片合并 |
| `FileUploadUrl` | `/NasFile/File` | 小文件上传 |
| `FileInfoUrl` | `/NasFile/Info/` | 远端文件信息 |
| `DfUrl` | `/NasFile/Df/` | 文件下载 |

哈希算法为 **SHA-256 小写十六进制**（旧版 `FileUtils.GetDocHash`）。

### 3.2 同步接口

| 用途 | 方法 | 路径 | 参数 |
| --- | --- | --- | --- |
| 最新日志号 | GET | `/NasFolder/LatestLogId/{folderId}` | 路径参数 |
| 增量日志 | POST | `/NasFolder/Log` | `folder_id`、`id`（游标），返回分页 `NasLogFileDto` |
| 远端目录 | POST | `/NasFolder/Dir` | `dir_id`（远端目录 id）、`page`、`limit=1000` |
| 远端文档 | POST | `/NasFolder/Doc` | `dir_id`、`page`、`limit=1000` |
| 文件级同步 | POST | `/NasFolder/File` | 同步 DTO（见 3.3），返回 `{ id }` |
| 摘要级同步 | POST | `/NasFolder/Hash` | 同步 DTO，返回 `{ id }` |
| 分片检测 | GET | `/NasFile/Check/{hash}` | 返回已上传分片 `results[].name` |
| 分片上传 | POST | `/NasFile/Chunk` | multipart：`type=ByPart`、`hash`、`file=i.chunk` |
| 合并分片 | POST | `/NasFile/Merge/{hash}` | 无 body |
| 小文件上传 | POST | `/NasFile/File` | multipart：`type=ByFile`、`file_name`、`file_size`、`file` |
| 文件信息 | GET | `/NasFile/Info/{resId}` | 返回 `size` 等 |
| 文件下载 | GET | `/NasFile/Df/{resId}` | 分片时携带 `Range: bytes=start-end` |

> 分页响应沿用 `ScmPageResultDto`：`items`、`total_items`、`total_pages`；字段名在实现时按服务端实际返回适配（兼容 `Items/TotalItems/TotalPages`）。

### 3.3 同步 DTO

`NasSyncDto`（`/NasFolder/File`、`/NasFolder/Hash`）：

- `id`：文件/目录记录编号（远端或本地 `res_id`，按 `opt` 解释）
- `folder_id`、`dir_id`、`nas_id`
- `name`、`path`、`hash`、`size`、`modify_time`
- `type`（10 目录 / 20 文件）、`kind`
- `opt`（见 4.3）、`src`、`ver`

## 4. 数据模型

### 4.1 `nas_res_file`

与旧版 `Nas.Wpf/Nas.Net/Dao/Res/NasResFileDao.cs` 完全一致：

| 字段 | Rust 类型 | 说明 |
| --- | --- | --- |
| id | i64 | 主键，非自增 |
| folder_id | i64 | 目录配置编号 |
| dir_id | i64 | 本地父目录编号（根为 1） |
| type | i32 | 10 目录 / 20 文件 |
| kind | i32 | 文档分类 |
| name | String | 名称 |
| label | String | 展示名称 |
| path | String | 虚拟绝对路径（`nas:/...`） |
| hash | Option<String> | SHA-256 |
| size | i64 | 字节 |
| modify_time | i64 | Unix 秒 |
| scan | i32 | 扫描状态 |
| handle | i32 | 处理状态 |
| p_delete | i32 | 父级删除 |
| s_delete | i32 | 自身删除 |
| is_delete | i32 | 是否删除 |
| is_conflict | i32 | 是否冲突 |
| nas_id | i64 | 远端编号 |
| ver | i64 | 版本，更新时 +1 |
| row_status | i32 | 1 启用 |
| create_time / create_user / update_time / update_user | i64 | 审计字段 |

建表：`setup_schema` 中按 `create_table_from_entity(res_file::Entity)` 创建；若已存在且缺少 `folder_id` 列则 DROP 重建。

### 4.2 `nas_cfg_folder` 运行时字段

复用现有实体，新增运行时读写：`res_id`（远端根目录编号）、`log_id`（增量游标）、`watch`、`last_time`、`next_time`、`error_code`、`error_message`。

### 4.3 枚举取值

| 枚举 | 取值 |
| --- | --- |
| NasSyncEnums | 0 无 / 1 仅上传 / 2 仅下载 / 3 双向 |
| NasScanEnum | 0 None / 1 Todo / 2 Normal / 3 Delete / 4 Create / 5 Change / 6 Upload / 7 Download |
| NasOptEnums | 0 None / 1 Delete / 2 Restore / 11 Create / 12 Change / 13 Rename / 14 Move / 15 Copy |
| NasDirEnums | 0 None / 1 上传 / 2 下载 |
| NasCssEnum | 0 None / 1 时间优先 / 2 保留本地 / 3 保留远端 / 4 保留双方 |
| NasDssEnum | 0 None / 1 跳过 / 2 逻辑删除 / 3 物理删除 |
| NasWatchEnums | 0 None / 1 进行中 / 2 暂停 / 3 已中止 |
| ScmHandleEnum | 0 None / 10 Todo / 20 Doing / 30 Done |
| ScmResultEnum | 0 None / 1 Failure / 2 Success |
| ScmBoolEnum | 0 None / 1 False / 2 True |
| ScmFileTypeEnum | 0 None / 10 Dir / 20 Doc |
| ScmFileKindEnum | 41 图像 / 42 音频 / 43 视频 / 50 办公 / 60 归档 |
| ScmFeqTypeEnum | 0 None / 1 实时 / 2 每隔 / 3 每到 / 4 满足 / 5 人工 |
| ScmFeqUnitEnum | 1 秒 / 2 分 / 3 时 / 4 天 / 5 周 / 6 月 / 7 季 / 8 年 |

### 4.4 `nas_log_file` 队列语义

- `dir = 1` 上传队列，`dir = 2` 下载队列。
- 引擎消费条件：`folder_id = ? AND dir = ? AND handle != 30`，按 `id` 升序，单批 `batch_size`（默认 20）。
- 失败：`retry_qty += 1`；小于 3 次时 `handle = 10`、`result = 0`、`message = 【tag】...（第N次重试）`；达到 3 次时 `handle = 30`、`result = 1`、`message = ...（重试N次后失败）`。
- **修正**：P5 的 `retry_sync_logs` 当前写 `handle = 1`，改为 `handle = 10`（与旧队列一致）。

## 5. 引擎架构

新增 `src-tauri/src/sync/`：

| 模块 | 职责 |
| --- | --- |
| `model.rs` | 枚举常量、DTO、运行时状态结构 |
| `paths.rs` | 虚拟/本地/远端路径互转、`.nas` 目录初始化 |
| `filter.rs` | 包含/排除规则、文件分类、系统文件与忽略判定 |
| `local.rs` | 本地全量扫描与文件监听 |
| `remote.rs` | 远端全量扫描、增量日志、远端变更落地 |
| `transfer.rs` | 上传/下载（小文件、分片、合并、断点续传） |
| `scheduler.rs` | 全局 1 秒调度循环、每目录状态机、启停与取消 |
| `mod.rs` | 对外导出与共享类型 |

`AppState` 增加 `sync: Arc<SyncEngine>`，内部维护：

- `tasks: HashMap<folder_id, FolderRuntime>`：目录配置、取消令牌、忽略表、事件队列。
- 全局 `tokio::sync::Semaphore` 控制并发（默认 4）。
- 事件通过 Tauri `emit("sync://status", ...)` 推送给前端。

单个目录的任务状态：`watch`（1 进行中 / 2 暂停 / 3 中止）、`error_code`、`error_message`。

## 6. 功能需求

### 6.1 初始化

- 读取 `nas_cfg_folder`（`row_status != -1`），对每个启用目录：
  - 初始化 `.nas/tmp`、`.nas/backup`、`.nas/trash`，并标记 `.nas` 为隐藏只读。
  - 查找 `folder_id + path = "nas:/"` 的根目录记录；不存在则创建（`dir_id=1`、`type=10`、`nas_id=folder.res_id`、`ver=1`）。
  - 下载端启动时读取 `/NasFolder/LatestLogId/{folder_id}` 写入 `log_id`。

### 6.2 本地全量扫描

- 遍历本地根目录，跳过 `.nas` 临时目录、隐藏系统文件、不满足包含/排除规则的文件。
- 以 `nas_res_file` 为基线，按 `name` 在父目录下匹配：
  - 不存在 → 新建记录，`scan = Create`。
  - 大小与修改时间都相同 → `scan = Normal`。
  - 修改时间更新 → 更新大小/时间，`scan = Change`。
  - 本地更旧 → `scan = Download`。
- 扫描前把该目录全部记录置 `Todo`；扫描后仍为 `Todo` 的记录置 `Delete`（根目录除外）。
- 汇总 `Create/Change/Delete` 生成上传日志；全量模式下可对全部记录生成任务。
- `inc = 2`（增量）时不提交删除任务。

### 6.3 本地监听

- 实现说明：离线环境无法获取 `notify` crate，改为「内存快照 + 每秒轮询比对」，语义等价于文件监听。
- 按路径比对创建、修改、删除、重命名；重命名/移动通过「同大小同修改时间的删除+新增」配对识别。
- 忽略：`.nas` 目录、系统文件（`logo.ico` 等）、不满足包含/排除规则的文件。

### 6.4 远端全量扫描

- 从根目录 `nas_id` 开始，分页拉取 `/NasFolder/Dir`、`/NasFolder/Doc`（`limit=1000`，直到 `total_pages`）。
- 按 `dir_id + name` 合并到本地记录：
  - 远端新增 → 建记录并生成下载任务（`Create`）。
  - 远端更新（`modify_time` 更大）→ 生成下载任务（`Change`）。
  - 远端更旧 → 生成本地上传任务。
  - 时间相同 → 校准大小/路径/`nas_id`。
- 远端路径通过 `GetClientPath` 转为 `nas:/...`。

### 6.5 远端增量日志

- 轮询 `/NasFolder/Log`（`folder_id`、`id = log_id`），直到没有新记录。
- 跳过 `folder_id` 等于自身的日志，避免回环。
- 拉到的新日志转为本地下载队列记录，并更新 `log_id` 与 `nas_cfg_folder.log_id`。
- 服务端保证日志条目的 `res_id` 恒为资源 id（与 `nas_res_file.nas_id` 同源），客户端直接取用、不回退到日志 `id`；`res_id <= 0` 的异常条目跳过并推进游标。

### 6.6 上传

- 目录：`POST /NasFolder/File`（`opt=Create/Move/Rename`），成功后写回 `nas_id`。
- 文件：
  1. 计算 SHA-256，写回 `nas_res_file.hash`。
  2. `POST /NasFolder/File` 提交换取远端 `id`。
  3. 大于 5 MiB：`GET /NasFile/Check/{hash}` → 跳过已存在分片 → 并发 `POST /NasFile/Chunk`（`i.chunk`）→ `POST /NasFile/Merge/{hash}`。
  4. 小于等于 5 MiB：`POST /NasFile/File`。
  5. 成功：`chunk_qty += 1`、`handle = Done`、`result = Success`、回写 `res_id/nas_id/size/modify_time`。
- 文件被占用或网络异常：记录失败并按 4.4 重试。

### 6.7 下载

- 先查 `/NasFile/Info/{res_id}` 获取大小。
- 本地已存在同 `hash` 的记录 → 直接复制并设置修改时间，不重复下载。
- 大于 5 MiB：按 5 MiB 分片，`GET /NasFile/Df/{res_id}` 带 `Range` 并发下载到 `.nas/tmp/{hash}/i.chunk`，按序合并。
- 小于等于 5 MiB：直接下载到临时文件 `.nas/tmp/{hash}.nas`。
- 完成后移动到目标路径，设置 `modify_time`，写忽略表，更新日志与 `nas_res_file`。

### 6.8 差异、冲突与删除

- 冲突策略（双向同步）：
  - `1 时间优先`：比较本地/远端 `modify_time`，新者胜。
  - `2 保留本地`：跳过远端覆盖，生成本地上传。
  - `3 保留远端`：删除本地后下载。
  - `4 保留双方`：本地重命名为 `name (yyyyMMdd-HHmmss-N).ext` 后下载。
- 删除策略（下载端收到删除日志）：
  - `1 跳过`：不处理。
  - `2 逻辑删除`：移动到 `.nas/trash/{nas_id}{ext}`（目录为 `.nas/trash/{nas_id}/`），`rename` 天然保留文件修改时间；记录 `s_delete=1` / `is_delete=1`（目录级联子记录 `p_delete=1`），`row_status` 保持 `ENABLED`。副本键取 `nas_log_file.res_id`（即 `nas_res_file.nas_id`）。清理以 `nas_res_file.update_time`（删除发生时刻，毫秒）为依据，查不到台账的副本直接删除。
  - `3 物理删除`：直接删除本地文件/目录并清理记录。
- 增量同步（`inc = 2`）：不处理删除日志，也不上传本地删除。
- `Rename/Move/Copy` 按旧实现更新记录与本地文件，不拆成删除+新增。

### 6.9 调度

- 全局 1 秒 tick，对每个启用目录判断是否执行：
  - `feq = 1 实时`：每次 tick 执行增量与监听队列。
  - `feq = 2 每隔`：按 `feq_qty + feq_uom` 计算 `next_time`，到点执行。
  - `feq = 3 每到`：按固定时刻执行。
  - `feq = 5 人工`：仅手动扫描。
  - 跨天首个 tick 执行一次全量扫描。
- 执行顺序：远端 `Watch` → 本地 `Watch` → 队列消费。
- 同一目录同一时刻只允许一个任务，重复触发直接跳过。

### 6.10 失败与重试

- 单条日志失败不阻塞整批；达到 3 次置为最终失败。
- 目录级异常写入 `error_code` / `error_message`，下个 tick 可恢复。
- 断网时跳过本轮并保留队列，恢复后继续。

### 6.11 命令与前端

新增 Tauri 命令：

- `sync_status`：返回各目录运行状态、待处理数量、最近错误。
- `sync_start(folder_id)` / `sync_stop(folder_id)`：启停单目录。
- `sync_scan(folder_id)`：立即全量扫描并入队。

前端：

- `SyncView.vue`：目录列表、状态、待处理数、错误、启动/停止/立即扫描。
- `FoldersView.vue` 启用目录后自动进入调度（`row_status = 1`）。
- `api/index.js` 增加对应封装。

## 7. 非功能要求

- 并发：上传/下载默认 4，可在系统设置读取 `sync.concurrency`。
- 分片：5 MiB；临时目录 `.nas/tmp`；覆盖前备份 `.nas/backup/{nas_id}/{log_id}`（按版本独立过期、不查 DB）；逻辑删除副本 `.nas/trash/{nas_id}{ext}`（查台账 `update_time` 判过期、查不到即删）。移入副本不改 mtime，不写 `.stashed`。
- 大文件读写使用流式处理，禁止一次性读入内存。
- 所有网络请求沿用 300 秒超时与鉴权头；401 时触发令牌刷新。
- 引擎后台运行不阻塞 UI；停止目录时取消未完成任务。
- 数据库写入需事务化（目录树变更、批量日志）。

## 8. 验收

- `cargo test`：路径转换、包含/排除、枚举、冲突策略、日志重试的单元测试通过。
- `cargo build`、`npm run build` 通过。
- 双端一致性手工用例：
  1. 本地新增文件 → 远端出现。
  2. 远端新增文件 → 本地出现。
  3. 两端修改同一文件 → 按冲突策略处理。
  4. 本地删除 → 远端按删除策略处理。
  5. 远端删除 → 本地按删除策略处理。
  6. 断网后恢复 → 队列继续且不重复。
  7. 大文件（> 5 MiB）中断后恢复 → 断点续传成功。
  8. 仅上传 / 仅下载模式不产生反向操作。

## 9. 阶段拆分

| 阶段 | 内容 | 验收 |
| --- | --- | --- |
| P4.1 | `nas_res_file` 实体 + DB 层 + 同步协议 API + 引擎骨架/命令注册 | `cargo build`、命令可返回状态 |
| P4.2 | 路径/过滤 + 本地全量扫描 + 本地监听 + 日志入队 | 扫描后 `nas_res_file`/`nas_log_file` 正确 |
| P4.3 | 上传/下载传输（小文件、分片、续传、重试） | 单文件双向上传下载成功 |
| P4.4 | 远端全量扫描 + 增量日志 + 冲突/删除/移动/复制 | 双端一致性用例 1-5 通过 |
| P4.5 | 调度 + 前端同步页 + 冒烟 | 用例 6-8 通过，页面可启停/扫描 |

## 10. 待确认与已知差异

1. 旧版 `IsExcludeFile` 中 `min_size` / `max_size` 命中后返回 `false`（表示“不排除”），实际未生效。建议按设计意图改为排除，并在规格中标注为行为修正。
2. 旧版 `exclude_cats` 未参与判定。建议保持一致（暂不生效），避免引入未验证行为。
3. `SyncByFile` / `Log` / `Dir` / `Doc` 的 HTTP 方法与参数位置需按 `ScmClient.GetObject` 实现核对后再定稿。
4. 上传分片命名为 `0.chunk`、`1.chunk`…；合并接口按 `hash` 识别，需服务端一致。
5. 旧版对符号链接与隐藏文件无专门处理；新实现默认不跟随符号链接。
6. P5 的 `retry_sync_logs` 将 `handle` 置 1，本阶段统一改为 10。
