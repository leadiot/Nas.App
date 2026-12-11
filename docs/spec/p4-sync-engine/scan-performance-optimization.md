# 本地扫描性能与事务化方案

> 状态：**阶段 1~6 已实施（2026-12-10）**，实施差异见第 10 节；远端 A~E 已实施（2026-12-11），见第 12 节。手工回归待执行。
> 日期：2026-12-10
> 关联：`spec.md`（同步引擎总规格）、AGENTS.md「同步引擎」「数据库」约定。
> 结论：分块事务可行且收益明显，但**不能开大事务**；真正需要先解决的是「块事务回滚后残留 TODO 被判为删除」的误删风险，以及未变化文件的无效写入。手动扫描与调度循环的交互另见第 9 节。

## 1. 背景

`local::full_scan` 在三种时机触发（`sync/scheduler.rs:865-905`）：应用启动后首次 tick（`!state.initialized`）、跨天（`state.day != day`）、手动扫描（`force_full`）。目录较大时，扫描耗时主要不在读磁盘，而在**逐文件、逐条 autocommit 的数据库写入**。

数据库连接只设置了 `journal_mode=WAL`（`db/schema.rs:53-70`），未设置 `synchronous`，SQLite 默认为 `FULL`：每条语句提交都要 fsync 一次 WAL。扫描循环里每个文件至少两条写语句，等于每个文件至少两次 fsync。

本文档记录现状成本、事务可行性、并发与失败语义分析，以及分阶段优化方案，供后续实施与回归对照。

## 2. 现状成本拆解

以单个同步目录、N 个文件（含子目录 M 个）为例：

| 阶段 | 语句数 | 位置 | 说明 |
| --- | --- | --- | --- |
| 全部记录置 TODO | 1 条全表 UPDATE | `sync/local.rs:242` → `db/sync_log.rs:400-418` | 写 `scan` 与 `update_time` |
| 每个条目查台账 | N + M 条 SELECT | `sync/local.rs:324-325`、`361-362` | `find_res_child` 按 `(folder_id, dir_id, file_type, name)` 查 |
| 每个条目回写状态 | N + M 条 UPDATE | `sync/local.rs:328`、`387`、`389`、`392` | **未变化的文件也要写** `set_res_scan_one(NORMAL)`，刷新 `update_time` |
| 判删除 | 1 条 UPDATE | `sync/local.rs:405` → `db/sync_log.rs:421-437` | 仍为 TODO 的记录标 DELETE，排除 `dir_id=1` 的根记录 |
| 生成上传日志 | 每个变更文件 1 INSERT + 1 UPDATE | `sync/local.rs:459-511` | `list_res_by_scan` 后逐条 `insert_log_file` + `set_res_scan_one` |
| 末尾二次对账 | 1 次全量 SELECT + 逐条补建/删除 | `sync/local.rs:432-450`、`518-564` | 先 `build_snapshot` 再整树遍历一次文件系统 |

数量级：10 万文件、无变化时，数据库侧约 `10 万 SELECT + 20 万 UPDATE`；如果是一次新增/变更（例如首次同步），还要再加每个文件 2 条日志相关语句。

索引本身是够用的：

- `IDX_nas_res_file_folder_dir_name (folder_id, dir_id, name)` 覆盖 `find_res_child` 的前缀（`file_type` 为残余过滤），也适合「按目录批量查子项」。
- `IDX_nas_res_file_folder_scan (folder_id, scan)` 覆盖 `list_res_by_scan`。
- 见 `db/schema.rs:598-604`。

所以瓶颈不是索引缺失，而是**语句条数与提交次数**。

## 3. 事务可行性与并发分析

### 3.1 可以启用

sea-orm 的 `conn.begin()` 项目内已有用例（`db/folders.rs:22`、`db/sms.rs:306`、`db/contacts.rs:269`）。扫描写入都是同一条连接上的顺序语句，合并成一个事务在语言层面没有障碍。

### 3.2 不能开大事务

