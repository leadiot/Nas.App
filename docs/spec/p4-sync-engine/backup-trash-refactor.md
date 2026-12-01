# 副本目录与逻辑删除重构实施清单

> 状态：**已实施（2026-12-02）**，源码、单测与文档均已落地；未覆盖项见第 6 节末尾。
> 定稿基准：`row_status` 仅表示当前记录是否有效；进回收站改 `s_delete` / `is_delete`，`row_status` 保持 `ENABLED(1)` 不动。
> 回收站清理基准：**移入回收站不改文件修改时间；清理以 `nas_res_file.update_time`（删除发生时刻，毫秒）为依据；查不到台账记录的副本直接删除**。
> 关联：`spec.md` 6.5（增量日志资源 id 契约）、6.8（删除策略）、`checklist.md`、`.workbuddy/memory/2026-12-01.md`（讨论过程与结论）。
> 关联：第 6 节记录评审缺陷的原始分析与落地对照。**本节编号带组前缀（A-1 等），与第 3 节实施项 A1/B1 无关**。

## 1. 最终设计

### 1.1 目录形态

**术语约定**：本文件统一以 `nas_id` 指「服务端全局唯一资源 id」。同一个值在两处字段名不同——`nas_log_file.res_id`（写入侧，服务端保证恒为资源 id，不回退到日志 `id`）与 `nas_res_file.nas_id`（清理侧台账），二者同源同值。因此容器目录键、清理解析、台账查询、索引一律按 `nas_id` 表述；文中出现 `res_id` 时仅指代码字段名，不代表另一个 id。

另有 `log_id` = `nas_log_file.id`，与 `nas_id` 是**两个不同概念**：前者标识一次日志（一个版本），后者标识资源。`log.id = db::next_id() = Utc::now().timestamp_micros()`（`db.rs:28-30`、`sync_log.rs:582`），是微秒时间戳而非自增序号，同时是 **backup 的过期基准**（见 1.3）。

容器键统一取 `nas_id`；backup 的版本条目键取 `log_id`。

| 目录 | 用途 | 形态 | 原文件名 |
| --- | --- | --- | --- |
| `.nas/backup/{nas_id}/{log_id}` | 覆盖前备份，纯内部数据 | 容器聚合资源，条目以日志 id 命名；目录版本为 `{log_id}/` | 不保留（从 DB 查） |
| `.nas/trash/{nas_id}{ext}` | 逻辑删除的文件副本 | 平铺 | 不保留（从 DB 查） |
| `.nas/trash/{nas_id}/` | 逻辑删除的目录副本 | 平铺（目录本身必须是目录） | 不保留 |

- backup 用 `{nas_id}` 作容器保证资源唯一；容器内每个版本以 `nas_log_file.id` 命名，天然唯一、可排序、自带创建时间。
- `log.id` 是**日志创建时刻**而非副本产生时刻（日志可能在退避 / STALE / 跨天队列里等待后才 stash），因此按它算的保底窗口会略短于 30 天（已接受）。
- 同一日志失败重试时 id 不变（`failure_log_file` 按 id 更新、`claimable` 重新领取同一条），多次 stash 用避让名 `{log_id}-1` 区分，不覆盖前一次备份。
- DIR 的 `Rename/Move` 也会 stash，目录副本落 `{nas_id}/{log_id}/`。
- trash 不需要版本（`move_path` 后 target 消失，重试时 `target.exists()` 为 false），因此不套容器。
- 移入 trash / backup 一律走 `move_path`（`tokio::fs::rename`，`download.rs:581`），**天然保留原文件与目录的修改时间，不刷新、不写 `.stashed`**。
- `BACKUP_RETAIN_DAYS` / `TRASH_RETAIN_DAYS` 保持两个独立常量（当前均 30 天）。

### 1.2 字段语义（本文件基准）

| 字段 | 含义 | 进回收站时 |
| --- | --- | --- |
| `p_delete` | 上级被逻辑删除 | 子记录设 1 |
| `s_delete` | 自身被删除 | 被删目标设 1 |
| `is_delete` | `p_delete \|\| s_delete`，表示当前记录是否被删除，**供查询用** | 恒为 1 |
| `row_status` | 仅表示当前记录是否有效（`ENABLED=1` / `DISABLED=2` / `DELETED=-1`） | **不改，保持 `ENABLED`** |
| `update_time` | 记录最后更新时间，**毫秒**（`db::now_millis()`） | 由标记删除写为 `now_millis()`，即**删除发生时刻**；是回收站清理的唯一时间依据 |
| `modify_time` | 文件最后修改时间，**毫秒** | **不修改、不参与清理** |

