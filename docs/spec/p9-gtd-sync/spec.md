# P9 待办（GTD）数据模型与同步规格说明

## 背景

当前本地 `gtd_task` 是自建结构（`status/priority/due_date/category`），与 Android 客户端 `nas_gtd_header` / `nas_gtd_detail` 及服务端 `/NasSyncGtd/Push|Pull` 不兼容，也没有任何同步能力。
本阶段按 Android DAO 重建本地表，并按 `NasGtdSync` 的「先 push 待同步记录、再 pull 增量」流程接入待办同步。

参考文件：

- `D:\workspace\Git\Nas.Android\app\src\main\java\com\scm\nas\dao\app\NasAppGtdHeaderDao.java`
- `D:\workspace\Git\Nas.Android\app\src\main\java\com\scm\nas\dao\app\NasAppGtdDetailDao.java`
- `D:\workspace\Git\Nas.Android\app\src\main\java\com\scm\nas\sync\gtd\NasGtdSync.java`
- `D:\workspace\Git\Nas.Net\Nas.Server\Sync\Gtd\NasSyncGtdService.cs`
- `D:\workspace\Git\Nas.Net\Nas.Dto\Sync\SyncAppGtdDto.cs`

## 范围

包含：

- `nas_gtd_header` / `nas_gtd_detail` 表结构，DB 版本 12 → 13 迁移。
- 待办头档 DB 函数（增删改查、逻辑删除、同步标记、远端落库）与明细 DB 函数。
- `api.rs` 的 `/NasSyncGtd/Pull|Push` 协议与 DTO。
- `commands.rs` 的 `gtd_task_*` 命令字段扩展、`gtd_task_sync` 同步、`gtd_detail_*` 命令。
- `GtdView.vue` 适配（handle 1/2/3、priority 1..4、next_time 毫秒、提醒/通知/周期、同步按钮、子任务管理）。
- 三语文案同步调整。
- 单元测试：增删改查、逻辑删除、远端落库规则、v12→v13 迁移。

不包含：

- 待办明细同步（Android 与服务端均不同步 `nas_gtd_detail`，仅本地）。
- 提醒推送、通知通道实现、cron 解析与自动生成明细。
- 待办分类（`cat_id` 无分类接口，界面不展示）。
- 自动定时同步（仅界面按钮手动触发）。

## 枚举常量（`src-tauri/src/sync/model.rs`）

- 删除 `gtd_status`（0..3）。
- 修改 `gtd_priority`：`LEVEL_1=1`（紧急且重要）、`LEVEL_2=2`（紧急不重要）、`LEVEL_3=3`（不紧急但重要）、`LEVEL_4=4`（不重要不紧急）。
- 新增 `gtd_handle`：`TODO=1`、`DOING=2`、`DONE=3`（任务状态，非同步状态）。
- 新增 `gtd_remind`：`CLOSE=1`、`OPEN=2`。
- 新增 `gtd_notice`：`NONE=0`、`SMS=1`、`EMAIL=2`、`ALERT=3`。
- 新增 `gtd_sync`：`TODO=1`、`DONE=3`（`sync_handle`，与 `note_handle` 同值但语义独立）。
- 复用已有 `row_delete`（`NO=1`/`YES=2`）、`result`（`NONE=0`/`FAILURE=1`/`SUCCESS=2`）、`row_status`。

## 数据模型

### `nas_gtd_header`（待办头档）

与 `NasAppGtdHeaderDao` 对应，时间戳统一为 Unix 毫秒。