- WAL 支持「多读单写」，但 sea-orm 的 SQLite 连接池在未显式配置时默认 `max_connections = 1`，所有查询实际共用一条连接排队执行。长事务不仅占写锁，还会让 UI 查询与其它目录的写入排在后面；分块提交的作用就是把单次排队时间压到毫秒级。
- 每个同步目录是一个独立并发任务（`sync/scheduler.rs:386-401`），多个目录会同时扫描、上传、下载、轮询远端日志。
- sqlx 的 `busy_timeout` 为 5 秒（`db/schema.rs:52` 注释）。一个覆盖 10 万行的长事务会长时间占住写锁，其他目录的写入、上传进度回写（`success_log_file` / `failure_log_file`）、远端 `poll_logs` 落日志、媒体索引都会等待，超过 5 秒即 `SQLITE_BUSY`。

结论：**按目录或每 200~500 行提交一次**，把单次持锁时间控制在毫秒级。跨目录的写仍然串行，但等待时间短，不会触发超时。

### 3.3 同目录已有串行化

同一个目录内的扫描、增量、上传、下载由 per-folder gate 串行（`sync/scheduler.rs:769-773`），watcher 本身不写数据库，只把变更交给 tick。因此**同目录不会出现扫描与增量并发写**；需要防的只有跨目录与用户命令（`commands/sync.rs` 的启停、删除目录等）。

### 3.4 扫描期间文件变化：事务冻结不了磁盘

事务隔离的是数据库，不是文件系统。扫描读到的是某一时刻的 `stat`，提交前后文件再变，台账会短暂落后。这与是否启用事务无关，现有设计已有三层兜底：

1. 扫描前 `take_changes()` 丢弃旧事件，扫描期间 watcher 继续收集（`sync/scheduler.rs:900-903`）；
2. 全量扫描末尾重新 `build_snapshot`，用 `reconcile_snapshot` 补上「台账遍历」与「快照构建」之间的新增/删除（`sync/local.rs:432-450`、`518-564`）；
3. 下一轮增量用快照差集比对（`sync/local.rs:567-592`、`769-927`）。

扫描期间发生变化的最终结果都是「延后一个 tick」，不会丢：

| 变更时机 | 结果 |
| --- | --- |
| 扫描后新建 | 快照对账或下轮增量判 CREATE |
| 扫描后删除 | 下轮增量判 DELETE |
| 扫描后修改 | 下轮增量判 CHANGE |
| 扫描中修改后又改回 | size/mtime 回到原值，视为未变化，符合现有判定 |
| 扫描中重命名 | watcher hint 配对，或快照差异按元数据配对 |

如果后续按阶段 5 改成「一次快照 + 一批事务写入」，需要把 `take_changes()` 的时机从「扫描前」调整到「快照生成前」，否则快照生成到提交之间的事件可能被丢弃或重复。

### 3.5 新的失败模式：块事务回滚后的残留 TODO

这是启用事务后必须处理的风险，优先级高于锁冲突。

现有流程依赖「先全部置 TODO，最后仍为 TODO 的判删除」。改成块事务后，如果某一块执行失败并回滚：

- 该块内的记录仍是 `reset_res_scan` 写入的 `TODO`；
- 如果继续执行到 `todo_to_delete`，这些记录会被当成「本地已删除」，生成 DELETE 日志上传云端，形成**误删**。

必须遵守的约束：

1. 任一 chunk 失败 → 中止本轮扫描，不继续删除判定；
2. 把残留 TODO 恢复为 NORMAL：`reset_scan_state(conn, folder.id, scan::TODO, scan::NORMAL)`（`db/sync_log.rs:456-476`），或直接跳过 `todo_to_delete`；
3. 失败时不写回新快照（不更新 `state.snapshot`），避免基线领先于台账；
4. 差集判删除的方案（阶段 4）要把差集计算与删除标记放在同一事务边界内。

另外，`next_id()` 是微秒时间戳（`db.rs:146-149`）。批量构造 `ActiveModel` 时如果连续取值而不 `await`，可能在同一微秒生成相同主键。批量插入需保证单调递增（例如 `max(last + 1, now_micros)`）。

