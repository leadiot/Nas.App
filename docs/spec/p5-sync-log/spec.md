# P5 同步日志迁移规格说明

## 目标

将旧版 WPF 客户端「同步日志」页面完整迁移到 `Nas.Desktop`（Tauri 2 + Rust + Vue 3）：

- 读取本地 SQLite 表 `nas_log_file`，支持分页与筛选。
- 支持将选中日志重置为待处理（重新同步的触发开关，实际同步由后续 P4 同步引擎消费）。
- 支持删除选中日志、按保留天数清理或清空全部日志。
- 表结构与旧版 `NasLogFileDao`（数据库版本 9）完全一致，不改动旧 WPF 工程，保证旧库可直接复用。

## 范围

- 包含：`nas_log_file` 实体、日志查询/删除/清理/重置的 DB 层与 Tauri 命令、前端 API 封装、`LogsView.vue` 页面。
- 不包含：P4 同步引擎（真正执行上传/下载）、P6 辅助功能、`SyncView.vue`（同步任务页）改造。

## 数据模型

新增 SeaORM 实体 `log_file`，表名 `nas_log_file`，字段与列类型严格对齐旧 DAO：

| 字段 | Rust 类型 | 说明 |
| --- | --- | --- |
| id | i64 | 主键，非自增（雪花风格） |
| folder_id | i64 | 目录映射编号 |
| dir_id | i64 | 远端目录编号 |
| res_id | i64 | 资源编号 |
| name | String | 文件名称 |
| path | String | 文件路径 |
| hash | Option<String> | 路径摘要 |
| size | i64 | 文件大小 |
| modify_time | i64 | 文件修改时间（Unix 秒） |
| type | i32 | ScmFileTypeEnum：10 目录 / 20 文件 |
| kind | i32 | ScmFileKindEnum：41/42/43/50/60 |
| opt | i32 | NasOptEnums：1 删除 / 2 恢复 / 11 创建 / 12 修改 / 13 更名 / 14 移动 / 15 复制 / 21-26 其他 |
| dir | i32 | NasDirEnums：1 上传 / 2 下载 |
| src | Option<String> | 来源文件 |
| handle | i32 | ScmHandleEnum：1 待处理 / 2 暂停 / 3 执行中 / 4 已完成 |
| result | i32 | ScmResultEnum：0 默认 / 1 失败 / 2 成功 |
| chunk_qty | i32 | 已传输分片数 |
| retry_qty | i32 | 重试次数 |
| message | Option<String> | 消息提示 |
| ver | i64 | 版本标识（NasVersionDao） |
| row_status | i32 | ScmRowStatusEnum：-1 反向 / 0 正常 / 1 启用 / 2 禁用 |
| update_time | i64 | 更新时间（Unix 秒） |
| create_time | i64 | 创建时间（Unix 秒） |

建表：在 `db.rs` 的 `setup_schema` 中通过 `Schema::create_table_from_entity(log_file::Entity)` 创建；若检测到已存在的 `nas_log_file` 缺少 `folder_id` 列则 DROP 重建（与现有目录表的处理方式一致）。

## 后端接口

### DB 层（`src-tauri/src/db.rs`）

1. `LogFilter`：`folder_id: Option<i64>`、`dir: Option<i32>`、`opt: Option<i32>`、`handle: Option<i32>`、`result: Option<i32>`、`keyword: Option<String>`。
2. `list_sync_logs(conn, filter, page, limit) -> (Vec<log_file::Model>, u64)`：
   - 关键字匹配 `name`（`contains`）。
   - 排序 `id DESC`，分页 `offset((page-1)*limit).limit(limit)`，`limit` 限制 1..=200。
   - 先 `count` 再取当前页。
3. `delete_sync_logs(conn, ids: &[i64]) -> u64`。
4. `clear_sync_logs(conn, keep_days: Option<i32>) -> u64`：`None` 清空全部；`Some(n)` 删除 `create_time < now - n*86400` 的记录，`n` 限制 1..=3650。
5. `retry_sync_logs(conn, ids: &[i64]) -> u64`：将 `handle` 置 1（待处理）、`result` 置 0、`retry_qty` 置 0、`message` 置 NULL、`update_time` 置当前秒。

### 命令层（`src-tauri/src/commands.rs`）

新增 DTO：