| 字段 | 类型 | 默认 / 说明 |
| --- | --- | --- |
| id | i64 | 主键，非自增，复用 `next_id()` |
| cat_id | i64 | 分类编号，无分类接口，默认 0 |
| title | String | 标题，必填，最长 256 |
| remark | Option\<String\> | 备注，最长 1024，空存 NULL |
| priority | i32 | 1..4，见 `gtd_priority` |
| remind | i32 | 1 不提醒 / 2 提醒 |
| cron | Option\<String\> | 周期表达式，最长 128 |
| notice | i32 | 0 无 / 1 短信 / 2 邮件 / 3 提醒 |
| last_time | i64 | 上次执行时间（毫秒），默认 0 |
| next_time | i64 | 下次/截止时间（毫秒），默认 0 |
| handle | i32 | 任务状态 1 待办 / 2 进行中 / 3 已完成 |
| source | Option\<String\> | 来源，新建固定 `nas` |
| nas_id | i64 | 服务端记录 ID，0 表示尚未上传 |
| row_delete | i32 | 删除标记：1 未删除 / 2 已删除 |
| modify_time | i64 | 本地修改时间（毫秒） |
| sync_time | i64 | 服务端同步基线时间（毫秒） |
| sync_handle | i32 | 同步状态：1 待同步 / 3 已完成 |
| sync_result | i32 | 同步结果：0 无 / 1 失败 / 2 成功 |
| sync_message | String | 同步结果说明 |
| row_status | i32 | 数据状态：1 正常 / -1 删除 |
| create_time | i64 | 创建时间（毫秒） |
| update_time | i64 | 更新时间（毫秒） |

### `nas_gtd_detail`（待办明细，仅本地）

与 `NasAppGtdDetailDao` 对应，不参与同步。

| 字段 | 类型 | 默认 / 说明 |
| --- | --- | --- |
| id | i64 | 主键，非自增 |
| header_id | i64 | 所属头档 id |
| time | i64 | 明细时间（毫秒），默认当前时间 |
| title | Option\<String\> | 标题，最长 256 |
| remark | Option\<String\> | 备注，最长 1024 |
| priority | i32 | 1..4 |
| remind | i32 | 1..2 |
| notice | i32 | 0..3 |
| handle | i32 | 1 待办 / 2 进行中 / 3 已完成 |
| row_status | i32 | 1 正常 / -1 删除 |
| create_time | i64 | 创建时间（毫秒） |
| update_time | i64 | 更新时间（毫秒） |

## 数据库迁移（DB_VER 12 → 13）

- `DB_VER = 13`，`DB_VER_DATE = "2026-11-24"`。
- 删除 `gtd_task` 实体，新增 `gtd_header`、`gtd_detail` 实体。
- `upgrade_schema` 增加 `if from < 13`：
  1. 若存在 `gtd_task`：用 `Schema::create_table_from_entity` 创建 `nas_gtd_header` 与 `nas_gtd_detail`（已存在时忽略错误）。
  2. `INSERT OR REPLACE INTO nas_gtd_header (...) SELECT ... FROM gtd_task`，映射：
     - `content → remark`，`id/title/row_status/create_time/update_time` 原样。
     - `priority`：旧 0→4、1→3、2→2、3→1（旧值越大越紧急，新值 1 最紧急）。
     - `handle`：旧 status 0→1、1→2、2→3、3（已取消）→1。
     - `next_time = due_date * 1000`（仅当 `0 < due_date < 10000000000`，兼容已换算数据）。
     - `remind=1`、`notice=0`、`cron=NULL`、`last_time=0`、`cat_id=0`、`source='nas'`。
     - `nas_id=0`、`row_delete=1`、`modify_time=update_time`、`sync_time=0`、`sync_handle=1`、`sync_result=0`、`sync_message=''`。
     - 旧 `category` 丢弃。
  3. `drop_table("gtd_task")`。
- `ensure_schema`：`gtd_task_stmt` 替换为 `gtd_header_stmt` 与 `gtd_detail_stmt`，两者都执行建表。
- 版本测试自动校验 `DB_VER`/`DB_VER_DATE`，无需手工改断言。

## DB 函数（`src-tauri/src/db.rs`）

头档：

- `GtdHeaderInput { id, title, remark, priority, remind, notice, cron, last_time, next_time, handle }`。
- `list_gtd_headers(conn, handle: Option<i32>) -> Vec<gtd_header::Model>`
  - 过滤 `row_status != DELETED` 且 `row_delete != YES`。
  - `handle` 在 1..=3 时按 handle 过滤。
  - 排序：`handle asc, priority asc, next_time asc, id desc`。