**不得**用 `row_status = DELETED` 作为回收站标记。当前 12 处常规查询只过滤 `RowStatus.ne(DELETED)`，其中仅 `find_res_by_hash:236`、`list_res_by_scan:276` 过滤了 `IsDelete.eq(0)`；若 `row_status` 不动且不补齐过滤，已删记录仍会被 `find_res_by_path` 等命中，进而被 `set_res_meta` / `set_res_hash` / `set_res_nas_id` / `set_res_parent` 刷新 `update_time`（`sync_log.rs:471/487/503/525`）→ **台账时间被续期，副本永不过期**。因此 A3 不是优化项，而是本方案成立的前提。

`set_res_deleted`（`sync_log.rs:533-548`）现有实现已写 `update_time: Set(now_millis())` 且不动 `modify_time`，符合基准，改造时勿删该行。注意 `nas_log_file.update_time` 被 P0 复用为「下次可领取时间」（`sync_log.rs:794`），是另一张表，与此处无关。

### 1.3 清理链路

触发：`scheduler.rs:615-616` 跨天全量扫描时调用一次。两条链路彼此独立，**均不查文件系统 mtime、不调用 `refresh_mtime`、不写 `.stashed`**。

**backup（按版本独立过期，不查 DB）**

1. `clean_backup` 遍历 `.nas/backup/` 顶层每个目录（视为 `{nas_id}` 容器，**不对容器本身判过期**）。
2. 对容器内每个版本条目解析名字 `{log_id}[-N]`：取 `-` 前的纯数字 `log_id`（微秒时间戳）→ `version_ms = log_id / 1000` → `now_millis() - version_ms > BACKUP_RETAIN_DAYS * 86400 * 1000` 则删该条目。**每个版本用自己的时间独立判定**，旧版本先过期、新版本保留。
3. 解析失败（异常名、旧格式 `{log_id}/原名` 内的条目）→ 直接删除并记 warn（保底窗口为 0；C-3 已排除兼容处理）。
4. 容器内条目全部删除后，删除空的 `{nas_id}` 容器；删除失败留待下次清理重试，不影响其它容器。

**trash（查台账，查不到即删）**

5. `clean_trash` 扫 `.nas/trash/` 顶层条目，解析名字前缀取 `nas_id`（允许 `-N` 避让后缀）。
6. **主路径**：按 `nas_id` 查「已删除台账」（`is_delete=1 AND s_delete=1`，多条按 `update_time` 降序取最新）→ 读 `update_time`（**毫秒**，即删除发生时刻）→ `now_millis() - update_time > TRASH_RETAIN_DAYS * 86400 * 1000` 则删副本。**保底窗口从删除发生时刻起算 30 天**，与文件多久没被修改无关。
7. **无记录**：查不到台账（旧格式副本、异常副本、历史 `nas_id=0` 目录记录、用户手工清库）→ **直接删除**该条目并记 warn，保底窗口为 0；不查 mtime、不做新旧格式区分。
8. 同一次跨天清理调用 `purge_deleted_res`：按 `is_delete=1 && update_time < cutoff_ms` 物理删行，清掉目录级联产生的 `p_delete=1` 子行。cutoff 与第 6 步同源同单位。
9. 顺序约束：**先删副本文件成功，再删 DB 行**（反之会留孤儿行；中间崩溃时下次清理可重试）。

## 2. 已完成项（不要再动）

- `sync/remote.rs:427`：移除 `item.res_id > 0 ? item.res_id : item.id` 兜底，改为 `let remote_id = item.res_id;`；保留 `<=0` 的 `continue` 作异常值防御并补 `cursor = cursor.max(item.id)`（原分支不推进游标会卡死增量扫描）。此处 `res_id` 为服务端字段名，其值即 `nas_id`。
- `spec.md` 6.5：补「服务端保证日志 `res_id`（即 `nas_id`）恒为资源 id，客户端不回退到日志 `id`」契约。
- 验证：`cargo check` 通过（12 个既有告警，无新增）、`cargo test --lib` 140/140 通过。

## 3. 实施清单

