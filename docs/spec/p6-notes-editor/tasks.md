# P6 笔记与文本编辑器实施任务

## [x] 任务 0：规格

- 明确本地优先存储方案，见 `spec.md`。

## P6.1 笔记

### [x] 任务 1：`nas_note` 实体与建表

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 新增 `note` 实体，字段见 `spec.md`；在 `setup_schema` 中建表，不改动版本 9 已有表。

### [x] 任务 2：笔记 DB 层

- 文件：`Nas.Desktop/src-tauri/src/db.rs`
- 实现 `list_notes`、`get_note`、`save_note`、`delete_notes`。
- 保存时生成摘要、更新时间、版本递增。

### [x] 任务 3：笔记命令与注册

- 文件：`Nas.Desktop/src-tauri/src/commands.rs`、`lib.rs`
- 新增 `note_list`、`note_get`、`note_save`、`note_delete` 并注册。
- 返回结构使用 camelCase，id 以字符串返回。

## P6.2 文本编辑器

### [x] 任务 4：文本读写

- 文件：`Nas.Desktop/src-tauri/src/local_fs.rs` 或新增模块
- 实现 `read_text`、`write_text`，限制 5 MiB，UTF-8 容错读取。
- 命令 `text_read`、`text_write` 注册。

## P6.3 前端

### [x] 任务 5：笔记页面

- 文件：`Nas.Desktop/src/views/NotesView.vue`
- 列表 + 编辑器 + 搜索 + 新建/删除 + 防抖自动保存 + 快捷键。

### [x] 任务 6：文本编辑器页面

- 文件：`Nas.Desktop/src/views/TextpadView.vue`
- 路径输入、打开、保存、另存为、自动换行。

### [x] 任务 7：菜单与 API

- 文件：`Nas.Desktop/src/menu.js`、`src/api/index.js`
- 新增「工具」分组与接口封装。

## [x] 任务 8：构建验证

- `cargo build`、`cargo test --lib`（16 通过）、`npm run build` 通过。
- 应用启动 5 秒未崩溃，`nas_note` 建表成功。
- 确认未修改 `Nas.Wpf` / `Nas.Net`。

## 完成标准

- [x] 笔记数据重启后保留，增删改查正常。
- [x] 文本文件可打开、编辑、保存。
- [x] 构建与单元测试通过。
