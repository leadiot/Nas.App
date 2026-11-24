# P8 便签数据模型与同步规格说明

## 背景

现有 `nas_note`（`types/title/summary/content/cat_id/fav/ver`）是本地自建结构，与 Android 客户端及 `Nas.Net` 服务端的 `nas_app_notes` 不一致；同步仍走旧的 `/ScmSysNotes/List|View|Save`。
本阶段按 Android `NasAppNotesDao` 重建本地表，并按 `NasNotesSync` 的「先 push 待同步记录、再 pull 增量」流程接入 `/NasSyncNotes/Push|Pull`。

参考文件：

- `D:\workspace\Git\Nas.Android\app\src\main\java\com\scm\nas\dao\app\NasAppNotesDao.java`
- `D:\workspace\Git\Nas.Android\app\src\main\java\com\scm\nas\sync\notes\NasNotesSync.java`
- `D:\workspace\Git\Nas.Net\Nas.Server\Sync\Notes\NasSyncNotesService.cs`
- `D:\workspace\Git\Nas.Net\Nas.Dto\Sync\SyncAppNotesDto.cs`

## 范围

包含：

- `nas_app_notes` 表结构、DB 版本 12 迁移、便签 DB 函数。
- `api.rs` 的 Pull/Push 协议与 DTO。
- `commands.rs` 的 `note_*` 命令字段扩展与同步实现。
- `NotesView.vue` 字段适配（预览、置顶、归档、优先级、文件夹、未同步标记）与三语文案。
- 单元测试：预览生成、增删改查、远端落库规则、v11→v12 迁移。

不包含：

- 提醒推送、标签（tags）、附件、富文本。
- 自动定时同步（仍由界面按钮手动触发）。
- 其它 App 数据类型（短信/联系人/GTD）。

## 数据模型（`nas_app_notes`）

与 Android DAO 字段一一对应，时间戳统一为 Unix 毫秒。

| 字段 | 类型 | 默认 / 说明 |
| --- | --- | --- |
| id | i64 | 主键，非自增，复用 `next_id()` |
| res_id | String | 来源应用资源 ID，默认 `""` |
| client | i32 | 终端类型，取 `platform::client_type()`（Windows = 20） |
| types | i32 | 便签类型，固定 1（纯文本） |
| title | String | 标题，空标题保存为「无标题笔记」 |
| content | Option\<String\> | 正文 |
| preview | String | 预览，按 `note_preview` 生成 |
| folder | String | 文件夹，空值存 `default` |
| source | Option\<String\> | 来源应用，新建默认 `nas` |
| color | i32 | 颜色，默认 0 |
| date_created | i64 | 便签创建时间（毫秒） |
| date_modified | i64 | 便签修改时间（毫秒） |
| reminder_time | i64 | 提醒时间（毫秒），默认 0 |
| pinned | bool | 是否置顶 |
| archived | bool | 是否归档 |
| priority | i32 | 0 普通 / 1 重要 / 2 紧急 |
| nas_id | i64 | 服务端记录 ID，0 表示尚未上传 |
| modify_time | i64 | 本地修改时间（毫秒） |
| row_delete | i32 | 删除标记：1 未删除 / 2 已删除 |
| sync_time | i64 | 服务端同步基线时间（毫秒） |
| sync_handle | i32 | 同步状态：1 待同步 / 3 已完成 |
| sync_result | i32 | 同步结果：0 无 / 1 失败 / 2 成功 |
| sync_message | String | 同步结果说明 |
| row_status | i32 | 数据状态：1 正常 / -1 删除 |
| create_time | i64 | 记录创建时间（毫秒） |
| update_time | i64 | 记录更新时间（毫秒） |

新增枚举常量：

- `sync/model.rs` 增加 `pub mod row_delete { pub const NO: i32 = 1; pub const YES: i32 = 2; }`。
- `sync/model.rs` 增加 `pub mod note_handle { pub const TODO: i32 = 1; pub const DONE: i32 = 3; }`（对齐旧版 `ScmConstats`，**不得**复用 `handle` 模块的 1/3/4 语义）。

## 数据库迁移（DB_VER 11 → 12）