- `get_gtd_header(conn, id)`。
- `save_gtd_header(conn, input)`：
  - 标题 trim 后非空，否则 `DbErr::Custom("任务标题不能为空")`，最长 256。
  - `remark` 最长 1024、`cron` 最长 128，空串转 NULL。
  - `priority.clamp(1,4)`、`remind.clamp(0,2)`、`notice.clamp(0,3)`、`handle.clamp(0,3)`、`last_time/next_time.max(0)`。
  - 新增：`row_status=ENABLED`、`source=Some("nas")`、`nas_id=0`、`row_delete=NO`、`sync_time=0`、`sync_handle=TODO`、`sync_result=NONE`、`sync_message=""`、三个时间均为 `now_millis()`。
  - 更新：保留 `nas_id/source/cat_id`，`modify_time/update_time=now`，重新置 `sync_handle=TODO`、`sync_result=NONE`、`sync_message=""`。
- `delete_gtd_headers(conn, ids) -> u64`：
  - 不存在跳过；`nas_id == 0` 物理删除，并级联物理删除 `nas_gtd_detail.header_id == id`。
  - `nas_id > 0` 逻辑删除：`row_delete=YES`、`sync_handle=TODO`、`sync_result=NONE`、`sync_message=""`、`modify_time/update_time=now`。
- `toggle_gtd_handle(conn, id)`：复选框二态切换，1/2→3、3→1，其它值→3；需要指定进行中等具体状态时走 `save_gtd_header`；同时重置同步标记与 `modify_time/update_time`。
- `list_gtd_todo(conn)`：`sync_handle == TODO` 且 `row_status != DELETED`，按 `update_time asc`。
- `mark_gtd_sync_failure(conn, id, message)`：`sync_result=FAILURE`、`sync_message=message`（不改 `sync_handle`）。
- `mark_gtd_sync_done(conn, id, nas_id, sync_time, message)`：回写 `nas_id/sync_time`，`sync_handle=DONE`、`sync_result=SUCCESS`、`sync_message=message`。
- `RemoteGtd { nas_id, cat_id, title, remark, priority, remind, cron, notice, last_time, next_time, handle, row_delete, modify_time, sync_time }`。
- `apply_remote_gtd(conn, &RemoteGtd, force) -> bool`：
  - 按 `nas_id` 查找；无则插入（`sync_handle=DONE`、`sync_result=SUCCESS`、`row_status=ENABLED`、`source=Some("nas")`、创建/更新时间=now），返回 true。
  - `remote.sync_time == local.sync_time` → false。
  - `remote.sync_time < local.sync_time && local.sync_handle == TODO && !force` → false（保护本地待同步修改）。
  - 否则覆盖业务字段与 `row_delete/modify_time/sync_time`，置 `sync_handle=DONE`、`sync_result=SUCCESS`、`sync_message=""`，返回 true。
  - 规范化：`title` 空则 `未命名任务`；`priority` 不在 1..=4 取 1；`remind`/`notice`/`handle` 越界取默认（1/0/1）。

明细：

- `GtdDetailInput { id, header_id, time, title, remark, priority, remind, notice, handle }`。
- `list_gtd_details(conn, header_id)`：过滤 `row_status != DELETED`，按 `time asc, id asc`。
- `get_gtd_detail(conn, id)`。
- `save_gtd_detail(conn, input)`：`title/remark` 均空时报「子任务内容不能为空」；`title` 最长 256、`remark` 最长 1024；`time == 0` 时取 now；`priority.clamp(1,4)`、`remind.clamp(0,2)`、`notice.clamp(0,3)`、`handle.clamp(1,3)`；新增写 `row_status=ENABLED`、创建/更新时间=now，更新只改 `update_time`。
- `delete_gtd_details(conn, ids) -> u64`：明细仅本地，物理删除。

