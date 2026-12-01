# P4 同步引擎验收清单

## 数据与协议

- [x] `nas_res_file` 实体字段与旧版 `NasResFileDao` 一致（含 `folder_id`、`nas_id`、`scan`、`handle`、`is_conflict`）。
- [x] `setup_schema` 创建 `nas_res_file`，缺列旧表会 DROP 重建。
- [x] 日志队列语义为 `dir=1 上传 / dir=2 下载`、`handle != 30`、按 id 升序、批量 20。
- [x] 失败重试 3 次：未达上限回 `handle=10`，达上限置 `handle=30`。
- [x] `retry_sync_logs` 重置为 `handle=10`。
- [x] 同步协议 API 覆盖 `LatestLogId`、`Log`、`Dir`、`Doc`、`File`、`Hash`。
- [x] 文件传输 API 覆盖 `Check`、`Chunk`、`Merge`、`File`、`Info`、`Df`（含 `Range`）。

## 本地扫描与监听

- [x] 虚拟/本地路径互转、`.nas/tmp` / `.nas/backup` / `.nas/trash` 初始化；副本按 `nas_id` / `log_id` 命名，逻辑删除走 `s_delete` / `is_delete` 标记，清理按 `update_time` 判过期。
- [x] 包含/排除规则、分类、后缀、系统文件判定生效。
- [x] `min_size` / `max_size` 按设计意图实际排除（用户已确认）。
- [x] 全量扫描以 `size + modify_time` 为基线生成 `Create/Change/Normal/Download/Delete`。
- [x] 增量扫描不提交删除任务。
- [x] 本地监听以「内存快照 + 每秒轮询」实现，支持重命名/移动识别。

## 上传与下载

- [x] 上传计算 SHA-256，小文件走 `/NasFile/File`，大文件分片 + 断点跳过 + 合并。
- [x] 下载支持同 hash 本地复制、`Range` 分片并发、合并与修改时间恢复。
- [x] 上传/下载成功后回写 `nas_res_file` 与 `nas_log_file`。

## 远端同步与冲突

- [x] 远端全量扫描分页拉取目录/文档并合并本地记录。
- [x] 增量日志跳过自身 `folder_id`，维护 `log_id` 游标。
- [x] 冲突策略 1-4 与删除策略 1-3 已实现。
- [x] `Create/Change/Rename/Move/Copy/Delete` 落地到本地。

## 调度与界面

- [x] 每目录 1 秒 tick，支持实时/每隔/每到/人工；跨天执行全量扫描。
- [x] 同目录同一时刻只有一个任务，停止时取消后台循环。
- [x] 目录异常写入 `error_code` / `error_message`。
- [x] `sync_status` / `sync_start` / `sync_stop` / `sync_scan` 已注册并在前端封装。
- [x] `SyncView.vue` 展示状态、待处理数、错误，支持启动/停止/立即扫描与 5 秒轮询。

## 构建与回归

- [x] `cargo build` 通过。
- [x] `cargo test --lib` 通过（14 个用例：过滤 2、路径 7、冲突 5）。
- [x] `npm run build` 通过。
- [x] 应用可启动，`nas_res_file` 表创建成功。
- [x] 未修改 `Nas.Wpf` / `Nas.Net` 原工程。
- [ ] 双端一致性用例 1-8 需连接可达 NAS 服务与已绑定终端后执行（见 `tasks.md` 任务 19）。