### A. 数据层 `db/sync_log.rs`、`db/schema.rs`

- [x] **A1** 改造 `set_res_deleted`（`:533`）：按语义计算 `is_delete = p_delete || s_delete`。`deleted=true` 设 `s_delete=1, is_delete=1`；`deleted=false` 设 `s_delete=0` 且 `is_delete` 保留为当前 `p_delete`（需先读记录）。保留 `scan` 重置与 **`update_time: Set(now_millis())`**（现成实现，勿删）；**不设 `row_status`、不动 `modify_time`**。恢复分支当前无调用点，见 6-B-2。
- [x] **A2** 新增 `set_res_parent_deleted(conn, id)`：`p_delete=1, is_delete=1, update_time=now_millis()`；不覆盖已有的 `s_delete`。
- [x] **A3【方案前提】** 常规查询补 `IsDelete.eq(0)`：`get_root_res:145`、`find_res_child:209`、`find_res_by_path:222`、`list_res_children:252`、`list_res_all:263`、目录前缀批量更新 `:373`、`reset_res_scan:397`、`todo_to_delete:415`、`count_res_by_folder:429`、`reset_scan_state:452`。`find_res_by_hash:236`、`list_res_by_scan:276` 已有，勿重复。
  - 验收：`find_res_by_path` 不再命中 `is_delete=1` 记录 → `upsert_doc:630` 走 insert 分支；**已删记录的 `update_time` 不再被任何更新路径续期**（本方案成立的关键）；`count_res_by_folder` 分母只算活跃记录。
- [x] **A4** 新增 `find_deleted_res_by_nas_id(conn, nas_id)`：过滤 `IsDelete.eq(1) AND SDelete.eq(1)`，按 `update_time` 降序取第一条，返回 **`update_time`**；**不按 `row_status` 过滤**以兼容历史数据。返回 `modify_time` 的旧设计已废弃。
- [x] **A5** 新增 `purge_deleted_res(conn, cutoff_ms)`：`delete_many` 按 `IsDelete.eq(1) AND UpdateTime.lt(cutoff_ms)`；**基准必须与 A4 / 1.3 第 6 步一致，不可用 `ModifyTime`**。
- [x] **A6** `schema.rs`（索引列表 `:544-548` 附近）补 `CREATE INDEX IF NOT EXISTS IDX_nas_res_file_nas_id ON nas_res_file (nas_id)`；现有仅 4 个 `folder_*` 索引，无需唯一约束。批量清理的 N+1 查询优化见 6-D-1。

### B. 逻辑删除 `sync/download.rs`、`sync/upload.rs`

- [x] **B1** `delete_doc:443-445`：`delete_res` → `set_res_deleted(conn, model.id, true)`；**先标记再 move**（把 DB 标记移到文件移动之前）。物理删行会让第 7 步「查不到即删」立即清掉刚生成的副本，是绝对禁止项。**move 失败回滚与「无台账副本」见 6-A-1，实施前必须一起解决。**
- [x] **B2** `delete_dir:484-487`：目录自身 `set_res_deleted(..., true)`；`path` 前缀下子记录改用 `set_res_parent_deleted`（`p_delete=1`），不再全部物理删；同样先标记再 move。
  - **回填 `nas_id`**：标记目录记录时顺带 `set_res_nas_id(conn, model.id, log.res_id)`。目录资源由 `upsert_dir:612` 插入 `nas_id=0`，`set_res_nas_id` 原本只给 doc 调；不回填则清理按 `nas_id` 查不到 → 目录副本按第 7 步立即删除，且多个目录都叫 `trash/0/` 会撞键。回填后目录副本同样享有 30 天保底窗口。**须写死与 `set_res_deleted` 的先后顺序（两者都会刷新 `update_time`）。**
- [x] **B3** `upload.rs:131` / `:160` **保持不变**：上传方向删除不产生 `.nas` 副本，仍走 `delete_res` 物理删行；一起改会留下无副本对应的已删行造成 DB 堆积。
- [x] **B4** 在 B1/B2 写注释固化顺序：先写 DB 标记（冻结 `update_time`）再 move 文件；反之崩溃会留「副本已生成但记录仍活跃、`update_time` 被后续同步续期」→ 副本常驻。**该后果在「查不到即删」下已变化，见 6-B-1。**

### C. 副本键与形态 `sync/download.rs`