## HTTP 协议（`src-tauri/src/api.rs`）

- `pub mod gtd_result { NONE=0, ACCEPTED=1, REJECTED=2, NOT_FOUND=3 }`。
- `GtdPushDto`（`Serialize`，snake_case）：
  `id, nas_id, row_delete, modify_time, sync_time, sync_result, row_status, create_time, update_time, cat_id, title, remark, priority, remind, cron, notice, last_time, next_time, handle, source`。
  - **`id` 必须填本地 `nas_id`**：服务端用 `id` 判断新建/更新，用 `nas_id` 查找记录（与 Android `dto.setId(dao.getNasId())` 一致）。
  - `remark/cron/source` 用 `Option<String>`；标题/备注空值也照常发送。
- `SyncGtdDto`（`Deserialize`，`#[serde(default)]`）：
  `nas_id, row_delete, modify_time, sync_time, sync_result, row_status, create_time, update_time, cat_id, title, remark, priority, remind, cron, notice, last_time, next_time, handle`。
  - 长整型统一 `de::i64_or_string`，并补 camelCase alias（如 `nasId`、`syncTime`、`catId`、`lastTime`、`nextTime`）。
  - `remark/cron` 为 `Option<String>`。
- `gtd_pull(http, info, time, page, limit) -> AppResult<PageResult<SyncGtdDto>>`：`GET /NasSyncGtd/Pull?time=&page=&limit=`。
- `gtd_push(http, info, &GtdPushDto) -> AppResult<SyncGtdDto>`：`POST /NasSyncGtd/Push`。

## Tauri 命令（`src-tauri/src/commands.rs`）

- `GtdTaskItem` 字段改为：`id`(String)、`nasId`(String)、`catId`(String)、`title`、`remark`、`priority`、`remind`、`cron`、`notice`、`lastTime`、`nextTime`、`handle`、`source`、`syncHandle`、`syncResult`、`syncMessage`、`rowDelete`、`rowStatus`、`updateTime`、`createTime`。
- `GtdTaskInput`（camelCase）：`id: Option<String>`、`title`、`remark`、`priority`、`remind`、`notice`、`cron`、`lastTime`、`nextTime`、`handle`。
- 命令：
  - `gtd_task_list(handle: Option<i32>)`。
  - `gtd_task_save(input)`。
  - `gtd_task_delete(ids: Vec<String>)` → `u32`。
  - `gtd_task_toggle(id: String)`。
  - `gtd_task_sync()` → `GtdTaskSyncResult { uploaded, downloaded, failed }`。
  - `gtd_detail_list(header_id: String)`、`gtd_detail_save(input)`、`gtd_detail_delete(ids: Vec<String>)`。
- 同步实现（对齐 `NasGtdSync`）：
  1. push：遍历 `db::list_gtd_todo`，构造 `GtdPushDto`（`id = nas_id`）。
     - 响应 `NOT_FOUND`：`mark_gtd_sync_failure(..., "服务端返回找不到数据！")`，`failed += 1`。
     - `REJECTED`：`apply_remote_gtd(..., true)` 后用服务端 `nas_id/sync_time` 调 `mark_gtd_sync_done(..., "已使用服务端数据！")`，`uploaded += 1`。
     - 其它：`mark_gtd_sync_done(..., "数据同步完成！")`，`uploaded += 1`。
     - 网络/响应错误：`mark_gtd_sync_failure(..., e)`，`logger::warn("待办", ...)`，`failed += 1`。
  2. pull：基线 `settings` key `gtd.remote_time`（默认 0），每页 50 条循环：
     - `remote_time = max(remote_time, item.sync_time)`；`apply_remote_gtd(false)` 为 true 时 `downloaded += 1`。
     - 每轮写回 `gtd.remote_time`；`items` 为空或不足 50 条时结束。
