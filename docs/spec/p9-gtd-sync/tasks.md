# P9 待办（GTD）数据模型与同步实施任务

## [x] 任务 0：规格确认

- 依据 `spec.md` 确认表结构、迁移映射、同步流程、子任务界面与分类移除。

## [x] 任务 1：常量与实体

- 文件：`src-tauri/src/sync/model.rs`
  - 删除 `gtd_status`；`gtd_priority` 改为 `LEVEL_1..LEVEL_4 = 1..4`。
  - 新增 `gtd_handle`（TODO=1/DOING=2/DONE=3）、`gtd_remind`（CLOSE=1/OPEN=2）、`gtd_notice`（NONE=0/SMS=1/EMAIL=2/ALERT=3）、`gtd_sync`（TODO=1/DONE=3）。
- 文件：`src-tauri/src/db.rs`
  - 删除 `gtd_task` 实体，新增 `gtd_header`（`nas_gtd_header`）与 `gtd_detail`（`nas_gtd_detail`）实体。

## [x] 任务 2：数据库版本与迁移

- 文件：`src-tauri/src/db.rs`
  - `DB_VER = 13`，`DB_VER_DATE = "2026-11-24"`。
  - `upgrade_schema` 增加 `from < 13`：建新表、按 `spec.md` 映射复制 `gtd_task`、删除旧表。
  - `ensure_schema` 改为创建 `nas_gtd_header` 与 `nas_gtd_detail`。

## [x] 任务 3：待办 DB 函数

- 文件：`src-tauri/src/db.rs`
  - 头档：`GtdHeaderInput`、`list_gtd_headers`、`get_gtd_header`、`save_gtd_header`、`delete_gtd_headers`、`toggle_gtd_handle`。
  - 同步：`RemoteGtd`、`list_gtd_todo`、`mark_gtd_sync_failure`、`mark_gtd_sync_done`、`apply_remote_gtd`。
  - 明细：`GtdDetailInput`、`list_gtd_details`、`get_gtd_detail`、`save_gtd_detail`、`delete_gtd_details`。
  - 删除旧 `GtdTaskInput`、`list_gtd_tasks`、`get_gtd_task`、`save_gtd_task`、`delete_gtd_tasks`、`toggle_gtd_status`。

## [x] 任务 4：HTTP 协议

- 文件：`src-tauri/src/api.rs`
  - 新增 `gtd_result`、`GtdPushDto`、`SyncGtdDto`、`gtd_pull`、`gtd_push`。
  - `GtdPushDto.id` 填本地 `nas_id`。

## [x] 任务 5：Tauri 命令

- 文件：`src-tauri/src/commands.rs`
  - `GtdTaskItem` / `GtdTaskInput` 按新字段重写，`gtd_task_*` 适配。
  - 新增 `GtdTaskSyncResult`、`gtd_task_sync`（push → pull，`gtd.remote_time`，页大小 50）。
  - 新增 `GtdDetailItem`、`gtd_detail_list`、`gtd_detail_save`、`gtd_detail_delete`。
- 文件：`src-tauri/src/lib.rs`
  - 注册上述命令。
- 文件：`src/api/index.js`
  - 适配 `gtdTaskList(handle)`，新增 `gtdTaskSync`、`gtdDetailList`、`gtdDetailSave`、`gtdDetailDelete`。

## [x] 任务 6：前端页面

- 文件：`src/enums.js`
  - 删除 `GTD_STATUS`，新增 `GTD_HANDLE`、`GTD_REMIND`、`GTD_NOTICE`，改写 `GTD_PRIORITY`。
- 文件：`src/views/addons/GtdView.vue`
  - 适配 handle / priority / 毫秒时间 / 提醒 / 通知 / 周期；移除分类；增加未同步标记。
  - 编辑弹窗增加子任务列表（增删、勾选）。
  - 工具栏增加同步按钮与结果提示。
- 文件：`src/i18n/messages/tools/{zh-CN,zh-TW,en}.js`
  - 按 `spec.md` 增删 GTD 文案 key。

## [x] 任务 7：单元测试

- 文件：`src-tauri/src/db.rs`
  - 重写 `gtd_task_tests`：排序/过滤/切换/更新/物理与逻辑删除/远端落库分支/明细 CRUD。
  - 新增 v12→v13 迁移测试。

## [x] 任务 8：验证

- `cd src-tauri; cargo check`（13 条既有告警，无新增）
- `cd src-tauri; cargo test --lib`（38 passed）
- `npm run build`（通过）
- `npm run tauri dev` 手工回归：需桌面环境，交由用户执行。
