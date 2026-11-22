# P6 GTD 待办任务实施任务

## [x] 任务 0：规格

- 明确字段对齐旧表 `gtd_task`、时间使用秒，见 `spec.md`。

## P6.4 GTD

### [x] 任务 1：`gtd_task` 实体与建表

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 新增 `gtd_task` 实体，字段见 `spec.md`；在 `setup_schema` 中建表，旧表已存在时不 DROP。

### [x] 任务 2：GTD DB 层

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 实现 `list_gtd_tasks`、`save_gtd_task`、`delete_gtd_tasks`、`toggle_gtd_status`。
- 排序 `priority DESC, due_date ASC`；筛选仅取有效记录。

### [x] 任务 3：GTD 命令与注册

- 文件：`Nas.Desktop/src-tauri/src/commands.rs`、`lib.rs`
- 新增 `gtd_task_list`、`gtd_task_save`、`gtd_task_delete`、`gtd_task_toggle` 并注册。
- 返回结构使用 camelCase，id 以字符串返回。

## P6.5 前端

### [x] 任务 4：待办页面

- 文件：`Nas.Desktop/src/views/GtdView.vue`
- 状态筛选、任务列表、新增/编辑对话框、删除、状态切换、过期高亮。

### [x] 任务 5：菜单与 API

- 文件：`Nas.Desktop/src/menu.js`、`src/api/index.js`
- 「工具」分组增加「待办」，新增接口封装。

## [x] 任务 6：构建验证

- `cargo build`、`cargo test --lib`（17 通过）、`npm run build` 通过。
- 应用启动 6 秒未崩溃，`gtd_task` 建表成功。
- 确认未修改 `Nas.Wpf` / `Nas.Net`。

## 完成标准

- [x] 任务增删改查与状态切换正常，重启后数据保留（DB 用例覆盖）。
- [x] 筛选、排序、过期高亮符合旧版规则。
- [x] 构建与单元测试通过。