### 3.6 事务内不要包含 FS 与网络

事务只包数据库写入。文件遍历放到 `spawn_blocking`，网络请求放到事务外，否则持锁时间不可控，且失败回滚语义会牵连外部副作用。

## 4. 分阶段方案

### 阶段 1：PRAGMA 调优（低风险）

改动点：`db/schema.rs` 的 `init` / `enable_wal`。

- `PRAGMA synchronous = NORMAL`：WAL 下官方推荐值。崩溃安全，掉电可能丢失最后几个事务。对本项目可接受——磁盘文件是事实源，台账可由下一次扫描对账重建；丢失的 CREATE/CHANGE 会在下一轮全量/增量重新生成。
- `PRAGMA cache_size = -20000`（约 20 MB）、`PRAGMA temp_store = MEMORY`。
- 全量扫描结束后可执行一次 `PRAGMA optimize`（可选）。

验收：启动后 `PRAGMA synchronous` 返回 1；单元测试库不受影响。

### 阶段 2：扫描写入分块事务（核心）

改动点：

- `sync/local.rs`：`full_scan` 的目录循环、`enqueue_scanned`。
- `db/sync_log.rs`：新增按块执行的写函数，或在调用侧组合 `TransactionTrait`。

要点：

- 每扫描完一个目录，把该目录的 `insert_res_file` / `set_res_scan_one` / `set_res_meta` 放进同一事务提交；单目录过大时按 200~500 条再切块。
- `enqueue_scanned` 的 `insert_log_file` + `set_res_scan_one` 同样按块提交。
- `SQLITE_BUSY` 做 1~2 次短退避重试（短事务重试成本低）。
- 失败即中止并执行 3.5 的恢复逻辑。
- 事务内不调用文件系统与网络。

验收：

- 10 万文件目录一次全量扫描语句数与 fsync 次数显著下降（以 `NAS_LOG_SQL=1` 的语句日志计数对照）。
- 多目录同时全量扫描，无 `SQLITE_BUSY` 失败。
- 现有 `cargo test --lib` 扫描相关测试全部通过。

### 阶段 3：目录级批量查询子项

改动点：`sync/local.rs:324-397`，可复用 `db/sync_log.rs` 现有查询模式。

- 每个目录读取一次子项：`SELECT ... WHERE folder_id=? AND dir_id=? AND is_delete=0`，构建 `HashMap<(file_type, name), Model>`。
- 用内存比对替代逐条 `find_res_child`，SELECT 数量从 N+M 降到目录数。
- 索引 `(folder_id, dir_id, name)` 直接命中。

风险：内存占用与单目录文件数成正比；超大单目录（数十万文件）需要评估是否分页读取。可先只在单个目录内构建，不叠加整库缓存。

### 阶段 4：跳过未变化行的写入

改动点：`sync/local.rs` 的 `full_scan` 主流程与 `db/sync_log.rs` 的批量状态更新。

思路：

1. 扫描开始时一次性载入本目录台账的轻量字段（`id / dir_id / path / size / modify_time`），或按目录分批载入；
2. 扫描过程中只在内存里比对，不逐条写库；
3. 结束后：
   - 「台账有、磁盘没有」→ 分块 `UPDATE ... SET scan=DELETE, update_time=? WHERE id IN (...)`；
   - 「size 或 mtime 变化」→ 分块更新（同一事务，逐条 prepared 或 `CASE` 批量）；
   - 未变化行完全不写。

需要保持的语义：

- 根记录 `dir_id=1` 不参与删除判定（`db/sync_log.rs:430` 的 `DirId.ne(NORMAL_ID)`）；
- 读取失败目录的子树标 ERROR、不判删（`sync/local.rs:278-285`、`780-788`）；
- 删除比例熔断（`sync/local.rs:226-231`、`405-420`）；
- 增量策略不下发删除（`sync/local.rs:424`、`upload.rs:68-72`）；
- `full_scan` 与 `apply_created` 的「size/mtime 未变即不改」判定一致（`sync/local.rs:385-396`、`979-985`）。

