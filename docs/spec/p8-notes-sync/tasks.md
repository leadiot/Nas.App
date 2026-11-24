# P8 便签数据模型与同步实施任务

## [x] 任务 0：规格确认

- 依据 `spec.md` 评审数据模型、迁移方案、同步流程与界面范围。

## [x] 任务 1：常量与实体

- 文件：`src-tauri/src/sync/model.rs`
  - 新增 `row_delete`（`NO=1`、`YES=2`）与 `note_handle`（`TODO=1`、`DONE=3`）。
- 文件：`src-tauri/src/db.rs`
  - `note` 实体表名改为 `nas_app_notes`，字段按 `spec.md` 重写。

## [x] 任务 2：数据库版本与迁移

- 文件：`src-tauri/src/db.rs`
  - `DB_VER = 12`，`DB_VER_DATE = "2026-11-24"`。
  - `upgrade_schema` 增加 `from < 12`：建 `nas_app_notes`、按映射复制 `nas_note`、删除旧表。
  - `ensure_schema` 的 `note_stmt` 继续建新表。

## [x] 任务 3：便签 DB 函数

- 文件：`src-tauri/src/db.rs`
  - 重写 `NoteInput`、`note_preview`、`list_notes`、`get_note`、`save_note`、`delete_notes`。
  - 新增 `list_notes_todo`、`mark_note_sync_failure`、`mark_note_sync_done`、`apply_remote_note`。
  - 删除旧的 `upsert_remote_note`、`set_note_sync_time`。

## [x] 任务 4：HTTP 协议

- 文件：`src-tauri/src/api.rs`
  - 删除旧 `/ScmSysNotes` 相关结构与函数。
  - 新增 `note_result`、`NotePushDto`、`SyncNoteDto`、`note_pull`、`note_push`。

## [x] 任务 5：Tauri 命令

- 文件：`src-tauri/src/commands.rs`
  - `NoteItem` / `NoteInput` 字段扩展与映射。
  - `note_sync` 改为 push（TODO）→ pull（分页，`notes.remote_time`），返回 `uploaded/downloaded/failed`。
  - 错误日志使用 `logger::warn("便签", ...)`。

## [x] 任务 6：前端页面

- 文件：`src/views/addons/NotesView.vue`
  - 列表改用 `preview`，增加置顶 / 归档 / 未同步标记与归档过滤。
  - 编辑器增加文件夹、优先级、置顶、归档。
  - 保存与同步逻辑适配新字段。
- 文件：`src/i18n/messages/tools/{zh-CN,zh-TW,en}.js`
  - 补齐 `spec.md` 列出的 10 个 key。

## [x] 任务 7：单元测试

- 文件：`src-tauri/src/db.rs`
  - 预览生成、增删改查与逻辑删除、`apply_remote_note` 各分支、v11→v12 迁移。

## [x] 任务 8：验证

- `cd src-tauri; cargo check`：通过。
- `cd src-tauri; cargo test --lib`：34 项全部通过（含新增便签用例）。
- `npm run build`：通过。
- `npm run tauri dev` 手工回归：需在桌面环境执行（本次未启动 GUI）。

## 完成标准

- [x] 本地旧 `nas_note` 数据自动迁移到 `nas_app_notes`，不丢标题与正文。
- [x] 新增/修改/删除会进入待同步队列，同步后 `sync_handle` 变为已完成。
- [x] 拉取按 `sync_time` 增量分页，基线时间持久化到 `notes.remote_time`。
- [x] 前端可正常显示与编辑新字段，三套文案齐全。
- [x] 构建与单元测试全部通过。