- [x] **C1** `stash_before_overwrite`（`:497`）容器名 `log.id` → `log.res_id`（即 `nas_id`），条目名改用 `log.id`：文件落 `.nas/backup/{nas_id}/{log_id}`，目录落 `.nas/backup/{nas_id}/{log_id}/`；不再保留原文件名。`unique_path` 在容器层对条目名避让，生成 `{log_id}-1`。
- [x] **C2** `delete_doc` / `delete_dir` 的 trash 路径由 `{log_id}/原名` 改平铺：文件 `{nas_id}{ext}`、目录 `{nas_id}/`；不再保留原文件名。
- [x] **C3【未收敛】** `unique_path`（`:542`）避让分两处：backup 条目名 `{log_id}` → `{log_id}-1`（纯数字 + 后缀，解析时容忍 `-N`）；trash 平铺文件把序号移到扩展名前（`{stem}-{N}{ext}`），避免 `123.txt-1` 无法解析键，或按「同一 `nas_id` 只删一次」禁用避让。**二选一尚未定死，且未处理 `move_path:570-579` 的覆盖兜底，见 6-A-3。**
- [x] **C4** 键解析：backup 顶层取 `{nas_id}` 容器名（不参与时间判定）、容器内条目取 `{log_id}`（微秒时间戳，容忍 `-N`）；trash 顶层取 `{nas_id}` 供查表。解析失败按 1.3 第 3 / 7 步处理。**顶层容器绝不参与时间解析，见 6-C-2。**

### D. 清理 `sync/download.rs`、`sync/scheduler.rs`

- [x] **D1** 仅 `clean_trash(root)`（`:352`）增加 `conn: &DatabaseConnection`；`clean_backup(root)`（`:357`）**不接 DB**。`scheduler.rs:615-616` 只给 `clean_trash` 传 `&self.inner.db`。
- [x] **D2** `clean_expired`（`:362`）拆成两条：`clean_trash` 走「按 `nas_id` 查台账读 `update_time`（毫秒）判过期；查不到直接删」；`clean_backup` 走「遍历容器内版本条目，按 `log_id / 1000` 毫秒独立判过期 → 解析失败直接删 → 条目清空后删空容器」。**不再有文件系统 mtime（秒）兜底分支**。实现时补 `version_ms > now_millis()` 的 sanity check，见 6-C-1。
- [x] **D3** 跨天清理同批调用 `purge_deleted_res`（A5），cutoff 用 `UpdateTime.lt` 且与 `TRASH_RETAIN_DAYS` 一致；先删副本再删 DB 行。**触发条件、失败重试与 folder 删除出口见 6-A-2。**
- [x] **D4【整段删除】** 删除 `refresh_mtime`（`:527`）函数、`:436` / `:475` / `:517` 三处调用、`.stashed` 标记写入，以及 `download.rs:802` 的 `refresh_mtime_preserves_content` 单测。移入 trash / backup 后文件与目录的修改时间**保持不变**（`rename` 天然保留），清理不再依赖它。
- [x] **D5** 保留 `BACKUP_RETAIN_DAYS` / `TRASH_RETAIN_DAYS` 独立常量与 `clean_backup` / `clean_trash` 两个入口。

### E. 文档与测试