```rust
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLog {
    pub id: String,          // 雪花编号转字符串
    pub folder_id: String,
    pub folder_name: String, // 由 folder_map 关联，缺省为空
    pub name: String,
    pub path: String,
    pub size: i64,
    pub hash: String,
    pub r#type: i32,
    pub kind: i32,
    pub opt: i32,
    pub dir: i32,
    pub src: String,
    pub handle: i32,
    pub result: i32,
    pub retry_qty: i32,
    pub message: String,
    pub row_status: i32,
    pub update_time: i64,
    pub create_time: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLogPage {
    pub total: u64,
    pub page: u32,
    pub limit: u32,
    pub items: Vec<SyncLog>,
}
```

命令：

- `sync_log_list(state, folder_id: Option<String>, dir: Option<i32>, opt: Option<i32>, handle: Option<i32>, result: Option<i32>, keyword: Option<String>, page: u32, limit: u32) -> AppResult<SyncLogPage>`
  - `folder_id` 用 `parse_id` 解析；`0`/空视为全部。
  - `folder_name`：读取 `list_sync_folders(terminal_id)` 建立 id→name 映射后填充；未绑定终端时映射为空，不报错。
- `sync_log_delete(state, ids: Vec<String>) -> AppResult<u32>`
- `sync_log_clear(state, keep_days: Option<i32>) -> AppResult<u32>`
- `sync_log_retry(state, ids: Vec<String>) -> AppResult<u32>`

在 `lib.rs` 的 `invoke_handler` 注册上述 4 个命令。

## 前端

### `src/api/index.js`

新增：

- `syncLogList({ folderId, dir, opt, handle, result, keyword, page, limit })`
- `syncLogDelete(ids)`
- `syncLogClear(keepDays)`
- `syncLogRetry(ids)`

### `src/views/LogsView.vue`

替换占位页，包含：

- 顶部工具栏：刷新、重新同步（选中项）、删除（选中项）、清理（下拉：30 天前 / 90 天前 / 清空全部）。
- 筛选区：同步目录（来自 `syncFolderList`，含「所有」）、同步方向、同步操作、同步状态、同步结果、关键字；变更后回到第 1 页查询。
- 列表：复选框、类型图标与颜色、方向图标与颜色、操作、文件名称、同步消息、同步状态、同步结果、更新时间、创建时间；行双击展开详情（路径、来源、大小、摘要等）。
- 图标与颜色规则与旧版一致：
  - type=10 → Folder / `#ffb300`；type=20 → File / `#66bb6a`；其他 → FileHidden / `#e0e0e0`。
  - dir=1 → Upload / `#f4511e`；dir=2 → Download / `#1e88e5`；其他 → Sync / `#e0e0e0`。
- 文案映射：方向 1 上传 / 2 下载；操作 1 删除 / 2 恢复 / 11 创建 / 12 修改 / 13 更名 / 14 移动 / 15 复制 / 21 压缩 / 22 解压 / 23 分享 / 24 解除分享 / 25 隐私 / 26 解除隐私；状态 1 待处理 / 2 暂停中 / 3 执行中 / 4 已完成；结果 0 默认 / 1 失败 / 2 成功。
- 空态、加载态、错误提示；时间按本地时区格式化。
- 重新同步仅重置状态，页面提示「已加入待处理，等待同步引擎执行」，避免让用户误以为已立即传输。

## 验收与验证

1. `src-tauri` 下 `cargo build` 通过（构建前结束 `nas-desktop.exe`）。
2. `Nas.Desktop` 下 `npm run build` 通过。
3. 启动应用后：
   - `nas_log_file` 表存在且列与上文一致（可用 `PRAGMA table_info(nas_log_file)` 校验）。
   - 日志页可加载（无数据时显示空态）。
   - 各筛选条件可组合查询且分页正常。
   - 选中记录后可删除；清理「清空全部」后列表为空。
   - 重新同步后对应记录状态变为「待处理」、结果「默认」、重试次数为 0。
4. 不改动 `Nas.Wpf` / `Nas.Net` 原工程。

## 风险与约束

- 枚举以 int 存储，前端只做展示映射，禁止写入未知值。
- `id` 为雪花编号，前端接收字符串，避免 JS 精度丢失。
- 日志表可能包含旧库历史数据，清理操作必须二次确认。
- P4 同步引擎未实现，重新同步只重置状态，不产生实际传输。