关于 `update_time`：已确认 NORMAL 行的 `update_time` 没有消费者——`clean_trash` 只读删除行（`sync/download.rs:557-580`），`clean_local_files` 只读 `scan` 与 `modify_time`（`sync/download.rs:396-422`），`list_res_by_scan` 仅对 CREATE/CHANGE/DELETE 排序。因此跳过未变化行的 `update_time` 刷新是安全的。

### 阶段 5：全量扫描合并为单次遍历

改动点：`sync/local.rs:234-457`（`full_scan`）。

现状是「台账遍历（`std::fs`）→ 建快照（再次整树遍历，`spawn_blocking`）→ `reconcile_snapshot`」，文件系统被走两遍。可以合并为：

1. `spawn_blocking` 生成一次快照（现有 `build_snapshot`）；
2. 以快照为基础，一次性与台账对账，完成新增/修改/删除；
3. 删除判定复用现有熔断与 ERROR 子树保护。

收益：文件系统遍历 2 次降为 1 次；`std::fs` 阻塞调用从 async 任务移到阻塞线程池，避免占用 tokio worker 影响 watcher 与 UI 命令。

风险：这是对扫描主流程的结构性改动，必须完整回归增量扫描、删除熔断、ERROR 恢复、重命名配对，以及 `reconcile_snapshot` 原本覆盖的「两遍之间变化」窗口。

### 阶段 6：增量与入队批量化

改动点：`sync/local.rs` 的 `apply_diff`（`769-927`）、`apply_created`（`963-1042`）、`apply_deleted`（`942-961`），以及 `media.rs` 的入队路径。

- `apply_created` / `apply_deleted` 现在是逐条 `has_pending_log` 查询 + `insert_log_file`，可改为一次性预取待处理键（已有 `pending_log_keys` 模式，`sync/local.rs:466`）后批量插入。
- 变更文件的 `set_res_meta` 与日志插入放进同一块事务。

## 5. 不建议的做法

- **一个覆盖整次扫描的大事务**：持锁时间长，跨目录并发会触发 `SQLITE_BUSY`，失败回滚范围也过大。
- **事务包住文件系统遍历或网络请求**：持锁时间不可控，回滚语义会牵连外部副作用。
- **用 `row_status` 或新增列做「扫描代次」**：需要迁移与全量语义调整，收益不如阶段 4 的差集方案直接。
- **在扫描循环内并发写数据库**：SQLite 单写者，并发只会增加锁竞争；同时 `next_id` 微秒冲突概率上升。
- **只加事务、不处理回滚残留 TODO**：会把「未扫描到」误判为「已删除」并上传删除，属于数据安全问题。

## 6. 验收与回归清单

1. `cd src-tauri; cargo test --lib` 全部通过，重点覆盖 `sync/local.rs` 的扫描/对账测试与 `sync/download.rs` 的清理测试。
2. `npm run build` 通过（扫描改动不涉及前端，但按提交前检查执行）。
3. 构造 1 万 / 10 万文件的测试目录，分别记录：
   - 全量扫描耗时；
   - `NAS_LOG_SQL=1` 下的 SQL 语句数量；
   - 扫描期间其他目录的写入是否出现 `SQLITE_BUSY`。
4. 并发场景：多目录同时全量扫描 + 上传下载 + 远端轮询，观察日志无数据库锁失败。
5. 异常场景：只读目录、权限不足、目录临时卸载，验证 ERROR 标记与「不判删除」。
6. 变化场景：扫描中新建、删除、修改、重命名文件，验证下一轮增量补齐且不重复上传。
7. 失败注入：模拟某块事务失败，验证本轮不产生 DELETE 日志、scan 状态恢复为 NORMAL、快照不推进。
8. 手动扫描（`force_full`）与跨天全量扫描各执行一次，确认行为一致。

## 7. 待定决策（已于 2026-12-10 按第 10 节落地）