- [x] **E1** 同步文档：`AGENTS.md:91` 目录约定、`spec.md:244`（改为 `.nas/backup/{nas_id}/{log_id}`、`.nas/trash/{nas_id}{ext}`、「记录 `s_delete/is_delete`」与「清理以 `nas_res_file.update_time` 为依据、查不到台账直接删」）、`spec.md:283` 分片/临时目录段、`checklist.md:15`、本文件状态。
- [x] **E2** 单测补齐：
  - stash 落 `.nas/backup/{nas_id}/{log_id}`；同一日志重试产生 `{log_id}-1` 且不覆盖前一次备份；`delete_doc` 落 `.nas/trash/{nas_id}{ext}`；
  - `set_res_deleted` 写入 `update_time = now_millis()` 且**不改 `modify_time`**；在 `p_delete=1` 时恢复仍保持 `is_delete=1`；`set_res_parent_deleted` 不覆盖 `s_delete`；
  - `find_res_by_path` 不命中 `is_delete=1` 记录；同名文件重新同步产生新行且旧行 **`update_time` 冻结**（不被 `set_res_meta` 续期）；
  - `clean_backup` 按每个版本条目的 `log_id` 时间独立判定（旧版本过期被删、未过期版本保留）、解析失败条目直接删除、条目清空后删除空容器、**不需要 DB**；
  - `clean_trash` 主路径按 `update_time`（毫秒）判定；**查不到台账记录直接删**、不读 mtime；两目录清理互不影响；
  - `purge_deleted_res` 按 `update_time` 清掉目录级联的 `p_delete=1` 子行；
  - 移入 trash / backup 后原文件与目录的 **mtime 与内容均不变**，且不产生 `.stashed`；删除 `refresh_mtime` 相关旧断言；
  - 目录逻辑删除回填 `nas_id` 后，清理能按 `nas_id` 命中台账并保留 30 天。
  - **6-A-1**：`move_path` 失败时标记被回滚（或记录保持可重试），文件不被 `IsDelete.eq(0)` 过滤成幽灵文件；`target` 存在但 `find_res_by_path` 查不到台账时不产生「查不到即删」的裸副本；
  - **6-A-2**：全量扫描失败后当日仍可重试清理；删除 folder 配置时该 root 的 `.nas` 被清理；
  - **6-A-3**：同一 `nas_id` 连续删除两次，第一份副本不被覆盖，且两副本各自有可解析的键；
  - **6-C-1**：`version_ms > now_millis()`（系统时间前跳 / 回拨）时跳过本轮删除，不误删未过期副本；
  - **6-C-2**：顶层 `{nas_id}` 容器名（小整数）**绝不参与时间解析**，不会被判为 1970 年而整容器删除；
  - **6-C-3 / 6-D-3**：日志 `log_id` 早于保留期上限时备份立即过期（窗口为负）的边界；全链路集成测试「标记 → move → 跨天清理 → `purge_deleted_res`」。
- [x] **E3** 验证命令（D 盘空间不足，Rust 用 C 盘临时 target）：
  ```
  CARGO_TARGET_DIR=/c/temp/nas-target cargo check --manifest-path src-tauri/Cargo.toml
  CARGO_TARGET_DIR=/c/temp/nas-target cargo test --lib --manifest-path src-tauri/Cargo.toml
  npm run build
  ```

## 4. 边界与已知后果

