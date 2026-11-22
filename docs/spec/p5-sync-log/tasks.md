# P5 同步日志实施任务

## [x] 任务 1：新增日志实体与建表

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 新增 `pub mod log_file`，`#[sea_orm(table_name = "nas_log_file")]`，字段见 `spec.md` 数据模型。
- `setup_schema` 中：
  - 检测 `nas_log_file` 是否缺少 `folder_id` 列，缺失则 DROP。
  - 执行 `schema.create_table_from_entity(log_file::Entity)`。

## [x] 任务 2：DB 层查询与写入

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 新增 `LogFilter`、`list_sync_logs`、`delete_sync_logs`、`clear_sync_logs`、`retry_sync_logs`。
- 命名沿用现有 snake_case，内部使用 SeaORM `QueryFilter` / `QueryOrder` / `Paginator` 或 offset+limit。

## [x] 任务 3：命令层与注册

- 文件：`Nas.Desktop/src-tauri/src/commands.rs`
- 新增 `SyncLog`、`SyncLogPage` DTO（`rename_all = "camelCase"`，id 类字段为 String）。
- 新增命令：`sync_log_list`、`sync_log_delete`、`sync_log_clear`、`sync_log_retry`。
- 文件：`Nas.Desktop/src-tauri/src/lib.rs`
- 在 `invoke_handler` 注册 4 个命令。

## [x] 任务 4：前端 API

- 文件：`Nas.Desktop/src/api/index.js`
- 新增 `syncLogList`、`syncLogDelete`、`syncLogClear`、`syncLogRetry`。

## [x] 任务 5：日志页面

- 文件：`Nas.Desktop/src/views/LogsView.vue`
- 替换占位内容，实现工具栏、筛选、分页、列表、详情展开、删除/清理/重新同步确认。
- 复用现有页面布局与样式约定（参考 `FoldersView.vue` / `RemoteView.vue`），不引入新依赖。

## [x] 任务 6：构建与冒烟

1. 结束 `nas-desktop.exe`，在 `Nas.Desktop/src-tauri` 执行 `cargo build`。
2. 在 `Nas.Desktop` 执行 `npm run build`。
3. 启动应用，验证：
   - `nas_log_file` 表结构正确。
   - 日志页加载、筛选、分页、删除、清理、重新同步。
4. 记录结果；如失败，修复后重复上述步骤。

## 完成标准

- [x] 4 个命令注册成功且返回 camelCase 结构。
- [x] `nas_log_file` 字段与旧版版本 9 一致。
- [x] 日志页具备筛选、分页、删除、清理、重新同步能力。
- [x] `cargo build` 与 `npm run build` 均通过。
- [x] 未修改 `Nas.Wpf` / `Nas.Net` 原工程。
