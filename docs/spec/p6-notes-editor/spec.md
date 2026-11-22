# P6 笔记与文本编辑器迁移规格说明

## 目标

将旧版 `Nas.Net/Notes` 与 `Nas.Net/Textpad` 的能力迁移到 `Nas.Desktop`（Tauri 2 + Rust + Vue 3）：

- 笔记：本地 SQLite 持久化，列表 + 编辑器，支持搜索、新建、删除、自动保存、字数统计。
- 文本编辑器：打开本机文本文件、编辑、保存/另存为，带大小限制。

## 范围

- 包含：`nas_note` 表、笔记增删改查命令、文本读写命令、前端 `NotesView.vue`、`TextpadView.vue`、菜单与 API 封装。
- 不包含：服务端 `/ScmSysNotes` 同步（旧版 `NasNotesSync` 为空实现）、富文本/Markdown 渲染、P7 桌面集成。

## 存储方案

旧版笔记通过 `/ScmSysNotes` 读取服务端数据，且 `NasNotesSync` 未实现，无法在无服务端环境下复用。
新客户端采用本地优先：新增表 `nas_note`，不改动版本 9 已有表，旧库可平滑升级（新表由 `setup_schema` 补齐）。

### 数据模型（`nas_note`）

| 字段 | Rust 类型 | 说明 |
| --- | --- | --- |
| id | i64 | 主键，非自增（微秒时间戳） |
| types | i32 | 笔记类型，默认 1（纯文本） |
| title | String | 标题 |
| summary | String | 摘要（正文前 80 字符） |
| content | String | 正文 |
| cat_id | i64 | 分类编号，默认 0 |
| fav | i32 | 是否收藏：0 否 / 1 是 |
| ver | i32 | 版本号，保存时递增 |
| row_status | i32 | 数据状态，默认 1 |
| update_time | i64 | 更新时间（Unix 毫秒） |
| create_time | i64 | 创建时间（Unix 毫秒） |

## 后端接口

### DB 层（`src-tauri/src/db.rs`）

- `note` 实体，表名 `nas_note`，在 `setup_schema` 中建表。
- `list_notes(conn, keyword: Option<&str>) -> Vec<note::Model>`：按 `update_time DESC` 排序，关键字匹配标题/摘要。
- `get_note(conn, id) -> Option<note::Model>`。
- `save_note(conn, input) -> note::Model`：`id` 为空时新增，否则更新并 `ver + 1`；标题为空时使用「无标题笔记」；摘要取正文 trim 后前 80 字符。
- `delete_notes(conn, ids) -> u64`：物理删除。

### Tauri 命令（`src-tauri/src/commands.rs`）

- `note_list(keyword: Option<String>) -> Vec<NoteItem>`（camelCase）。
- `note_get(id: String) -> Option<NoteItem>`。
- `note_save(input: NoteInput) -> NoteItem`。
- `note_delete(ids: Vec<String>) -> u64`。
- `text_read(path: String) -> TextFile`：返回 `path`、`content`、`size`，超过 5 MiB 报错，非 UTF-8 字节按替换字符处理。
- `text_write(path: String, content: String) -> TextFile`：写入 UTF-8，自动创建父目录。

## 前端

- 新增 `src/views/NotesView.vue`：左侧笔记列表（搜索、新建、删除），右侧标题输入 + 正文文本域 + 保存状态；输入后 800ms 防抖自动保存；`Ctrl+S` 立即保存、`Ctrl+N` 新建。
- 新增 `src/views/TextpadView.vue`：路径输入 + 打开 / 保存 / 另存为；显示文件大小与保存状态；支持自动换行开关。
- `src/menu.js` 增加「工具」分组：笔记、文本编辑器。
- `src/api/index.js` 增加对应封装。

## 验收

- `cargo build`、`cargo test --lib`、`npm run build` 通过。
- 笔记可新增、编辑、自动保存、搜索、删除，重启后数据保留。
- 文本编辑器可打开并保存本机文本文件；超限文件给出可读错误。
- 未修改 `Nas.Wpf` / `Nas.Net` 原工程。