| 项 | 处理 |
| --- | --- |
| `nas_id <= 0` | 写入侧 `log.res_id`（源自 `SyncEntry.res_id`，带 `#[serde(default)]`）缺字段时反序列化为 0；`remote.rs:428` 已跳过并推进游标。副本生成处再加 `log.res_id <= 0` 保护（不生成副本或走兜底），避免多文件撞键。 |
| 目录资源 `nas_id=0` | `upsert_dir:612` 插 0、`set_res_nas_id` 仅 doc 调用 → 由 **B2 在标记删除时回填 `log.res_id`** 解决，目录副本可按台账保留 30 天。回填前已落盘的历史目录副本（键为 0 或旧 log_id 格式）按第 7 步「查不到即删」自动清除。backup 不查表，不受影响。 |
| `update_time` 语义 | 记录最后更新时间（毫秒）；逻辑删除 / 级联标记时写为 `now_millis()`，即**删除发生时刻**。是 trash 清理与 `purge_deleted_res` 的唯一时间依据。依赖 **A3 过滤**冻结：不补齐则被活跃同步续期，方案失效。同一 `nas_id` 多条已删行按 `update_time` 取最新，以最后一次删除为准。 |
| `modify_time` 语义 | 文件最后修改时间（毫秒），**删除操作不修改、清理不使用**。旧设计按它判过期会让久未修改文件的副本当天过期，该后果随本轮调整一并消除。 |
| 无台账副本 | 查不到 `is_delete=1 AND s_delete=1` 记录即**直接删除**：旧格式 `{log_id}/原名`、异常副本、孤儿副本、历史 `nas_id=0` 目录副本均自动清除，保底窗口 0；C-3 明确不迁移、不加前缀、不做格式识别。**注意：这条也会误伤 6-A-1 描述的常规路径副本。** |
| 时间单位 | 两套并存、各自独立计算 cutoff：backup `log_id` 微秒→毫秒、trash `update_time` 毫秒；**无文件系统秒级分支**。禁止与 `now_millis()` 混用秒值。 |
| 系统时间跳变 | 全链路时间基准都是系统墙钟（`next_id()` = `timestamp_micros()`、`now_millis()` = `timestamp_millis()`），**无单调时钟与回拨检测**：时间前跳会让未过期副本立即被删、回拨会让副本永不过期且 `next_id()` 可能主键冲突 / 倒退。见 6-C-1。 |
| backup 活跃文件 | backup 不查 DB、不依赖 mtime，按各版本 `log_id` 时间独立过期 → 活跃文件的历史版本同样在保留期后清掉，**不再无限常驻**，且不受 `set_res_meta` 续期影响。 |
| backup 版本清理 | 每个版本按自身 `log_id`（微秒时间戳）独立判过期，与容器内其它版本无关；`log_id` 可排序，将来可直接做「保留最近 N 版」。 |
| `log.id` 时间性 | 微秒时间戳 = 日志创建时刻，是 **backup 的过期基准**（`db.rs:28-30`、`sync_log.rs:582`）；除以 1000 得毫秒后与 `now_millis()` 比较。退避 / STALE / 跨天等待会让保底窗口略短于 30 天（已接受）；**日志积压超过 30 天时窗口为负，见 6-C-3**。 |
| 同一日志重试 | `log.id` 不变（`failure_log_file` 按 id 更新、`claimable` 重新领取同一条），多次 stash 生成 `{log_id}-1`；解析取 `-` 前的纯数字即可。 |
| 新旧数据兼容 | 明确不处理：不迁移、不加前缀、不做格式区分。backup 侧旧格式 `{log_id}/原名` 顶层被当作容器、内部 `原名` 条目解析失败 → 直接删除；trash 侧旧格式条目查不到台账 → 按第 7 步直接删除。两者保底窗口均为 0。 |
| 崩溃一致性 | 文件 move 与 DB 标记非事务，靠「先标记再 move」「先删副本再删行」两个顺序约束收敛。**但采纳第 7 步「查不到台账即删」后，「副本已生成但记录仍活跃 / 无台账」这一窗口的后果已从旧方案的「副本常驻」变为「副本被立即删除」，保底窗口 0**；move 失败还会留「已标记但文件仍在」的幽灵文件。二者均无缓解措施，见 6-A-1，实施前必须补失败回滚与兜底。 |
| 本地恢复 | `.nas/trash` 只是保底缓存，无本地 restore UI；`trash_restore` 是服务端回收站接口，与本地无关。 |

## 5. 状态

**已实施（2026-12-02）**：第 3 节 A/B/C/D/E 组源码、单测与文档全部落地；第 6 节 11 条评审缺陷按「落地对照」处理，未覆盖项已列明。验证：`cargo check --all-targets` 通过（12 个既有告警，无新增）、`cargo test --lib` **149/149 通过**（新增 9 项）、`npm run build` 通过。讨论过程与每轮结论见 `.workbuddy/memory/2026-12-01.md`、`.workbuddy/memory/2026-12-02.md`。

## 6. 评审缺陷（原始记录与落地对照）

> 以下表格是定稿后评审的原始记录，**不属于第 4 节已列明的已知后果**。A 组 3 条会让保底直接失效；B/C 组为一致性与鲁棒性；D 组为工程与运维项。编号带组前缀，与第 3 节实施项 A1/B1 等无关。**落地情况见本节末尾「落地对照」。**

### A. 保底失效（必修，开工前先定）