| 决策点 | 选项 | 倾向 |
| --- | --- | --- |
| 事务粒度 | 每目录 / 每 200~500 行 | 每目录，超大目录再切块 |
| `synchronous` | `NORMAL` / 保持 `FULL` | `NORMAL`，配合下一次扫描对账 |
| 阶段 4（零写入） | 实施 / 暂缓 | 收益最大，但需重构删除判定，建议先完成阶段 2、3 再评估 |
| 阶段 5（单次遍历） | 实施 / 暂缓 | 收益高、回归成本最高，单独排期 |
| 扫描写事务全局串行化 | 加信号量 / 不加 | 先不加；阶段 2 上线后按 `SQLITE_BUSY` 实测情况决定 |

## 8. 关键代码索引

| 主题 | 位置 |
| --- | --- |
| 全量扫描主流程 | `sync/local.rs:234-457` |
| 扫描条目比对与写库 | `sync/local.rs:291-399` |
| 判删除与删除熔断 | `sync/local.rs:405-430`、`226-231` |
| 扫描结果入队 | `sync/local.rs:459-511` |
| 末尾快照对账 | `sync/local.rs:432-450`、`518-564` |
| 增量扫描 | `sync/local.rs:567-592`、`769-927` |
| 台账批量查询 | `db/sync_log.rs:209-239`、`256-297` |
| 状态批量更新 | `db/sync_log.rs:348-418`、`421-437`、`456-496` |
| 连接与 WAL | `db/schema.rs:19-70` |
| 索引定义 | `db/schema.rs:598-604` |
| 调度与 per-folder gate | `sync/scheduler.rs:386-401`、`769-773`、`865-905` |
| 手动扫描入口 | `sync/scheduler.rs:461-573`、`commands/sync.rs:1085`、`1095` |
| id 与时间戳 | `db.rs:146-153` |
| 清理消费方 | `sync/download.rs:396-422`、`557-580` |

## 9. 附录：手动扫描与调度循环的交互

手动扫描链路：`sync_scan` → `submit_scan` → `submit_manual` → 后台 `scan_now`（`sync/scheduler.rs:461-573`）。它与调度循环抢的是**同一个 per-folder 互斥锁**，整个 tick（扫描 + 上传 + 下载）都持有该锁（`sync/scheduler.rs:769-773`）。

### 9.1 场景与结果

| 场景 | 行为 | 结果 |
| --- | --- | --- |
| 调度循环正在全量扫描，手动点击后 10 秒内拿到锁 | `scan_now` 在锁上等待（`SCAN_WAIT_SECS=10`，`sync/scheduler.rs:40-41`、`526-532`）；拿到后立即再跑一遍本地 + 远端全量 | 调度那轮扫描结束后**紧接着重复整树扫描**；手动扫描结束还会置 `force_full`（`562-569`），下一个 tick 再跑第三遍 |
| 调度循环扫描超过 10 秒 | 等待超时，返回 `MANUAL_BUSY_MSG`「该目录正在同步中，请稍后再试」（`42-43`） | 判定为「忙」而非错误，不写目录错误列（`499-507`）；前端 `run()` 的 `catch` 仍会当普通错误弹提示（`views/desktop/local/FoldersView.vue:168-186`） |
| 调度循环正在上传 / 下载 | 锁覆盖整个 tick，手动扫描同样只能等 10 秒 | 与上一行相同；界面上的「扫描中」实际是在排队 |
| 已有手动任务在跑 | `submit_manual` 用手动槽位去重（`480-486`） | 第二次点击直接返回「该目录正在执行手动任务，请稍后再试」，不入队 |
| 目录已停止 | `submit_manual` 与 `scan_now` 都不检查 `watch` / `row_status`；调度 tick 则跳过停止目录（`826-828`） | 对已停止目录点扫描**仍会执行完整全量扫描**，行为差异需确认是否有意 |
| 扫描期间点停止 | `stop` 只置取消标志，不强杀任务（`448-459`） | 当前扫描自然跑完；已排队等锁的手动扫描也不会取消，拿到锁后照常执行 |

### 9.2 不会发生的问题