- 明细命令与头档无关，直接映射 `GtdDetailItem { id, headerId, time, title, remark, priority, remind, notice, handle, updateTime, createTime }`。
- `lib.rs` 的 `invoke_handler` 注册新增与改名后的命令。
- `src/api/index.js` 增加 `gtdTaskSync`、`gtdDetailList`、`gtdDetailSave`、`gtdDetailDelete`，并保持 `gtdTaskList(handle)` 参数名。

## 前端（`src/enums.js`、`src/views/addons/GtdView.vue`）

- `enums.js`：删除 `GTD_STATUS`，新增 `GTD_HANDLE { TODO:1, DOING:2, DONE:3 }`；`GTD_PRIORITY` 改为 `LEVEL_1..LEVEL_4 = 1..4`；新增 `GTD_REMIND`、`GTD_NOTICE`。
- `GtdView.vue`：
  - 过滤页签：全部 / 待办(1) / 进行中(2) / 已完成(3)，去掉「已取消」。
  - 状态切换 1→2→3→1；优先级颜色按 1..4 映射（1 最红）。
  - 列表展示标题、备注摘要、优先级、`next_time`（毫秒）与逾期标记；`syncHandle === 1` 显示未同步标记。
  - 新建/编辑表单：标题、备注、优先级、截止时间（`datetime-local` ↔ 毫秒）、提醒、通知、周期表达式；移除「分类」。
  - 编辑已有任务时展示子任务：查询 `gtd_detail_list(id)`，可新增、勾选完成/取消完成、删除；新建任务保存后再进入编辑即可添加子任务。
  - 工具栏增加「同步」按钮，调用 `gtdTaskSync`，完成后提示「上传 x / 下载 y / 失败 z」，并刷新列表。
  - 时间转换：`next_time` 毫秒；`datetime-local` 为空存 0。
- 三语文案（`tools/{zh-CN,zh-TW,en}.js`）：
  - 删除 `tools.gtd.handle.cancelled`、`tools.gtd.category`、`tools.gtd.priority.{low,medium,high,urgent}`。
  - 新增/保留：`status.{todo,doing,done}`、`priority.level1..level4`、`remind`、`remind.{close,open}`、`notice`、`notice.{none,sms,email,alert}`、`cron`、`cronPlaceholder`、`dueDate`（文案改为“截止时间”）、`sync`、`syncing`、`syncResult`、`syncFailed`、`pendingSync`、`details`、`detailPlaceholder`、`addDetail`、`detailEmpty`、`detailDelete`。
  - `syncResult` 使用 `{uploaded}/{downloaded}/{failed}` 插值。

## 测试（`src-tauri/src/db.rs`）

- 重写 `gtd_task_tests`：
  - 新增 3 条不同优先级的任务，验证按 `priority asc` 排序、按 handle 过滤、默认同步字段。
  - `toggle_gtd_handle` 1/2→3、3→1（复选框二态切换）。
  - 更新任务：trim、空备注转 NULL、越界 priority/handle 被收敛、同步标记重置为 TODO。
  - 空标题返回错误。
  - `nas_id == 0` 物理删除；`mark_gtd_sync_done` 后删除为逻辑删除（`row_delete=YES`、`sync_handle=TODO`，列表不再显示）。
  - `apply_remote_gtd`：新建、`sync_time` 相同跳过、本地 TODO 且远端较旧保留、远端较新覆盖、`force` 覆盖。
  - 明细：新增/列表/更新/物理删除；删除头档时级联删除明细。
- 新增迁移测试：建 `gtd_task` 旧表并写入 `status=2, priority=3, due_date=100`，写入版本 12，`setup_schema` 后断言 `nas_gtd_header` 存在、`gtd_task` 已删除，映射为 `priority=1`、`handle=3`、`next_time=100000`、`remark` 保留。

## 验证

1. `cd src-tauri; cargo check` 无新增告警。
2. `cd src-tauri; cargo test --lib` 全部通过。
3. `npm run build` 通过。
4. `npm run tauri dev` 手工回归：新建/编辑/切换/删除、子任务增删、同步按钮与 `gtd.remote_time` 基线推进。