| # | 问题 | 依据 | 建议 |
| --- | --- | --- | --- |
| **A-1** | 「先标记再 move」无失败回滚；且存在「有副本、无台账」的常规路径 | `move_path`（`download.rs:564-586`）用 `rename`，Windows 下文件被预览 / 播放句柄占用或权限不足会失败 → B1 已写 `is_delete=1`、文件仍在同步目录 → A3 的 `IsDelete.eq(0)` 把它从索引抹掉 → 全量扫描当新文件重新上传，**可能把已删文件同步回云端**。另：`delete_doc:443` / `delete_dir:484` 依赖 `find_res_by_path`，文件从未索引、索引被清、路径不一致时**根本不标记**，但 `target.exists()` 为真照样生成副本 → 按第 7 步当天清除。这是常规路径，不是崩溃 | move 失败时撤销标记（`set_res_deleted(false)`）或保留 PENDING 待重试；无台账时要么不生成副本、要么写可查询的兜底台账；补 B1/B2 失败分支、注释与单测 |
| **A-2** | 清理触发过窄，且失败后当天不重试；删配置后副本永久残留 | `scheduler.rs:589-616`：`clean_*` 在 `local::full_scan` + `remote::full_scan` 都 `?` 成功之后；任一失败（网络抖动、权限、`excessive_deletes` 熔断）直接返回，而 `state.day = day`（`:611`）在清理**之前**已更新 → 当天不再重试。`startup.rs` 不跑清理（`:240` 的 `remove_dir_all` 在 `#[cfg(test)]`）。`sync_folder_delete:720-727` 只 `delete_sync_folder`，删掉 folder 后 `.nas` 再无触发点 | 启动时无条件跑一次清理；把 `state.day = day` 移到清理成功之后或允许失败当日重试；删 folder 时主动清该 root 的 `.nas` |
| **A-3** | 同一 `nas_id` 二次删除覆盖未过期副本；C3 二选一未收敛 | trash 平铺 `{nas_id}{ext}`，`move_path:570-579` 目标存在即 `remove_file` →「删 → 重建 → 再删」静默删掉第一份副本。即便启用避让，1.3 第 6 步「多条台账按 `update_time` 取最新」让两个副本共享同一判定，无法像 backup 那样让旧版本先过期，与「trash 不需要版本」的前提冲突 | C3 定死一种走法；禁用避让时必须让 `move_path` 不覆盖已存在目标；启用避让时明确多副本如何对应多条台账，并补 6-A-3 单测 |

### B. 设计内部不一致

| # | 问题 | 建议 |
| --- | --- | --- |
| **B-1** | 边界表「崩溃一致性」原写「靠两个顺序约束收敛」，那是旧 mtime 方案下「副本常驻」的后果；采纳「查不到即删」后同一窗口变成**副本被立即删除**，无缓解措施 | 已在第 4 节同步改写，指向 A-1；B4 注释同步 |
| **B-2** | A1 的 `deleted=false` 恢复分支是死代码（项目无本地 restore，边界表自己写了）；`row_status::DELETED` 永不写入，12 处 `RowStatus.ne(DELETED)` 与新增 `IsDelete.eq(0)` 语义重叠。另 PHYSICAL 删除的标记在 `if target.exists()` 之外，同样写 `is_delete=1` 却无副本，白留 30 天 DB 行 | 恢复分支简化为只实现 `deleted=true` 或注明「预留、当前无调用」；写明保留 `row_status` 过滤的理由（兼容历史数据）；明确 B 组是否跳过 PHYSICAL 分支的标记 |

### C. 鲁棒性

| # | 问题 | 建议 |
| --- | --- | --- |
| **C-1** | 全方案时间基准都是系统墙钟（`next_id()` 微秒 / `now_millis()` 毫秒），无单调时钟、无 sanity check：时间前跳 → 全部立即过期误删；回拨 → 全部永不过期，且 `next_id()` 可能主键冲突 / 倒退 | `version_ms > now_millis()` 时跳过本轮删除；记录上次清理时间检测大幅回拨；补 E2 断言 |
| **C-2** | 「顶层 `{nas_id}` 容器绝不参与时间解析」只写在 1.3 第 1 步文字里，E2 原本无断言；`nas_id` 是小整数，实现误解析会得 1970 年 → 整容器立刻删光 | E2 已补 6-C-2 断言；实现时把容器遍历与条目解析写成两个独立函数 |
| **C-3** | `log_id` 是日志创建时刻：日志积压**超过 30 天**才 stash 时，备份一落盘即在下次清理被删（窗口为负）；「同一微秒内多条日志主键冲突」清单未收录 | 边界表已补窗口为负的极端情形；`next_id()` 冲突另立待办 |

### D. 工程与运维

| # | 问题 | 建议 |
| --- | --- | --- |
| **D-1** | `clean_trash` 每个顶层条目调一次 `find_deleted_res_by_nas_id`（ORDER BY + LIMIT 1），批量删除场景瞬时 N 次 DB 查询；A6 只补索引 | 一次 `GROUP BY nas_id` 取 `MAX(update_time)` 载入 Map 后遍历 |
| **D-2** | 无磁盘配额 / 低空间提前清理；「查不到即删」静默删用户数据副本只记 warn，无清理汇总（数量 / 释放字节 / 直接删数量）、无 `.nas` 占用查看入口 | 补汇总日志与占用查询；低磁盘时提前触发清理 |
| **D-3** | E2 单测全为单元级，缺全链路集成（标记 → move → 跨天清理 → `purge_deleted_res`）、时钟回拨、move 失败回滚、二次删除、顶层容器不参与解析、删 folder 后 `.nas` 残留 | E2 已补 6 类断言；另补一条端到端集成测试 |