- `DB_VER = 12`，`DB_VER_DATE = "2026-11-24"`。
- `note` 实体 `table_name` 改为 `nas_app_notes`，字段按上表重写。
- `upgrade_schema` 增加 `if from < 12`：
  1. 若存在 `nas_note`：按 `Schema::create_table_from_entity(note::Entity)` 建 `nas_app_notes`（已存在时报错忽略）。
  2. 执行 `INSERT INTO nas_app_notes (...) SELECT ... FROM nas_note`，映射关系：
     - `summary → preview`
     - `create_time → date_created`
     - `update_time → date_modified`
     - `client = platform::client_type()`，`types = types`，`title/content` 原样
     - `folder = 'default'`，`source = 'nas'`，`res_id = ''`，`color = 0`，`reminder_time = 0`
     - `pinned = 0`，`archived = 0`，`priority = 0`
     - `nas_id = 0`，`modify_time = update_time`
     - `row_delete = 1`，`sync_time = 0`，`sync_handle = 1`，`sync_result = 0`，`sync_message = ''`
     - `row_status/create_time/update_time` 原样
  3. `DROP TABLE nas_note`。
- 新库由 `ensure_schema` 直接建 `nas_app_notes`，`note_stmt` 继续沿用。

## DB 层（`src-tauri/src/db.rs`）

`NoteInput`（内部结构）字段：

```text
id: Option<i64>, title: String, content: String,
folder: Option<String>, source: Option<String>, color: i32,
pinned: bool, archived: bool, priority: i32,
reminder_time: i64, res_id: Option<String>
```

函数：

- `note_preview(content: &str) -> String`：取 `\n` 前第一行 → 去掉 `\r` → 字符数 > 32 时取前 29 字符 + `…`。
- `list_notes(conn, keyword) -> Vec<note::Model>`：过滤 `row_status != DELETED` 且 `row_delete != YES`；排序 `pinned DESC, date_modified DESC`；关键字匹配 `title/preview/content`。
- `get_note(conn, id)`：按主键。
- `save_note(conn, NoteInput) -> note::Model`：
  - 标题 trim 后为空用「无标题笔记」。
  - `folder` 空 → `default`；`source` 空 → `nas`；`res_id` 空 → `""`；`preview = note_preview(content)`。
  - 新增：`client = platform::client_type()`、`types = 1`、`date_created = date_modified = now`、`nas_id = 0`、`modify_time = now`、`row_delete = NO`、`sync_time = 0`、`sync_handle = TODO`、`sync_result = NONE`、`sync_message = ""`、`row_status = ENABLED`、`create_time = update_time = now`。
  - 更新：写可编辑字段，`date_modified = modify_time = update_time = now`，重置 `sync_handle = TODO`、`sync_result = NONE`、`sync_message = ""`。
- `delete_notes(conn, ids) -> u64`：
  - `nas_id == 0`：物理删除。
  - `nas_id != 0`：逻辑删除，置 `row_delete = YES`、`sync_handle = TODO`、`sync_result = NONE`、`sync_message = ""`、`modify_time = update_time = now`。
- `list_notes_todo(conn)`：`sync_handle == TODO` 且 `row_status != DELETED`，按 `update_time ASC`。
- `mark_note_sync_failure(conn, id, message)`：`sync_result = FAILURE`、`sync_message = message`（不改变 handle，便于下次重试，与 Android `updateDao` 行为一致）。
- `mark_note_sync_done(conn, id, nas_id, sync_time, message)`：回写 `nas_id/sync_time`、`sync_handle = DONE`、`sync_result = SUCCESS`、`sync_message = message`。
- `apply_remote_note(conn, dto: RemoteNote, force: bool) -> Result<bool, DbErr>`：
  - 按 `nas_id` 查找本地：
    1. 不存在 → 新建并置 `sync_handle = DONE`、`sync_result = SUCCESS`，返回 `true`。
    2. `dto.sync_time == local.sync_time` → 已一致，跳过，返回 `false`。
    3. `dto.sync_time > local.sync_time` → 用远端字段整体覆盖，置 `DONE/SUCCESS`，返回 `true`。
    4. `local.sync_handle == TODO && !force` → 保留本地，返回 `false`。
    5. 其它 → 用远端字段整体覆盖，置 `DONE/SUCCESS`，返回 `true`。
  - 覆盖时写入 `client/types/title/content/preview/folder/source/color/date_created/date_modified/reminder_time/pinned/archived/priority/res_id/row_delete/sync_time`，并 `row_status = ENABLED`、`update_time = now`。
  - `content` 为空时按 `""` 落库。

## HTTP 协议（`src-tauri/src/api.rs`）

删除旧的 `RemoteNoteSummary`、`RemoteNote`、`NotePush`、`note_remote_list/get/save`。

新增：

```text
mod note_result { NONE=0, ACCEPTED=1, REJECTED=2, NOT_FOUND=3 }
```