- **不会并发出两条扫描**：同目录目录锁保证串行，台账写入不会互相覆盖。
- **不会数据错乱**：两轮 `full_scan` 顺序执行，第二轮重新 `reset_res_scan` 再对账，结果一致。
- **对分块事务方案无新增风险**：手动扫描与调度循环不会同时进入扫描写事务，事务仍按目录串行；跨目录并发才是需要关注的部分。

### 9.3 可改进点

1. 手动扫描拿锁失败时**不排队**，只置 `force_full = true` 并立即返回「已安排在下一次扫描」，把重复扫描合并成一次。
2. 拿锁成功后判断距上次全量扫描不足 `MIN_SCAN_SECS`（5 秒，`33`）就跳过实际扫描，同样只置 `force_full`。
3. 前端区分「排队中」与「扫描中」，并把 `MANUAL_BUSY_MSG` 用普通提示而非错误框展示。
4. 若停止目录不应允许手动扫描，在 `submit_manual` 补 `watch` / `row_status` 校验。

## 10. 实施记录（2026-12-10）

阶段 1~6 已落地，校验结果：`cargo check` 无告警、`cargo test --lib` 185 通过、`npm run build` 通过。手工回归尚未执行。

### 10.1 实际改动

| 阶段 | 改动 |
| --- | --- |
| 1 | `db/schema.rs` 通过 `map_sqlx_sqlite_opts` 在连接建立时设置 `journal_mode=WAL`、`synchronous=NORMAL`、`cache_size=-20000`、`temp_store=MEMORY`；`enable_wal` 仍保留启动校验 |
| 2 | `full_scan` 与 `apply_diff` 的写库改为每 200 条一个事务（`WRITE_CHUNK`），事务内只做 DB 写入；`enqueue_one` 泛化为 `ConnectionTrait`，新增 `enqueue_cached` 用预载的 `pending_log_keys` 去重 |
| 3 | 全量扫描改为一次性 `list_res_all` 载入台账建 `HashMap<path, Model>`，不再逐文件 `find_res_child` |
| 4 | 扫描开始时用 `normalize_res_scan`（一条语句）复位所有非 NORMAL 状态；未变化文件完全不写库 |
| 5 | `full_scan` 只在 `spawn_blocking` 中生成一次快照，删除、新增、修改、重命名全部基于该快照内存判定；移除原先的台账遍历与末尾 `reconcile_snapshot` 二次遍历 |
| 6 | `apply_created` / `apply_deleted` / `apply_rename` / 变更文件写入全部改为块事务，入队使用内存待处理键 |
| 其它 | `next_id` 增加全局单调递增兜底，避免批量写入同一微秒导致主键冲突 |

### 10.2 与原方案的差异

- 阶段 3 原计划「目录级批量查询子项」，实际改为一次载入整个目录台账。全量扫描本来就需要全量台账做删除差集，逐目录查询反而多轮往返；代价是单目录内存占用与台账行数成正比（与改动前的 `snapshot_models` / `reconcile_snapshot` 持平，未新增内存峰值）。
- 删除判定不再依赖 `TODO` 标记，因此第 3.5 节「块事务回滚残留 TODO 被误判删除」的风险在设计上消失：差集直接由快照与台账计算，事务失败只会让本轮中止，不会产生删除日志。
- `reset_res_scan`、`todo_to_delete`、`count_res_by_folder`、`reset_scan_state` 与 `scan::TODO` 已删除；`list_res_by_scan` 仅测试使用，改为 `#[cfg(test)]`。
- `reconcile_snapshot` 改为 `#[cfg(test)]`，保留其单元测试，但生产路径已不再调用（单次快照不存在「两遍之间变化」的窗口）。

### 10.3 新增测试

- `full_scan_builds_nested_ledger_once_and_skips_unchanged_writes`：验证嵌套目录的 `dir_id` 父子关系、首次生成 CREATE 日志，以及第二次扫描不刷新未变化行的 `update_time`、不重复入队。
- `full_scan_respects_incremental_delete_policy`：验证增量策略不生成删除日志、切到完整策略后下一轮补发 DELETE。