### 实施前检查顺序

1. 先定 **A-1**（move 失败回滚、无台账副本），否则「查不到即删」会静默丢副本、甚至把已删文件同步回云端；
2. 再定 **A-2**（启动 / 失败重试 / 删 folder 出口）与 **A-3**（C3 二选一与 `move_path` 覆盖兜底）；
3. **C-1 / C-2** 随 D2 实现时一并加 sanity check 与断言；
4. B / D 组随实施收敛。

### 落地对照（2026-12-02）

| 组 | 落地方式 |
| --- | --- |
| **A-1** | `delete_doc` / `delete_dir` 的 LOGICAL 分支先查台账，查不到时**补建一条台账记录**（`insert_res_file`，`nas_id` 用 `copy_key`），保证副本一定有可查的 `update_time`；先标记再 move，`move_path` 失败时 `set_res_deleted(false)` / `set_res_parent_deleted(false)` **回滚标记**，避免「已删记录 + 文件仍在」被重新上传。单测 `logical_delete_keeps_row_freezes_modify_time_and_can_rollback` 验证回滚后记录重新可查。 |
| **A-2** | 清理从「全量扫描成功之后」移到 `if full` 分支最前面（扫描前），用 `FolderState.clean_day` 独立记账：扫描失败当天仍会重试；`clean_trash` 读台账失败返回 `false` 让调度器下轮重试。`sync_folder_delete` 删配置后调用 `download::purge_folder_nas` 清除该 root 的 `.nas/backup` / `.nas/trash` / `.nas/tmp`。 |
| **A-3** | 采用「启用避让」：`unique_suffixed` 生成 `{nas_id}-1{ext}`，`parse_copy_key` 可解析；`move_path` 不覆盖已存在的第一份副本。单测 `unique_path_avoids_existing_entries` 验证二次删除不覆盖。 |
| **B-1 / B-2** | 第 4 节「崩溃一致性」已改写；`set_res_deleted(false)` 成为 move 失败回滚的正式路径；`row_status` 全程不动，恢复按 `is_deleted(p_delete, s_delete)` 计算。PHYSICAL 分支改为保持 `delete_res` 物理删行，不产生无副本的已删台账行。 |
| **C-1 / C-2** | `LAST_CLEAN_MILLIS` + `clock_skewed()` 检测回拨；`backup_expired` 对未来时间返回 `None` 保留该版本；`trash_decision` 对台账时间晚于 now 返回 `Keep`。`clean_backup` 只对容器内条目解析 `log_id`，单测用小整数容器名 `77` 验证不会被整容器删除。 |
| **C-3** | 边界表已补「日志积压超过 30 天时窗口为负」；`next_id()` 同一微秒主键冲突属既有问题，未改。 |
| **D-1** | `db::deleted_res_times` 一次查询载入 `HashMap<nas_id, update_time>`，清理不再 N+1；`schema.rs` 补 `IDX_nas_res_file_nas_id` 与 `IDX_nas_res_file_deleted`。 |
| **D-2 / D-3** | 两个清理函数增加汇总日志（删除项数、无台账数、异常名数、清理台账行数、异常版本数）；E2 新增 9 项单测（DB 台账、回滚、按版本清理、时钟跳变、容器不参与解析、二次删除不覆盖）。 |

**未覆盖 / 已知局限**
- 同一 `nas_id` 的多个副本共享「最新一条已删台账的 `update_time`」，旧副本不会先过期（与 backup 的逐版本独立过期不对等）。
- `delete_doc` / `delete_dir` 的端到端集成测试、扫描失败重试、删 folder 出口未写单测，靠代码审查与上述单元覆盖。
- 磁盘配额、低磁盘提前清理、`.nas` 占用查看入口未提供（需跨平台空间查询）。
- 崩溃窗口：DB 标记成功但进程在 move 前退出，会留一条 `is_delete=1` 且无副本的记录，由 `purge_deleted_res` 在保留期后清理。
