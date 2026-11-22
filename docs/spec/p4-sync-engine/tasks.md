# P4 同步引擎实施任务

## [x] 任务 0：规格与旧引擎分析

- 阅读旧版 `NasFolderSync`、`NasLocalSync`、`NasRemoteSync`、`NasWatcher`、`NasUploader`、`NasDownloader`。
- 固化协议常量、枚举取值、`nas_res_file` 字段与队列语义，见 `spec.md`。

## P4.1 基础设施与协议层

### [x] 任务 1：`nas_res_file` 实体与建表

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 新增 `pub mod res_file`，字段与旧版 `NasResFileDao` 完全一致（含 `folder_id`、`nas_id`、`scan`、`handle`、`is_conflict`）。
- `setup_schema` 创建表；已存在但缺少 `folder_id` 时 DROP 重建。

### [x] 任务 2：资源与队列的 DB 访问层

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 根目录：按 `folder_id + path = "nas:/"` 查询/创建。
- 目录/文档：按父目录列表、按名称查询、按 hash 查询。
- 记录更新：`update_res_file`（ver+1）、`set_scan`、`set_handle`、`set_hash`、`set_nas_id`、`success_res_file`、`set_deleted`、批量更新。
- 日志：`pending_logs(folder_id, dir, limit)`、`mark_log_doing`、`success_log`、`failure_log`（重试 3 次）。
- 目录运行时：`set_folder_watch`、`set_folder_log_id`、`set_folder_times`、`set_folder_error`。
- 修正 `retry_sync_logs`：`handle = 10`。

### [x] 任务 3：同步协议 API

- 文件：`Nas.Desktop/src-tauri/src/api.rs`
- 新增：`sync_latest_log_id`、`sync_logs`、`sync_remote_dirs`、`sync_remote_docs`、`sync_by_file`、`sync_by_hash`。
- 文件：新增 `src-tauri/src/sync/model.rs`（或 `api.rs` 内）定义 DTO：`SyncResDto`、`SyncLogDto`、`SyncResult`。
- 分页解析兼容 `items/total_items/total_pages` 与 `Items/TotalItems/TotalPages`。

### [x] 任务 4：文件传输 API

- 文件：`Nas.Desktop/src-tauri/src/api.rs`
- 新增：`file_info`、`download_range`、`upload_small_file`、`check_chunks`、`upload_chunk`、`merge_chunks`。
- 沿用 `build_authorization`、`TOKEN_NAME`；Range 请求使用 `reqwest` 流式读取。

### [x] 任务 5：引擎骨架与命令

- 文件：新增 `src-tauri/src/sync/mod.rs`、`scheduler.rs`。
- `AppState` 增加 `sync: Arc<SyncEngine>`；`lib.rs` 初始化。
- 命令：`sync_status`、`sync_start`、`sync_stop`、`sync_scan`，并在 `invoke_handler` 注册。
- 命令返回 camelCase，id 以字符串返回。

### [x] 任务 6：P4.1 构建验证

- 结束 `nas-desktop.exe`，在 `Nas.Desktop/src-tauri` 执行 `cargo build`。
- 在 `Nas.Desktop` 执行 `npm run build`。
- 启动应用确认 `nas_res_file` 建表成功、`sync_status` 可调用。

## P4.2 本地扫描与监听

### [x] 任务 7：路径与过滤

- 文件：新增 `src-tauri/src/sync/paths.rs`、`filter.rs`。
- 实现虚拟/本地/远端路径互转、`.nas` 目录初始化。
- 实现 `include_all`、分类、后缀、文档名、目录名、排除规则、`min_size/max_size`、系统文件判定（按 `spec.md` 第 10 节确认结果）。

### [x] 任务 8：本地全量扫描

- 文件：新增 `src-tauri/src/sync/local.rs`。
- 实现基线比对（`size` + `modify_time`）与 `Create/Change/Normal/Download/Delete` 状态。
- 汇总生成上传日志；增量模式不提交删除。

### [x] 任务 9：本地文件监听

- 实现说明：离线环境无法获取 `notify` crate，改为「内存快照 + 每秒轮询比对」，覆盖防抖、重命名/移动识别、忽略 `.nas` 与系统文件。
- 事件写入内存快照，由调度器在每次 tick 中消费。

## P4.3 上传与下载

### [x] 任务 10：上传

- 文件：新增 `src-tauri/src/sync/transfer.rs`。
- 小文件、大文件分片、检测断点、并发 4、合并、SHA-256、写回 `nas_res_file`/`nas_log_file`。
- 失败按 3 次重试规则回写。

### [x] 任务 11：下载

- 文件：`src-tauri/src/sync/transfer.rs`。
- 文件信息校验、同 hash 本地复制、`Range` 分片、断点续传、合并、修改时间恢复。
- 临时文件与回收站路径遵循 `spec.md`。

## P4.4 远端同步与冲突

### [x] 任务 12：远端全量扫描

- 文件：新增 `src-tauri/src/sync/remote.rs`。
- 分页拉取目录/文档，合并本地记录，生成下载/上传日志。

### [x] 任务 13：远端增量日志

- 读取 `/NasFolder/LatestLogId`、`/NasFolder/Log`，跳过自身日志，维护 `log_id` 游标。

### [x] 任务 14：远端变更落地

- `Create/Change/Rename/Move/Copy/Delete` 的本地执行。
- 冲突策略（1-4）与删除策略（1-3）。
- 目录递归移动/复制/删除、保留双方重命名。

### [x] 任务 15：P4.4 单元测试

- `cargo test --lib` 已覆盖路径转换、过滤、冲突策略（14 个用例全部通过）。
- 双端一致性用例 1-5 需在联调环境执行，见任务 19。

## P4.5 调度与前端

### [x] 任务 16：调度器

- 1 秒 tick；实时/每隔/每到/人工；跨天全量扫描；同目录互斥；停止与取消。
- 目录异常写入 `error_code`/`error_message`。

### [x] 任务 17：前端同步页

- 文件：`Nas.Desktop/src/views/SyncView.vue`。
- 展示目录状态、待处理数、错误；支持启动/停止/立即扫描。
- 文件：`Nas.Desktop/src/api/index.js` 增加 `syncStatus`、`syncStart`、`syncStop`、`syncScan`。

### [x] 任务 18：构建与静态冒烟

- `cargo build`、`cargo test --lib`（14 通过）、`npm run build` 全部通过。
- 应用可启动，`nas_res_file` 表已创建。
- 未修改 `Nas.Wpf` / `Nas.Net` 原工程。

### [ ] 任务 19：双端联调验证

- 依赖可达的 NAS 服务与已绑定终端。
- 执行 `spec.md` 第 8 节用例 1-8（新增/修改/删除/冲突/断网恢复/大文件续传/单向模式）。
- 核对 `/NasFolder/File`、`/NasFolder/Log`、`/NasFolder/Dir`、`/NasFolder/Doc` 的实际 HTTP 方法与参数位置。

## 完成标准

- [x] `nas_res_file` 字段与旧版版本 9 一致。
- [x] 上传/下载/监听/增量/冲突/删除/调度代码实现完成。
- [x] 日志重试与 P5 页面联动正确（`handle = 10`）。
- [x] 构建与单元测试通过。
- [ ] 双端一致性用例通过（任务 19，需联调环境）。