### 10.4 待办

- 按第 6 节做手工回归（重启 `npm run tauri dev`，重点验证多目录并发扫描、失败目录恢复、扫描期间文件变化、手动扫描）。

## 11. 远端扫描优化方案

> 日期：2026-12-11。与本地扫描同构的问题，外加网络全串行。

### 11.1 现状成本拆解

以 10 万文件、无变化的一轮远端全量扫描（`remote::full_scan` → `scan_subtree`）为例：

| 环节 | 现状 | 位置 |
| --- | --- | --- |
| 台账载入 | `list_res_all` 全量载入一次，但 `path_map` **只写不读**：建好后只有 `insert`，没有任何 `get`，这次载入等于白做 | `sync/remote.rs:101-104`、`354` |
| 每个条目查台账 | 仍逐条 `find_res_child`，约 10 万条 SELECT | `sync/remote.rs:281` |
| 每个已存在条目回写 | **2 条无条件 UPDATE**：`set_res_nas_id`（nas_id 没变也写）+ else 分支 `set_res_meta(NORMAL)`（size/mtime 没变也写），约 20 万条 | `sync/remote.rs:311`、`344` |
| 下载入队去重 | 每条一次 `has_pending_log` SELECT；`poll_logs` 已改为预载键，此处未跟上 | `sync/remote.rs:384` |
| 网络 | 每个目录 `fetch_dirs` 完成后才 `fetch_docs`，目录之间也串行；D 个目录至少 2D 个请求，高 RTT 下是主要耗时 | `sync/remote.rs:125-147` |

### 11.2 分阶段方案

**A. 内存比对，删除逐条 SELECT**
`path_map` 改为 `HashMap<String, Model>`，`upsert` 直接 `path_map.get(&path)` 判已存在。路径唯一，与 `find_res_child(parent_id, file_type, name)` 语义等价，同时消除「白载入」。

**B. 条件写入，未变化文件零写入**
- `set_res_nas_id` 只在 `model.nas_id != item.id` 时执行——nas_id 回填语义保留，只是不重复写相同值。
- else 分支只在 `size` 或 `modify_time` 确实不同时才 `set_res_meta`；一致不写。
- 未变化远端文件从 2 条 UPDATE 降为 0。

**C. 下载方向入队去重预载**
`enqueue_download` 改用 `pending_log_keys(folder.id, DOWNLOAD)` 预载 + 内存判重，与 `poll_logs` 对齐；上传方向（`local_newer` 分支）同样预载。

**D. 分块事务**
条目先进入缓冲区，满 200 条（`WRITE_CHUNK`）在事务里 flush：事务内只做 `upsert` 写库与入队，网络请求在事务外。`upsert` / `enqueue_download` 泛化为 `ConnectionTrait`，`set_res_nas_id` 同步泛化。事务失败仅本轮中止，不产生删除日志（远端扫描本就不做删除判定）。

**E. 网络并发**
- 同一目录的 `fetch_dirs` / `fetch_docs` 用 `tokio::try_join!` 并发，两者无依赖。
- 目录级有限并发：每轮从 stack 取至多 4 个目录（`FETCH_BATCH`），用 `JoinSet` 并发拉取，随后串行 upsert。stack 模式保证父目录已 upsert、`parent.id` 已知；`visited` 去重不变；任一目录失败即中止本轮。
- DB 写入保持串行（path_map 无需锁），只有网络并发。

**F. 依赖服务端的协议层优化（不在本次范围）**
更大的 `PAGE_LIMIT`（1000 → 5000）、递归列举接口或目录版本号（未变化子树整棵跳过）。没有这类协议，每轮全量必须逐目录列举，这是客户端优化的天花板。

### 11.3 必须保持的语义