- `NotePushDto`（`Serialize`，字段名保持 snake_case，不加 `rename_all`）：`nas_id, row_delete, modify_time, sync_time, sync_result, row_status, create_time, update_time, client, types, title, content, folder, source, color, date_created, date_modified, reminder_time, pinned, archived, priority, res_id`。
- `SyncNoteDto`（`Deserialize`，`#[serde(default)]`）：字段同上，另含 `os_params`（可为 `serde_json::Value`，仅接收不处理）。数值字段统一用 `de::i64_or_string` 并同时声明 snake_case 与 camelCase `alias`；`content/source` 用 `Option<String>`，`title/folder/res_id` 用 `String`；`pinned/archived` 用 `bool`。
- `note_pull(http, info, time: i64, page: u32, limit: u32) -> AppResult<PageResult<SyncNoteDto>>`：`GET /NasSyncNotes/Pull`，查询参数 `time/page/limit`，复用 `get_query` 与 `PageResult`。
- `note_push(http, info, note: &NotePushDto) -> AppResult<SyncNoteDto>`：`POST /NasSyncNotes/Push`，复用 `post_json(..., Some(info))`。

## 命令层（`src-tauri/src/commands.rs`）

- `NoteItem` 扩展为全部字段（`camelCase`，`id/nasId` 以字符串返回，`content/source` 返回字符串，`pinned/archived` 返回 bool）。
- `NoteInput` 扩展：`id?/title/content/folder?/source?/color?/pinned?/archived?/priority?/reminderTime?/resId?`，映射到 `db::NoteInput`。
- `note_list/note_get/note_save/note_delete` 名称与前端调用保持不变。
- `note_sync` 重写：

```text
1. require_terminal
2. 读取 db::list_notes_todo：
   - 组装 NotePushDto，调用 api::note_push
   - Ok(result) 且 sync_result == NOT_FOUND → db::mark_note_sync_failure("服务端返回找不到数据！")，failed++
   - Ok(result) 且 sync_result == REJECTED → db::apply_remote_note(result, true)；再 mark_note_sync_done(id, result.nas_id, result.sync_time, "已使用服务端数据！")，uploaded++
   - Ok(result) 其它（ACCEPTED / NONE）→ mark_note_sync_done(id, result.nas_id, result.sync_time, "数据同步完成！")，uploaded++
   - Err(e) → mark_note_sync_failure(e.to_string())，logger::warn("便签", ...)，failed++
3. 读取 settings key `notes.remote_time`（缺省 0），循环 page=1、limit=50 调用 api::note_pull：
   - items 为空或不足 50 → 结束
   - 每条记录先更新 remote_time = max(remote_time, dto.sync_time)
   - db::apply_remote_note(dto, false) 返回 true → downloaded++
   - 每轮结束 set_setting("notes.remote_time", remote_time)
4. 返回 { uploaded, downloaded, failed }
```

## 前端（`src/views/addons/NotesView.vue`）

- 列表项展示 `preview`（不再是 `summary`），显示 `updateTime`；置顶项加「置顶」标记，`syncHandle === 1` 显示「未同步」标记，`archived` 显示「已归档」。
- 默认隐藏归档便签，工具栏提供「显示归档」开关（仅前端过滤）。
- 编辑器新增：
  - 文件夹输入框（`folder`）。
  - 优先级下拉：0 普通 / 1 重要 / 2 紧急。
  - 置顶、归档复选框。
- 保存请求携带 `folder/priority/pinned/archived`；删除仍调用 `noteDelete`。
- 同步完成提示沿用 `uploaded/downloaded/failed`；同步后刷新列表与当前详情。
- 保持现有防抖自动保存与 `Ctrl+S` / `Ctrl+N`。

新增 i18n key（`zh-CN` / `zh-TW` / `en` 三份同步补齐）：

```text
tools.notes.folderPlaceholder
tools.notes.pinned
tools.notes.archived
tools.notes.priority
tools.notes.priorityNormal
tools.notes.priorityImportant
tools.notes.priorityUrgent
tools.notes.showArchived
tools.notes.unsynced
tools.notes.archivedTag
```

## 测试与验证

- `db.rs` 单元测试：
  - `note_preview`：多行、含 `\r`、超 32 字符截断。
  - 新增/更新/搜索/逻辑删除：更新后 `sync_handle == TODO`、`date_modified` 递增；`nas_id != 0` 的删除只置 `row_delete = YES`。
  - `apply_remote_note`：新建、远端更新、`sync_time` 相等跳过、本地 TODO 保护、`force` 覆盖。
  - v11→v12 迁移：构造 `nas_note` 旧表数据，执行 `setup_schema` 后校验 `nas_app_notes` 字段映射与 `nas_note` 已删除。
- 命令与前端：`npm run build` 通过；`npm run tauri dev` 手工验证列表、编辑、删除、同步。
- 后端：`cd src-tauri; cargo check`；`cargo test --lib`。
