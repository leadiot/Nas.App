# P6 GTD 待办任务迁移规格说明

## 目标

将旧版 `Nas.Net/Gtd` 的能力迁移到 `Nas.Desktop`（Tauri 2 + Rust + Vue 3）：

- 待办任务的新增、编辑、删除、状态切换。
- 按状态筛选；按优先级倒序、截止日期正序排列。
- 过期任务高亮提示。

## 范围

- 包含：`gtd_task` 表、GTD 增删改查与状态切换命令、前端 `GtdView.vue`、菜单与 API 封装。
- 不包含：任务提醒/通知、重复任务、服务端同步、P7 桌面集成。

## 存储方案

旧版使用 `gtd_task` 表（SqlSugar，`scm.db`）。新客户端字段与旧表保持一致，便于直接复用旧库；缺表时由 `setup_schema` 自动创建，不 DROP 已存在的旧表。

### 数据模型（`gtd_task`）

| 字段 | Rust 类型 | 说明 |
| --- | --- | --- |
| id | i64 | 主键，非自增（微秒时间戳） |
| title | String | 标题，必填，最长 256 |
| content | Option<String> | 备注，最长 2000 |
| status | i32 | 状态：0 待办 / 1 进行中 / 2 已完成 / 3 已取消 |
| priority | i32 | 优先级：0 低 / 1 中 / 2 高 / 3 紧急 |
| due_date | i64 | 截止日期（Unix 秒），0 表示未设置 |
| category | Option<String> | 分类，最长 64 |
| row_status | i32 | 数据状态，默认 1 |
| update_time | i64 | 更新时间（Unix 秒） |
| create_time | i64 | 创建时间（Unix 秒） |

时间戳与旧版 `TimeUtils.GetUnixTime()` 一致，使用秒。

## 后端接口

### DB 层（`src-tauri/src/db.rs`）

- `gtd_task` 实体，表名 `gtd_task`，在 `setup_schema` 中建表（已存在则忽略）。
- `list_gtd_tasks(conn, status: Option<i32>) -> Vec<gtd_task::Model>`：仅取 `row_status = 1`，可按 `status` 过滤，排序 `priority DESC, due_date ASC, id DESC`。
- `save_gtd_task(conn, input) -> gtd_task::Model`：`id` 为空时新增（默认状态待办、优先级中），否则更新并刷新 `update_time`。
- `delete_gtd_tasks(conn, ids) -> u64`：物理删除。
- `toggle_gtd_status(conn, id) -> gtd_task::Model`：待办 → 进行中 → 已完成 → 待办；已取消 → 待办。

### Tauri 命令（`src-tauri/src/commands.rs`）

- `gtd_task_list(status: Option<i32>) -> Vec<GtdTaskItem>`（camelCase）。
- `gtd_task_save(input: GtdTaskInput) -> GtdTaskItem`。
- `gtd_task_delete(ids: Vec<String>) -> u32`。
- `gtd_task_toggle(id: String) -> GtdTaskItem`。

## 前端

- 新增 `src/views/GtdView.vue`：
  - 顶部筛选：全部 / 待办 / 进行中 / 已完成 / 已取消。
  - 任务列表展示标题、优先级徽标、状态、备注、截止日期、分类；过期且未完成时高亮「已逾期」。
  - 新增/编辑对话框：标题、备注、状态、优先级、截止日期、分类。
  - 列表项支持状态切换按钮与删除。
- `src/menu.js`「工具」分组增加「待办」入口。
- `src/api/index.js` 增加对应封装。

## 验收

- `cargo build`、`cargo test --lib`、`npm run build` 通过。
- 任务可新增、编辑、删除、切换状态，重启后数据保留。
- 筛选与排序符合旧版规则，过期任务高亮。
- 未修改 `Nas.Wpf` / `Nas.Net` 原工程。