- nas_id 回填：`model.nas_id = item.id` 的回填与条件写库都不能省。
- `local_newer` 且允许上传时生成上传 CHANGE 日志；`remote_newer` 时 `set_res_meta(DOWNLOAD)` + 下载入队。
- `enqueue_download` 的键：`nas_id > 0` 用 nas_id，否则用本地 `model.id`。
- `.nas` 条目忽略、`filter.is_accept` 过滤、空名条目跳过（这些检查统一收进 `upsert`，外层不再重复）。
- 目录处理顺序可因并发改变，但 upsert 之间无依赖，visited 去重保证不重复扫描。

### 11.4 验收

- `cargo check` 无告警、`cargo test --lib` 通过（含新增 upsert 条件写入测试）。
- 未变化条目：二次扫描不刷新 `update_time`、不重复产生下载日志。
- nas_id 从 0 回填、remote_newer 生成下载 CHANGE、local_newer 生成上传 CHANGE 各有覆盖。
- 手工回归：大目录首次远端扫描（并发拉取可见提速）、二次扫描无明显写入、断网时本轮中止且不推进状态。

## 12. 远端扫描实施记录（2026-12-11）

A~E 已落地，校验结果：`cargo check` 无告警、`cargo test --lib` 188 通过、`npm run build` 通过。手工回归尚未执行。

### 12.1 实际改动

| 阶段 | 改动 |
| --- | --- |
| A | `scan_subtree` 的 `path_map` 改为 `HashMap<String, Model>`，`upsert` 直接 `path_map.get(&path)` 内存比对，删除逐条 `find_res_child`（该函数仅剩测试使用，标 `#[cfg(test)]`） |
| B | `set_res_nas_id` 只在 `model.nas_id != item.id` 时执行；else 分支只在 `size` / `modify_time` 不同时才 `set_res_meta`，完全一致不写库 |
| C | 新增 `PendingSets { upload, download }`，两个方向各预载一次 `pending_log_keys`；`enqueue_download` 与 `local_newer` 上传入队都改为内存判重 |
| D | 条目先入缓冲区，满 200 条（`WRITE_CHUNK`）由 `flush_buffer` 在事务里写入；`upsert` / `enqueue_download` / `set_res_nas_id` 泛化为 `ConnectionTrait`；网络请求在事务外 |
| E | `fetch_batch`：同一目录 dirs/docs 用 `tokio::try_join!` 并发，每轮至多 4 个目录（`FETCH_BATCH`）用 `JoinSet` 并发拉取，随后串行 upsert；DB 写入保持串行 |

### 12.2 与方案的差异

- 条目过滤（空名、`.nas`、filter）统一收进 `upsert`，外层不再重复检查，与方案 11.3 一致。
- 目录处理顺序随并发完成顺序变化，upsert 之间无依赖，`visited` 去重不变；任一目录拉取失败即中止本轮，与串行版错误语义一致。

### 12.3 新增测试

- `upsert_leaves_unchanged_row_untouched`：未变化条目不刷新 `update_time`、不产生任何上传/下载日志。
- `upsert_backfills_nas_id_only_when_changed`：nas_id 从 0 回填后，再次 upsert 不再写库。
- `upsert_enqueues_change_for_newer_side`：remote_newer 标 DOWNLOAD 并生成下载 CHANGE，local_newer 生成上传 CHANGE。

### 12.4 待办

- 手工回归：大目录首次远端全量扫描（观察并发拉取与耗时）、二次扫描（应无重复写入与日志）、断网/服务端异常时本轮中止、与本地扫描叠加的多目录并发。

### 12.5 补充：分页边界与缓冲内存

- `fetch_dirs` / `fetch_docs` 达到 `MAX_PAGES`（1000 页）截断时改为 `logger::warn`，输出已拉取条数与 `dir_id`，不再静默漏扫。
- 写入缓冲由 `(Model, SyncEntry, ...)` 改为 `(parent_id, parent_path, SyncEntry, ...)`，`upsert` / `item_path` 改为接收 `parent_id` 与 `parent_path`。单目录十万文件时不再逐条深拷贝父记录（约 20 个字段），每条只保留一个路径字符串。
- 分页语义不变：同一目录的页仍严格串行，并发只发生在目录之间以及同目录的 dirs/docs 两个请求。
