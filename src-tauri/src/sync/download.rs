use crate::api;
use crate::db::{self, nas_cfg_folder, nas_log_file, nas_res_file};
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::session::TerminalInfo;
use crate::sync::filter::Filter;
use crate::sync::local::{self, SnapEntry};
use crate::sync::model::{
    boolean, css, direction, dss, file_type, handle, kind, normalize_time, opt, row_status, scan,
    DEFAULT_VER, NORMAL_ID,
};
use crate::sync::paths;
use crate::sync::remote;
use crate::sync::transfer::{self, Transfer};
use crate::sync::watcher;
use sea_orm::{DatabaseConnection, DbErr};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, Ordering};

const TAG: &str = "下载";

/// 处理一批下载日志，返回本次成功写入磁盘的虚拟路径，供调用方回写扫描快照。
/// cutoff 有值时只处理该 id 之前的日志（手动同步的队列上限）。
pub async fn process(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    transfer: &Transfer,
    limit: u64,
    cutoff: Option<i64>,
) -> AppResult<Vec<String>> {
    let logs = match cutoff {
        Some(cutoff) => {
            db::pending_logs_upto(conn, folder.id, direction::DOWNLOAD, limit, cutoff).await?
        }
        None => db::pending_logs(conn, folder.id, direction::DOWNLOAD, limit).await?,
    };
    if !logs.is_empty() {
        logger::info(TAG, format!("待处理 {} 个下载任务", logs.len()));
    }
    let mut written: Vec<String> = Vec::new();
    for log in logs {
        if log.handle == handle::DONE {
            continue;
        }
        // `.nas` 属于客户端自身的临时、备份与回收目录，所有同步操作一律忽略。
        if is_nas_log(&log) {
            db::complete_log_file(conn, log.id, "忽略 .nas 目录").await?;
            logger::info(TAG, format!("忽略 .nas 目录：{}", log.path));
            continue;
        }
        // 删除属于纯本地操作：先执行删除，成功后再标记完成。
        // 失败要保留日志走重试，否则先标记成功会让删除失败永不重试。
        if log.opt == opt::DELETE {
            match delete_local(conn, folder, &log).await {
                Ok(()) => {
                    db::success_log_file(conn, log.id).await?;
                    logger::info(TAG, format!("删除完成：{}", log.name));
                }
                Err(error) => {
                    logger::error(TAG, format!("删除失败：{}，原因：{error}", log.name));
                    db::failure_log_file(conn, log.id, TAG, &error.to_string(), db::FailureKind::Normal).await?;
                }
            }
            continue;
        }
        logger::info(TAG, format!("开始下载：{} -> {}", log.name, log.path));
        if !db::mark_log_doing(conn, log.id).await? {
            logger::warn(TAG, format!("日志已被其他任务领取，跳过：{}", log.name));
            continue;
        }
        match apply(conn, http, info, folder, root_res, transfer, &log).await {
            Ok(()) => {
                db::success_log_file(conn, log.id).await?;
                written.push(log.path.clone());
                logger::info(TAG, format!("下载完成：{}", log.name));
            }
            Err(error) => {
                logger::error(TAG, format!("下载失败：{}，原因：{error}", log.name));
                let kind = if error.is_network() {
                    db::FailureKind::Network
                } else {
                    db::FailureKind::Normal
                };
                db::failure_log_file(conn, log.id, TAG, &error.to_string(), kind).await?;
            }
        }
    }

    Ok(written)
}

async fn apply(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    transfer: &Transfer,
    log: &nas_log_file::Model,
) -> AppResult<()> {
    let root = paths::native_root(&folder.local_path);
    let operation = if log.opt == opt::NONE {
        opt::CREATE
    } else {
        log.opt
    };
    let target = paths::to_native(&root, &log.path);
    let source = log
        .src
        .as_deref()
        .filter(|text| !text.trim().is_empty())
        .map(|text| paths::to_native(&root, text));

    // 下载、移动均属于自身写入，期间和结束后短暂忽略对应事件。
    let _target_guard = watcher::suppress(&target);
    let _source_guard = source.as_deref().map(watcher::suppress);

    if log.file_type == file_type::DIR {
        match operation {
            opt::RENAME | opt::MOVE => {
                if let Some(source) = source.filter(|path| path.exists()) {
                    // 目标已存在时 move_path 会直接删除它，覆盖前先备份。
                    stash_before_overwrite(&root, &target, log).await?;
                    move_path(&source, &target).await?;
                } else {
                    stash_before_overwrite(&root, &target, log).await?;
                    tokio::fs::create_dir_all(&target)
                        .await
                        .map_err(|e| AppError::Io(e.to_string()))?;
                }
                upsert_dir(conn, folder, root_res, &log.path).await?;
                Ok(())
            }
            _ => {
                tokio::fs::create_dir_all(&target)
                    .await
                    .map_err(|e| AppError::Io(e.to_string()))?;
                upsert_dir(conn, folder, root_res, &log.path).await?;
                // 服务端恢复目录只写顶层一条日志，子项要按远端子树补齐。
                if operation == opt::RESTORE {
                    restore_subtree(conn, http, info, folder, log).await?;
                }
                Ok(())
            }
        }
    } else {
        match operation {
            opt::RENAME | opt::MOVE => {
                if let Some(source) = source.filter(|path| path.is_file()) {
                    stash_before_overwrite(&root, &target, log).await?;
                    move_path(&source, &target).await?;
                    let old_path = log.src.as_deref().unwrap_or_default();
                    if let Some(model) = db::find_res_by_path(conn, folder.id, old_path).await? {
                        let parent_id = ensure_parent(conn, folder, root_res, &log.path).await?;
                        db::set_res_parent(conn, model.id, parent_id, &log.name, &log.path).await?;
                    } else {
                        download_doc(conn, http, info, folder, root_res, &root, transfer, log)
                            .await?;
                    }
                    Ok(())
                } else {
                    download_doc(conn, http, info, folder, root_res, &root, transfer, log).await
                }
            }
            opt::COPY => {
                if let Some(source) = source.filter(|path| path.is_file()) {
                    stash_before_overwrite(&root, &target, log).await?;
                    transfer::copy_local(&source, &target).await?;
                    upsert_doc(conn, folder, root_res, log, &target).await
                } else {
                    download_doc(conn, http, info, folder, root_res, &root, transfer, log).await
                }
            }
            _ => download_doc(conn, http, info, folder, root_res, &root, transfer, log).await,
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn download_doc(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    root: &Path,
    transfer: &Transfer,
    log: &nas_log_file::Model,
) -> AppResult<()> {
    let target = paths::to_native(root, &log.path);

    if target.exists() {
        match decide(folder.css, &target, log).await {
            Decision::KeepLocal => {
                // 本地优先：保留本地文件，不做后续下载处理。
                logger::info(TAG, format!("本地优先，保留本地文件：{}", log.path));
                return Ok(());
            }
            Decision::Skip => {
                // 修改时间与摘要都一致，本地文件已是最新，只需同步索引。
                logger::info(TAG, format!("本地文件已是最新，跳过下载：{}", log.path));
                return upsert_doc(conn, folder, root_res, log, &target).await;
            }
            Decision::KeepBoth => {
                let name = target
                    .file_name()
                    .and_then(|item| item.to_str())
                    .unwrap_or(&log.name);
                // 循环避让已存在的副本名：同一秒内多次冲突靠序号区分，避免覆盖前一个副本。
                let conflict = unique_conflict_name(&target, name);
                let conflict_path = target.with_file_name(conflict);
                let _conflict_guard = watcher::suppress(&conflict_path);
                move_path(&target, &conflict_path).await?;
            }
            Decision::Download => {
                // 被判定覆盖的本地文件先移入备份目录保底，误判时仍可找回。
                stash_before_overwrite(root, &target, log).await?;
            }
        }
    }

    // 先按日志中的 hash 查找本地已有记录，命中则直接复制，避免发起网络请求。
    let mut copied = false;
    if let Some(hash) = log.hash.as_deref().filter(|hash| !hash.is_empty()) {
        if let Some(peer) = db::find_res_by_hash(conn, folder.id, hash).await? {
            if peer.path != log.path {
                let peer_path = paths::to_native(root, &peer.path);
                if peer_path.is_file() {
                    logger::info(
                        TAG,
                        format!("本地已存在相同文件，直接复制：{} -> {}", peer.path, log.path),
                    );
                    transfer::copy_local(&peer_path, &target).await?;
                    copied = true;
                }
            }
        }
    }

    if !copied {
        let size = if log.size > 0 {
            log.size
        } else {
            api::file_size(http, info, log.res_id).await.unwrap_or(0)
        };
        // 临时文件与分片目录都在 .nas/tmp 下产生，抑制整个目录即可。
        let _temp_root_guard = watcher::suppress(&paths::temp_dir(root));
        transfer::download(
            http,
            info,
            log.res_id,
            size,
            &target,
            transfer,
            &paths::temp_dir(root),
            log.hash.as_deref(),
        )
        .await?;
    }
    transfer::restore_modified(&target, normalize_time(log.modify_time))?;
    upsert_doc(conn, folder, root_res, log, &target).await
}

/// 本地存在同名文件时，按冲突策略决定处理方式。
async fn decide(css_mode: i32, target: &Path, log: &nas_log_file::Model) -> Decision {
    match css_mode {
        // 本地优先：保留本地文件，不做后续下载处理。
        css::LOCAL_FIRST => Decision::KeepLocal,
        // 远程优先：直接下载覆盖本地文件。
        css::REMOTE_FIRST => Decision::Download,
        // 智能判断（含默认/时间优先）：按修改时间与摘要决定。
        _ => decide_smart(target, log).await,
    }
}

/// 智能判断：本地更旧则覆盖，更新时间相同则比对摘要，本地更新则冲突重命名。
async fn decide_smart(target: &Path, log: &nas_log_file::Model) -> Decision {
    let remote_time = normalize_time(log.modify_time);
    if remote_time <= 0 {
        // 增量日志不带文件修改时间，摘要不同无法判断谁更新，保留双方避免覆盖本地未同步编辑。
        return decide_by_order(TimeOrder::Same, hash_matches(target, log).await, false);
    }

    let Ok(metadata) = tokio::fs::metadata(target).await else {
        return Decision::Download;
    };
    let local_time = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);

    decide_by_order(time_order(local_time, remote_time), hash_matches(target, log).await, true)
}

/// 根据时间先后与摘要是否一致决定冲突处理，抽成纯函数便于测试策略边界。
/// `has_time` 为 false 表示增量日志没有修改时间，此时无法判断新旧，摘要不同一律保留双方。
fn decide_by_order(order: TimeOrder, hash_same: bool, has_time: bool) -> Decision {
    if !has_time {
        return if hash_same { Decision::Skip } else { Decision::KeepBoth };
    }
    match order {
        // 本地更旧：远端内容更新，直接覆盖。
        TimeOrder::Older => Decision::Download,
        // 本地更新：冲突重命名后再覆盖。
        TimeOrder::Newer => Decision::KeepBoth,
        // 时间相同：摘要一致则跳过；摘要不同说明两端内容分叉，保留双方而非静默覆盖。
        TimeOrder::Same => {
            if hash_same { Decision::Skip } else { Decision::KeepBoth }
        }
    }
}

/// 本地文件摘要是否与日志一致。
async fn hash_matches(target: &Path, log: &nas_log_file::Model) -> bool {
    let Some(remote_hash) = log.hash.as_deref().filter(|hash| !hash.is_empty()) else {
        return false;
    };
    match transfer::sha256_file(target).await {
        Ok(local_hash) => local_hash.eq_ignore_ascii_case(remote_hash),
        Err(_) => false,
    }
}

/// 索引中的修改时间：远端缺失（增量日志为 0）时取文件实际修改时间。
fn effective_modify_time(log: &nas_log_file::Model, target: &Path) -> i64 {
    let remote_time = normalize_time(log.modify_time);
    if remote_time > 0 {
        return remote_time;
    }
    std::fs::metadata(target)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[derive(Debug, PartialEq, Eq)]
enum TimeOrder {
    Older,
    Same,
    Newer,
}

fn time_order(local_time: i64, remote_time: i64) -> TimeOrder {
    if local_time < remote_time {
        TimeOrder::Older
    } else if local_time == remote_time {
        TimeOrder::Same
    } else {
        TimeOrder::Newer
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    /// 覆盖本地文件。
    Download,
    /// 冲突重命名本地文件后再下载。
    KeepBoth,
    /// 摘要一致，无需下载，仅同步索引。
    Skip,
    /// 本地优先，保留本地文件且不做后续处理。
    KeepLocal,
}

const DAY_MILLIS: i64 = 86_400_000;

/// 上次成功清理时的系统时间（毫秒），用于检测时钟大幅回拨。
static LAST_CLEAN_MILLIS: AtomicI64 = AtomicI64::new(0);

/// 系统时间大幅回拨时跳过本轮清理，避免误判过期。
fn clock_skewed(now: i64) -> bool {
    let last = LAST_CLEAN_MILLIS.load(Ordering::Relaxed);
    if last > 0 && now < last - 3_600_000 {
        logger::warn(
            TAG,
            format!("系统时间疑似回拨（上次清理 {last}，本次 {now}），跳过本轮副本清理"),
        );
        return true;
    }
    false
}

fn mark_clean(now: i64) {
    LAST_CLEAN_MILLIS.store(now, Ordering::Relaxed);
}

/// 判断本地原始文件是否可清理：磁盘当前版本必须与已成功上传的台账完全一致。
fn should_clean_local_file(
    folder_id: i64,
    model: &nas_res_file::Model,
    entry: Option<&SnapEntry>,
    keep_days: i32,
    now_ms: i64,
) -> bool {
    if keep_days <= 0
        || model.folder_id != folder_id
        || model.file_type != file_type::DOC
        || model.is_delete != 0
        || model.row_status == row_status::DELETED
        || model.nas_id <= 0
        || model.scan != scan::NORMAL
    {
        return false;
    }
    let Some(entry) = entry else {
        return false;
    };
    if entry.is_dir || entry.size != model.size || entry.modify_time != model.modify_time {
        return false;
    }

    let retain_ms = i64::from(keep_days).saturating_mul(DAY_MILLIS);
    entry.modify_time <= now_ms.saturating_sub(retain_ms)
}

/// 定期删除已成功上传且超过保留期的本地原始文件，只删文件，保留目录与远端副本。
/// 返回本轮是否没有删除失败；失败时保留到下一轮重试，不影响其他文件继续清理。
pub async fn clean_local_files(
    root: &Path,
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    keep_days: i32,
    now_ms: i64,
) -> bool {
    if clock_skewed(now_ms) {
        return true;
    }

    let scan_root = root.to_path_buf();
    let rules_text = crate::db::rules_text(conn, folder.id).await.unwrap_or_default();
    let filter = Filter::from_folder(folder, &rules_text);
    let (snapshot, unreadable) = match tokio::task::spawn_blocking(move || {
        local::build_snapshot(&scan_root, &filter, None)
    })
    .await
    {
        Ok(result) => result,
        Err(error) => {
            logger::warn(TAG, format!("本地原始文件扫描失败，跳过本轮清理：{error}"));
            return false;
        }
    };
    if !unreadable.is_empty() {
        logger::warn(
            TAG,
            format!("本地原始文件清理有 {} 个目录读取失败，仅处理可读取文件", unreadable.len()),
        );
    }

    let models = match db::list_uploaded_normal_docs(conn, folder.id).await {
        Ok(models) => models,
        Err(error) => {
            logger::warn(TAG, format!("读取已上传文件台账失败，跳过本轮本地清理：{error}"));
            return false;
        }
    };
    let mut removed = 0u64;
    let mut failed = 0u64;
    for model in &models {
        if !should_clean_local_file(
            folder.id,
            model,
            snapshot.get(&model.path),
            keep_days,
            now_ms,
        ) {
            continue;
        }
        let target = paths::to_native(root, &model.path);
        let _guard = watcher::suppress(&target);
        // 先摘台账，再删文件：留下「文件没了、行还在」的记录，切到会传播删除的模式
        // 后会被全量扫描判成用户删除并上传；反过来只会被当成新文件重传一次，
        // 服务端按路径幂等更新（同 id），不会产生重复资源。
        if let Err(error) = db::delete_res(conn, model.id).await {
            failed += 1;
            logger::warn(TAG, format!("摘除已清理文件台账失败：{}：{error}", model.path));
            continue;
        }
        match tokio::fs::remove_file(&target).await {
            Ok(()) => {
                removed += 1;
                logger::info(TAG, format!("清理本地原始文件：{}", model.path));
            }
            Err(error) => {
                failed += 1;
                logger::warn(TAG, format!("清理本地原始文件失败：{}：{error}", target.display()));
                // 文件被占用时补回台账，保住「已清理候选」状态供下轮重试，
                // 否则它会退化成普通本地文件被整份重传。
                if let Err(rollback) = restore_res(conn, model).await {
                    logger::error(TAG, format!("回滚台账失败：{}：{rollback}", model.path));
                }
            }
        }
    }
    logger::info(TAG, format!("本地原始文件清理完成：删除 {removed} 个，失败 {failed} 个"));
    mark_clean(now_ms);
    failed == 0
}

/// 删文件失败时把台账补回去，保留「已清理候选」状态供下轮重试。
/// 行 id 会重新生成：文档行没有子节点引用，nas_id / ver / 路径等业务字段保持不变即可。
async fn restore_res(conn: &DatabaseConnection, model: &nas_res_file::Model) -> Result<(), DbErr> {
    db::insert_res_file(
        conn,
        db::NewResFile {
            folder_id: model.folder_id,
            dir_id: model.dir_id,
            file_type: model.file_type,
            kind: model.kind,
            name: model.name.clone(),
            path: model.path.clone(),
            hash: model.hash.clone(),
            size: model.size,
            modify_time: model.modify_time,
            scan: scan::NORMAL,
            nas_id: model.nas_id,
            ver: model.ver,
        },
    )
    .await
    .map(|_| ())
}

/// 从副本名解析键：取第一个 `.` 前的第一段、再取 `-` 前的纯数字。
/// `{nas_id}{ext}`、`{nas_id}-N{ext}`、`{log_id}`、`{log_id}-N` 均可解析。
fn parse_copy_key(name: &str) -> Option<i64> {
    let stem = name.split('.').next().unwrap_or(name);
    let digits = stem.split('-').next().unwrap_or(stem);
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    digits.parse::<i64>().ok()
}

/// 备份版本是否过期。`None` 表示版本时间晚于当前时间（时钟前跳），本轮保留不删。
fn backup_expired(version_ms: i64, now: i64, retain_ms: i64) -> Option<bool> {
    if version_ms > now {
        return None;
    }
    Some(now - version_ms > retain_ms)
}

enum TrashDecision {
    Keep,
    Expired,
    NoLedger,
    Invalid,
}

/// 回收副本的清理判定：按台账 `update_time`（删除发生时刻，毫秒）判过期；
/// 查不到台账或名字无法解析 → 直接删除。
fn trash_decision(
    name: &str,
    times: &HashMap<(i64, i64), i64>,
    folder_ids: &[i64],
    now: i64,
    retain_ms: i64,
) -> TrashDecision {
    let Some(nas_id) = parse_copy_key(name) else {
        return TrashDecision::Invalid;
    };
    // 同一本地根可能被多个目录配置共用：任一目录的台账都在，就不能按「无台账」删副本。
    let update_time = folder_ids
        .iter()
        .filter_map(|folder_id| times.get(&(*folder_id, nas_id)).copied())
        .max();
    match update_time {
        Some(update_time) => {
            if update_time > now {
                return TrashDecision::Keep;
            }
            if now - update_time > retain_ms {
                TrashDecision::Expired
            } else {
                TrashDecision::Keep
            }
        }
        None => TrashDecision::NoLedger,
    }
}

/// 删除副本，返回是否真的删掉。失败时保留台账，防止「文件还在、台账已删」后按无台账误删。
async fn remove_copy(path: &Path) -> bool {
    let result = if path.is_dir() {
        tokio::fs::remove_dir_all(path).await
    } else {
        tokio::fs::remove_file(path).await
    };
    match result {
        Ok(()) => true,
        Err(error) => {
            logger::warn(TAG, format!("清理副本失败：{}：{error}", path.display()));
            false
        }
    }
}

/// 清理逻辑删除副本：以 `nas_res_file.update_time` 为依据，查不到台账直接删。
/// 按目录隔离台账，避免多目录并行清理时互相 purge 掉保底记录。
/// `retain_days` 为回收站保留天数，与覆盖备份各自独立配置。
/// 返回是否完成；读取台账失败时返回 false，让调度器下轮重试，避免误删全部副本。
pub async fn clean_trash(
    root: &Path,
    conn: &DatabaseConnection,
    folder_ids: &[i64],
    retain_days: u32,
) -> bool {
    let now = db::now_millis();
    if clock_skewed(now) {
        return true;
    }
    let times = match db::deleted_res_times(conn, folder_ids).await {
        Ok(times) => times,
        Err(error) => {
            logger::warn(TAG, format!("读取已删除台账失败，跳过本轮清理：{error}"));
            return false;
        }
    };
    let retain_ms = i64::from(retain_days) * DAY_MILLIS;
    let mut removed = 0u64;
    let mut orphan = 0u64;
    let mut invalid = 0u64;
    let mut failed = 0u64;
    let Ok(mut entries) = tokio::fs::read_dir(paths::trash_dir(root)).await else {
        return true;
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        match trash_decision(&name, &times, folder_ids, now, retain_ms) {
            TrashDecision::Keep => {}
            TrashDecision::Expired => {
                if remove_copy(&path).await {
                    removed += 1;
                } else {
                    failed += 1;
                }
            }
            TrashDecision::NoLedger => {
                logger::warn(TAG, format!("回收副本无台账记录，直接删除：{}", path.display()));
                if remove_copy(&path).await {
                    removed += 1;
                } else {
                    failed += 1;
                }
                orphan += 1;
            }
            TrashDecision::Invalid => {
                logger::warn(TAG, format!("回收副本名称无法解析，直接删除：{}", path.display()));
                if remove_copy(&path).await {
                    removed += 1;
                } else {
                    failed += 1;
                }
                invalid += 1;
            }
        }
    }
    // 先删副本文件，再删 DB 行；cutoff 与判定同源同单位（毫秒）。
    // 有副本删除失败时本轮不 purge：台账是失败副本唯一的保底，下一轮重试。
    let cutoff = now - retain_ms;
    if failed > 0 {
        logger::warn(TAG, format!("有 {failed} 个副本删除失败，本轮跳过台账清理"));
    } else {
        match db::purge_deleted_res(conn, folder_ids, cutoff).await {
            Ok(rows) => logger::info(
                TAG,
                format!("回收副本清理完成：删除 {removed} 项（无台账 {orphan}、异常名 {invalid}），清理台账 {rows} 行"),
            ),
            Err(error) => logger::warn(TAG, format!("清理已删除台账失败：{error}")),
        }
    }
    mark_clean(now);
    failed == 0
}

/// 清理覆盖前备份：按容器内每个版本自身的 `log_id`（微秒时间戳）独立过期。
/// 顶层 `{nas_id}` 容器绝不参与时间解析；不查 DB、不依赖文件系统 mtime。
pub async fn clean_backup(root: &Path, retain_days: u32) {
    let now = db::now_millis();
    if clock_skewed(now) {
        return;
    }
    let retain_ms = i64::from(retain_days) * DAY_MILLIS;
    let dir = paths::backup_dir(root);
    let Ok(mut containers) = tokio::fs::read_dir(&dir).await else {
        return;
    };
    let mut removed = 0u64;
    let mut invalid = 0u64;
    let mut future = 0u64;
    while let Ok(Some(container)) = containers.next_entry().await {
        let container_path = container.path();
        if !container_path.is_dir() {
            logger::warn(TAG, format!("备份顶层异常文件，直接删除：{}", container_path.display()));
            remove_copy(&container_path).await;
            invalid += 1;
            continue;
        }
        let Ok(mut entries) = tokio::fs::read_dir(&container_path).await else {
            continue;
        };
        let mut kept = false;
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            let Some(log_id) = parse_copy_key(&name) else {
                logger::warn(TAG, format!("备份版本名无法解析，直接删除：{}", path.display()));
                remove_copy(&path).await;
                invalid += 1;
                continue;
            };
            let version_ms = log_id / 1000;
            match backup_expired(version_ms, now, retain_ms) {
                None => {
                    future += 1;
                    kept = true;
                }
                Some(true) => {
                    remove_copy(&path).await;
                    removed += 1;
                }
                Some(false) => kept = true,
            }
        }
        if !kept {
            if let Err(error) = tokio::fs::remove_dir(&container_path).await {
                logger::warn(TAG, format!("删除空备份容器失败：{}：{error}", container_path.display()));
            }
        }
    }
    if future > 0 {
        logger::warn(TAG, format!("检测到 {future} 个版本时间晚于当前时间，本轮保留（系统时间跳变）"));
    }
    logger::info(TAG, format!("覆盖备份清理完成：删除 {removed} 个版本（异常名 {invalid}）"));
    mark_clean(now);
}

/// 同步目录配置被移除后，该 root 再无清理触发点，主动清除其保底副本。
pub async fn purge_folder_nas(root: &Path) {
    for dir in [paths::backup_dir(root), paths::trash_dir(root), paths::temp_dir(root)] {
        if !dir.exists() {
            continue;
        }
        match tokio::fs::remove_dir_all(&dir).await {
            Ok(()) => logger::info(TAG, format!("同步目录已移除，清理副本目录：{}", dir.display())),
            Err(error) => logger::warn(TAG, format!("清理副本目录失败：{}：{error}", dir.display())),
        }
    }
}

/// 日志路径是否指向 `.nas` 目录。
fn is_nas_log(log: &nas_log_file::Model) -> bool {
    paths::is_nas_text(&log.path)
        || log.src.as_deref().map(paths::is_nas_text).unwrap_or(false)
}

/// 下载方向的删除：不访问网络，直接按目录策略物理删除或移入回收目录。
async fn delete_local(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    log: &nas_log_file::Model,
) -> AppResult<()> {
    let root = paths::native_root(&folder.local_path);
    let target = paths::to_native(&root, &log.path);
    let _guard = watcher::suppress(&target);
    if log.file_type == file_type::DIR {
        delete_dir(conn, folder, &root, &target, &log.path, log).await
    } else {
        delete_doc(conn, folder, &root, &target, &log.path, log).await
    }
}

/// 副本键统一取服务端资源 id（`nas_id`）。异常缺失时用日志 id 兜底，避免多文件撞键。
fn copy_key(log: &nas_log_file::Model) -> i64 {
    if log.res_id > 0 {
        log.res_id
    } else {
        logger::warn(TAG, format!("日志缺少资源 id，副本键回退到日志 id：{}", log.path));
        log.id
    }
}

/// 回收副本平铺名：`{nas_id}{ext}`（目录无扩展名，即 `{nas_id}/`）。
fn trash_copy_name(key: i64, target: &Path) -> String {
    let ext = target
        .extension()
        .and_then(|item| item.to_str())
        .map(|item| format!(".{item}"))
        .unwrap_or_default();
    format!("{key}{ext}")
}

async fn delete_doc(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root: &Path,
    target: &Path,
    path: &str,
    log: &nas_log_file::Model,
) -> AppResult<()> {
    if folder.inc == boolean::YES || folder.dss == dss::SKIP {
        return Ok(());
    }

    let existing = db::find_res_by_path(conn, folder.id, path).await?;
    if folder.dss != dss::LOGICAL {
        // 物理删除不产生副本，直接删记录，避免留下无副本对应的已删台账行。
        if target.exists() {
            tokio::fs::remove_file(target)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
        }
        if let Some(model) = existing {
            db::delete_res(conn, model.id).await?;
        }
        return Ok(());
    }

    // 逻辑删除：先确保有一条台账记录。文件存在但索引缺失时补建，
    // 否则副本会因「查不到台账」在下次清理被直接删掉（保底窗口 0）。
    let key = copy_key(log);
    let model = match existing {
        Some(model) => model,
        None => {
            db::insert_res_file(
                conn,
                db::NewResFile {
                    folder_id: folder.id,
                    dir_id: NORMAL_ID,
                    file_type: file_type::DOC,
                    kind: log.kind,
                    name: log.name.clone(),
                    path: path.to_string(),
                    hash: None,
                    size: log.size,
                    modify_time: log.modify_time,
                    scan: scan::NORMAL,
                    nas_id: key,
                    ver: log.ver.max(DEFAULT_VER),
                },
            )
            .await?
        }
    };

    // 回填 nas_id：旧库/历史行的 nas_id 可能为 0，副本按 res_id 命名时台账必须匹配。
    let nas_id_changed = model.nas_id != key;
    if nas_id_changed {
        db::set_res_nas_id(conn, model.id, key).await?;
    }
    // 先标记（冻结 update_time = 删除发生时刻），再移动文件。
    // move 失败必须回滚标记：否则文件仍在同步目录却已从索引消失，会被当新文件重新上传。
    db::set_res_deleted(conn, model.id, true).await?;
    if target.exists() {
        let dest = unique_path(&paths::trash_dir(root), &trash_copy_name(key, target));
        let _guard = watcher::suppress(&dest);
        if let Err(error) = move_path(target, &dest).await {
            if let Err(rollback) = db::set_res_deleted(conn, model.id, false).await {
                logger::error(TAG, format!("回滚删除标记失败：{rollback}"));
            }
            if nas_id_changed {
                if let Err(rollback) = db::set_res_nas_id(conn, model.id, model.nas_id).await {
                    logger::error(TAG, format!("回滚资源 id 失败：{rollback}"));
                }
            }
            return Err(error);
        }
    }

    Ok(())
}

async fn delete_dir(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root: &Path,
    target: &Path,
    path: &str,
    log: &nas_log_file::Model,
) -> AppResult<()> {
    if folder.inc == boolean::YES || folder.dss == dss::SKIP {
        return Ok(());
    }

    let prefix = format!("{path}/");
    let children: Vec<nas_res_file::Model> = db::list_res_all(conn, folder.id)
        .await?
        .into_iter()
        .filter(|item| item.path == path || item.path.starts_with(&prefix))
        .collect();
    let dir_model = children.iter().find(|item| item.path == path).cloned();

    if folder.dss != dss::LOGICAL {
        if target.exists() {
            tokio::fs::remove_dir_all(target)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
        }
        for model in &children {
            db::delete_res(conn, model.id).await?;
        }
        return Ok(());
    }

    let key = copy_key(log);
    // 目录资源由 upsert_dir 插入 nas_id=0，逻辑删除时回填，保证清理按 nas_id 能查到台账。
    let model = match dir_model {
        Some(model) => {
            if model.nas_id != key {
                db::set_res_nas_id(conn, model.id, key).await?;
            }
            model
        }
        None => {
            db::insert_res_file(
                conn,
                db::NewResFile {
                    folder_id: folder.id,
                    dir_id: NORMAL_ID,
                    file_type: file_type::DIR,
                    kind: kind::NONE,
                    name: paths::virtual_name(path).to_string(),
                    path: path.to_string(),
                    hash: None,
                    size: 0,
                    modify_time: log.modify_time,
                    scan: scan::NORMAL,
                    nas_id: key,
                    ver: log.ver.max(DEFAULT_VER),
                },
            )
            .await?
        }
    };

    // 顺序：先回填 nas_id，再标记删除（两者都会刷新 update_time，标记必须是最后一次）。
    // 目录自身 s_delete=1；子记录 p_delete=1（上级被删）。
    db::set_res_deleted(conn, model.id, true).await?;
    let child_ids: Vec<i64> = children
        .iter()
        .map(|item| item.id)
        .filter(|id| *id != model.id)
        .collect();
    for id in &child_ids {
        db::set_res_parent_deleted(conn, *id, true).await?;
    }

    if target.exists() {
        let dest = unique_path(&paths::trash_dir(root), &key.to_string());
        let _guard = watcher::suppress(&dest);
        if let Err(error) = move_path(target, &dest).await {
            if let Err(rollback) = db::set_res_deleted(conn, model.id, false).await {
                logger::error(TAG, format!("回滚目录删除标记失败：{rollback}"));
            }
            for id in &child_ids {
                let _ = db::set_res_parent_deleted(conn, *id, false).await;
            }
            return Err(error);
        }
    }

    Ok(())
}

/// 覆盖前把本地目标移入 `.nas/backup/{nas_id}/{log_id}` 保底。
/// 容器按资源 id 聚合，条目按日志 id 命名（自带创建时间、可排序）。
/// `rename` 天然保留原文件与目录的修改时间，不刷新、不写 `.stashed`。
/// 同一日志失败重试时 id 不变，用避让名 `{log_id}-1` 区分，不覆盖前一次备份。
async fn stash_before_overwrite(
    root: &Path,
    target: &Path,
    log: &nas_log_file::Model,
) -> AppResult<bool> {
    if !target.exists() {
        return Ok(false);
    }
    let key = copy_key(log);
    let container = paths::backup_dir(root).join(key.to_string());
    tokio::fs::create_dir_all(&container)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    let dest = unique_path(&container, &log.id.to_string());
    let _guard = watcher::suppress(&dest);
    move_path(target, &dest).await?;
    logger::info(
        TAG,
        format!("覆盖前备份本地文件：{} -> {}", log.path, dest.display()),
    );
    Ok(true)
}

/// 生成带序号的避让名：扩展名前插序号（`note.txt` → `note-1.txt`），
/// 纯数字名直接追加（`123` → `123-1`）。保证副本名始终可解析出键。
fn unique_suffixed(name: &str, index: u32) -> String {
    if let Some(dot) = name.rfind('.') {
        if dot > 0 {
            return format!("{}-{index}{}", &name[..dot], &name[dot..]);
        }
    }
    format!("{name}-{index}")
}

/// 在目录下生成不冲突的路径，用于备份与回收副本避让。
fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let mut target = dir.join(name);
    let mut index = 1;
    while target.exists() {
        target = dir.join(unique_suffixed(name, index));
        index += 1;
    }

    target
}

/// 生成尚不存在的冲突副本名，避免同秒多次冲突互相覆盖。
fn unique_conflict_name(target: &Path, name: &str) -> String {
    for index in 1..u32::MAX {
        let candidate = paths::conflict_name(name, index);
        if !target.with_file_name(&candidate).exists() {
            return candidate;
        }
    }
    paths::conflict_name(name, u32::MAX)
}

async fn move_path(source: &Path, target: &Path) -> AppResult<()> {
    if let Some(parent) = target.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
    }
    if target.exists() {
        if target.is_dir() {
            tokio::fs::remove_dir_all(target)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
        } else {
            tokio::fs::remove_file(target)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
        }
    }
    tokio::fs::rename(source, target)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", source.display())))?;

    Ok(())
}

async fn upsert_dir(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    path: &str,
) -> AppResult<()> {
    if db::find_res_by_path(conn, folder.id, path).await?.is_some() {
        return Ok(());
    }
    let parent_id = ensure_parent(conn, folder, root_res, path).await?;
    let name = paths::virtual_name(path);
    db::insert_res_file(
        conn,
        db::NewResFile {
            folder_id: folder.id,
            dir_id: parent_id,
            file_type: file_type::DIR,
            kind: kind::NONE,
            name,
            path: path.to_string(),
            hash: None,
            size: 0,
            modify_time: db::now_millis(),
            scan: scan::NORMAL,
            nas_id: 0,
            ver: DEFAULT_VER,
        },
    )
    .await?;

    Ok(())
}

/// 目录恢复：服务端只在顶层目录写一条日志，子项按远端子树补齐为下载任务。
async fn restore_subtree(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    log: &nas_log_file::Model,
) -> AppResult<()> {
    let Some(mut model) = db::find_res_by_path(conn, folder.id, &log.path).await? else {
        return Ok(());
    };
    // 台账先绑定回服务端资源 id，子树扫描以它作为远端起始目录。
    if log.res_id > 0 && model.nas_id != log.res_id {
        db::set_res_nas_id(conn, model.id, log.res_id).await?;
        model.nas_id = log.res_id;
    }
    if model.nas_id <= 0 {
        logger::warn(
            TAG,
            format!("目录恢复缺少远端编号，跳过子树展开：{}", log.path),
        );
        return Ok(());
    }

    let rules_text = crate::db::rules_text(conn, folder.id).await.unwrap_or_default();
    let filter = Filter::from_folder(folder, &rules_text);
    let visited = remote::scan_subtree(conn, http, info, folder, &filter, model).await?;
    logger::info(
        TAG,
        format!("目录恢复子树展开完成：{}，共 {visited} 个目录", log.path),
    );

    Ok(())
}

async fn upsert_doc(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    log: &nas_log_file::Model,
    target: &Path,
) -> AppResult<()> {
    let parent_id = ensure_parent(conn, folder, root_res, &log.path).await?;
    let modify_time = effective_modify_time(log, target);
    if let Some(model) = db::find_res_by_path(conn, folder.id, &log.path).await? {
        if log.res_id > 0 {
            db::set_res_nas_id(conn, model.id, log.res_id).await?;
        }
        if let Some(hash) = log.hash.as_deref().filter(|hash| !hash.is_empty()) {
            db::set_res_hash(conn, model.id, hash).await?;
        }
        db::set_res_meta(conn, model.id, log.size, modify_time, scan::NORMAL).await?;
    } else {
        db::insert_res_file(
            conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: parent_id,
                file_type: file_type::DOC,
                kind: log.kind,
                name: log.name.clone(),
                path: log.path.clone(),
                hash: log.hash.clone().filter(|hash| !hash.is_empty()),
                size: log.size,
                modify_time,
                scan: scan::NORMAL,
                nas_id: log.res_id,
                ver: log.ver.max(DEFAULT_VER),
            },
        )
        .await?;
    }

    Ok(())
}

async fn ensure_parent(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    path: &str,
) -> AppResult<i64> {
    let mut parent = root_res.id;
    let Some(parent_path) = paths::parent_virtual(path) else {
        return Ok(parent);
    };
    let relative = parent_path
        .trim_start_matches(paths::VIRTUAL_TAG)
        .trim_matches('/');
    if relative.is_empty() {
        return Ok(parent);
    }

    let root = paths::native_root(&folder.local_path);
    let mut current = paths::VIRTUAL_TAG.to_string();
    let mut current_parent = root_res.id;
    for segment in relative.split('/') {
        current = paths::join_virtual(&current, segment);
        if let Some(model) = db::find_res_by_path(conn, folder.id, &current).await? {
            current_parent = model.id;
            continue;
        }
        let native = paths::to_native(&root, &current);
        tokio::fs::create_dir_all(&native)
            .await
            .map_err(|e| AppError::Io(e.to_string()))?;
        let model = db::insert_res_file(
            conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: current_parent,
                file_type: file_type::DIR,
                kind: kind::NONE,
                name: segment.to_string(),
                path: current.clone(),
                hash: None,
                size: 0,
                modify_time: db::now_millis(),
                scan: scan::NORMAL,
                nas_id: 0,
                ver: DEFAULT_VER,
            },
        )
        .await?;
        current_parent = model.id;
    }
    parent = current_parent;

    Ok(parent)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sync::model::{feq_type, sync_mode, watch};

    #[test]
    fn downloads_when_local_older() {
        assert_eq!(time_order(100, 200), TimeOrder::Older);
    }

    #[test]
    fn compares_hash_when_time_equal() {
        assert_eq!(time_order(100, 100), TimeOrder::Same);
    }

    #[test]
    fn renames_when_local_newer() {
        assert_eq!(time_order(200, 100), TimeOrder::Newer);
    }

    #[test]
    fn same_time_different_hash_keeps_both() {
        // 时间相同但摘要不同：两端内容分叉，保留双方而不是静默覆盖本地未同步编辑。
        assert_eq!(
            decide_by_order(TimeOrder::Same, false, true),
            Decision::KeepBoth
        );
        assert_eq!(
            decide_by_order(TimeOrder::Same, true, true),
            Decision::Skip
        );
    }

    #[test]
    fn no_time_different_hash_keeps_both() {
        // 增量日志无修改时间：摘要不同无法判断新旧，保留双方。
        assert_eq!(
            decide_by_order(TimeOrder::Same, false, false),
            Decision::KeepBoth
        );
        assert_eq!(
            decide_by_order(TimeOrder::Same, true, false),
            Decision::Skip
        );
    }

    #[test]
    fn older_only_downloads_when_time_known() {
        // 仅本地确定更旧时才覆盖，且必须有修改时间依据。
        assert_eq!(
            decide_by_order(TimeOrder::Older, false, true),
            Decision::Download
        );
        assert_eq!(
            decide_by_order(TimeOrder::Newer, false, true),
            Decision::KeepBoth
        );
    }

    #[test]
    fn conflict_name_skips_existing_copies() {
        let base = std::env::temp_dir().join(format!(
            "nas-conflict-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let target = base.join("a.txt");
        let _ = std::fs::create_dir_all(&base);

        let first = unique_conflict_name(&target, "a.txt");
        let first_path = target.with_file_name(&first);
        let _ = std::fs::write(&first_path, b"first");

        let second = unique_conflict_name(&target, "a.txt");
        assert_ne!(first, second, "第二个副本不能复用第一个副本的名字");
        assert!(!target.with_file_name(&second).exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    fn test_log(id: i64, res_id: i64) -> nas_log_file::Model {
        nas_log_file::Model {
            id,
            folder_id: 0,
            dir_id: 0,
            res_id,
            name: "report.txt".to_string(),
            path: "nas:/report.txt".to_string(),
            hash: None,
            size: 0,
            modify_time: 0,
            file_type: 20,
            kind: 0,
            opt: 0,
            dir: 0,
            src: None,
            handle: 0,
            result: 0,
            chunk_qty: 0,
            retry_qty: 0,
            message: None,
            source: crate::sync::model::source::SYSTEM,
            remark: None,
            ver: 0,
            row_status: 0,
            update_time: 0,
            create_time: 0,
        }
    }

    fn test_dir(tag: &str) -> PathBuf {
        let base = std::env::temp_dir().join(format!(
            "nas-{tag}-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&base).unwrap();
        base
    }

    const LOCAL_CLEAN_NOW: i64 = 20_000 * DAY_MILLIS;

    fn local_clean_case() -> (nas_res_file::Model, SnapEntry) {
        let modify_time = LOCAL_CLEAN_NOW - 8 * DAY_MILLIS;
        (
            nas_res_file::Model {
                id: 1,
                folder_id: 7,
                dir_id: 1,
                file_type: file_type::DOC,
                kind: 0,
                name: "report.txt".to_string(),
                label: "report.txt".to_string(),
                path: "nas:/report.txt".to_string(),
                hash: None,
                size: 128,
                modify_time,
                scan: scan::NORMAL,
                handle: handle::DONE,
                p_delete: 0,
                s_delete: 0,
                is_delete: 0,
                is_conflict: 0,
                nas_id: 9001,
                ver: DEFAULT_VER,
                row_status: row_status::ENABLED,
                create_time: 0,
                update_time: 0,
            },
            SnapEntry {
                size: 128,
                modify_time,
                is_dir: false,
            },
        )
    }

    fn can_clean_local(model: &nas_res_file::Model, entry: &SnapEntry) -> bool {
        should_clean_local_file(7, model, Some(entry), 7, LOCAL_CLEAN_NOW)
    }

    #[test]
    fn local_clean_keeps_unexpired_file() {
        let (mut model, mut entry) = local_clean_case();
        model.modify_time = LOCAL_CLEAN_NOW - 6 * DAY_MILLIS;
        entry.modify_time = model.modify_time;
        assert!(!can_clean_local(&model, &entry));
    }

    #[test]
    fn local_clean_accepts_expired_uploaded_unchanged_file() {
        let (model, entry) = local_clean_case();
        assert!(can_clean_local(&model, &entry));
        assert!(!should_clean_local_file(7, &model, None, 7, LOCAL_CLEAN_NOW));
    }

    #[test]
    fn local_clean_keeps_file_with_pending_changes() {
        let (mut model, entry) = local_clean_case();
        model.scan = scan::CHANGE;
        assert!(!can_clean_local(&model, &entry));
    }

    #[test]
    fn local_clean_keeps_file_without_remote_id() {
        let (mut model, entry) = local_clean_case();
        model.nas_id = 0;
        assert!(!can_clean_local(&model, &entry));
    }

    #[test]
    fn local_clean_keeps_file_when_disk_version_differs() {
        let (model, mut entry) = local_clean_case();
        entry.size += 1;
        assert!(!can_clean_local(&model, &entry));

        let (model, mut entry) = local_clean_case();
        entry.modify_time += 1;
        assert!(!can_clean_local(&model, &entry));
    }

    #[test]
    fn local_clean_never_removes_directory() {
        let (model, mut entry) = local_clean_case();
        entry.is_dir = true;
        assert!(!can_clean_local(&model, &entry));
    }

    #[test]
    fn parse_copy_key_accepts_flat_and_suffixed_names() {
        assert_eq!(parse_copy_key("123.txt"), Some(123));
        assert_eq!(parse_copy_key("123-1.txt"), Some(123));
        assert_eq!(parse_copy_key("123"), Some(123));
        assert_eq!(parse_copy_key("123-2"), Some(123));
        assert_eq!(parse_copy_key("report.txt"), None);
        assert_eq!(parse_copy_key("-1.txt"), None);
    }

    #[test]
    fn backup_expired_uses_each_version_time_and_skips_future() {
        let now = 1_000_000;
        let retain = 30 * DAY_MILLIS;
        assert_eq!(backup_expired(now - retain - 1, now, retain), Some(true));
        assert_eq!(backup_expired(now, now, retain), Some(false));
        assert_eq!(backup_expired(now + 1, now, retain), None);
    }

    #[test]
    fn trash_decision_uses_ledger_time_and_drops_orphans() {
        let now = 1_000_000;
        let retain = 30 * DAY_MILLIS;
        let mut times = HashMap::new();
        times.insert((1, 7), now - 1_000);
        assert!(matches!(trash_decision("7.txt", &times, &[1], now, retain), TrashDecision::Keep));
        times.insert((1, 8), now - retain - 1);
        assert!(matches!(trash_decision("8.txt", &times, &[1], now, retain), TrashDecision::Expired));
        assert!(matches!(trash_decision("9.txt", &times, &[1], now, retain), TrashDecision::NoLedger));
        assert!(matches!(trash_decision("old.txt", &times, &[1], now, retain), TrashDecision::Invalid));
        // 台账时间晚于当前时间（时钟跳变）时保留，避免误删。
        times.insert((1, 10), now + 1);
        assert!(matches!(trash_decision("10.txt", &times, &[1], now, retain), TrashDecision::Keep));
        // 其他目录的台账不参与本目录判定；共用同一本地根时则一起保底。
        assert!(matches!(trash_decision("11.txt", &times, &[1], now, retain), TrashDecision::NoLedger));
        times.insert((2, 11), now - 1_000);
        assert!(matches!(trash_decision("11.txt", &times, &[1], now, retain), TrashDecision::NoLedger));
        assert!(matches!(trash_decision("11.txt", &times, &[1, 2], now, retain), TrashDecision::Keep));
    }

    #[test]
    fn unique_suffixed_keeps_extension_parseable() {
        assert_eq!(unique_suffixed("note.txt", 1), "note-1.txt");
        assert_eq!(unique_suffixed("123", 2), "123-2");
        assert_eq!(unique_suffixed("123.txt", 3), "123-3.txt");
    }

    #[test]
    fn copy_key_and_trash_name_follow_nas_id() {
        assert_eq!(copy_key(&test_log(42, 9001)), 9001);
        assert_eq!(copy_key(&test_log(42, 0)), 42);
        assert_eq!(trash_copy_name(9001, Path::new("/a/report.txt")), "9001.txt");
        assert_eq!(trash_copy_name(9001, Path::new("/a/dir")), "9001");
    }

    #[tokio::test]
    async fn stash_moves_file_into_nas_id_container() {
        let base = test_dir("stash-test");
        let target = base.join("report.txt");
        std::fs::write(&target, b"local edit").unwrap();
        let before = std::fs::metadata(&target).unwrap().modified().unwrap();

        let log = test_log(42, 9001);
        assert!(stash_before_overwrite(&base, &target, &log).await.unwrap());
        assert!(!target.exists(), "原路径应被移走，供远端版本写入");

        let container = base.join(".nas").join("backup").join("9001");
        let backup = container.join("42");
        assert_eq!(std::fs::read(&backup).unwrap(), b"local edit");
        // rename 天然保留 mtime，且不再写 .stashed 污染副本。
        assert_eq!(std::fs::metadata(&backup).unwrap().modified().unwrap(), before);
        assert!(!container.join(".stashed").exists());

        assert!(!stash_before_overwrite(&base, &target, &log).await.unwrap());

        // 同一日志重试：第二次 stash 生成 {log_id}-1，不覆盖前一次备份。
        std::fs::write(&target, b"second edit").unwrap();
        assert!(stash_before_overwrite(&base, &target, &log).await.unwrap());
        assert_eq!(std::fs::read(container.join("42-1")).unwrap(), b"second edit");
        assert_eq!(std::fs::read(&backup).unwrap(), b"local edit");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn clean_backup_expires_each_version_not_the_container() {
        let base = test_dir("clean-backup-test");
        // 顶层 77 是小整数 nas_id，绝不参与时间解析，否则会被当成 1970 年整容器删光。
        let container = base.join(".nas").join("backup").join("77");
        std::fs::create_dir_all(&container).unwrap();
        let now = db::now_millis();
        let old_id = (now - 31 * DAY_MILLIS) * 1000;
        let fresh_id = now * 1000;
        std::fs::write(container.join(old_id.to_string()), b"old").unwrap();
        std::fs::write(container.join(fresh_id.to_string()), b"fresh").unwrap();
        std::fs::write(container.join("legacy-name.txt"), b"legacy").unwrap();

        clean_backup(&base, 30).await;

        assert!(!container.join(old_id.to_string()).exists(), "过期版本应被删除");
        assert!(container.join(fresh_id.to_string()).exists(), "未过期版本必须保留");
        assert!(!container.join("legacy-name.txt").exists(), "无法解析的条目直接删除");
        assert!(container.exists(), "仍有版本时容器必须保留");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn clean_backup_removes_empty_container() {
        let base = test_dir("clean-backup-empty-test");
        let container = base.join(".nas").join("backup").join("88");
        std::fs::create_dir_all(&container).unwrap();
        let old_id = (db::now_millis() - 31 * DAY_MILLIS) * 1000;
        std::fs::write(container.join(old_id.to_string()), b"old").unwrap();

        clean_backup(&base, 30).await;
        assert!(!container.exists(), "条目清空后删除空容器");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn clean_backup_and_trash_dirs_are_independent() {
        let base = test_dir("clean-independent-test");
        let backup = base.join(".nas").join("backup").join("99");
        let trash = base.join(".nas").join("trash");
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::create_dir_all(&trash).unwrap();
        let old_id = (db::now_millis() - 31 * DAY_MILLIS) * 1000;
        std::fs::write(backup.join(old_id.to_string()), b"backup").unwrap();
        std::fs::write(trash.join("100.txt"), b"deleted").unwrap();

        clean_backup(&base, 30).await;
        assert!(!backup.join(old_id.to_string()).exists());
        assert!(trash.join("100.txt").exists(), "清理备份不能影响回收副本");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn unique_path_avoids_existing_entries() {
        let base = test_dir("unique-test");
        let first = unique_path(&base, "note.txt");
        assert_eq!(first, base.join("note.txt"));
        std::fs::write(&first, b"a").unwrap();
        let second = unique_path(&base, "note.txt");
        assert_eq!(second, base.join("note-1.txt"));
        std::fs::write(&second, b"b").unwrap();
        let third = unique_path(&base, "note.txt");
        assert_eq!(third, base.join("note-2.txt"));

        // 同一 nas_id 二次删除：新名字仍可解析出键，且不覆盖第一份副本。
        let first_num = unique_path(&base, "123.txt");
        std::fs::write(&first_num, b"first").unwrap();
        let second_num = unique_path(&base, "123.txt");
        assert_eq!(second_num, base.join("123-1.txt"));
        assert_eq!(parse_copy_key("123-1.txt"), Some(123));
        assert_eq!(std::fs::read(&first_num).unwrap(), b"first");

        let _ = std::fs::remove_dir_all(&base);
    }

    /// 清理用例的目录配置：仅上传 + 增量 + 自动清理，保留 7 天。
    fn clean_folder(base: &Path) -> nas_cfg_folder::Model {
        nas_cfg_folder::Model {
            id: 7,
            terminal_id: 1,
            name: "清理测试".to_string(),
            local_path: base.to_string_lossy().to_string(),
            remote_node: 7,
            remote_path: "/Public".to_string(),
            sync: sync_mode::UPLOAD,
            inc: boolean::YES,
            css: css::SMART,
            dss: dss::SKIP,
            feq_type: feq_type::REALTIME,
            feq_qty: 0,
            feq_unit: 0,
            last_time: 0,
            next_time: 0,
            auto_clean: boolean::YES,
            keep_days: 7,
            include_all: boolean::YES,
            include_cats: None,
            include_exts: None,
            include_docs: None,
            include_dirs: None,
            exclude_cats: None,
            exclude_exts: None,
            exclude_docs: None,
            exclude_dirs: None,
            min_size: 0,
            max_size: 0,
            rules_version: 0,
            rules_backup_version: 0,
            watch: watch::IDLE,
            res_id: 0,
            log_id: 0,
            error_code: 0,
            error_message: None,
            row_status: row_status::ENABLED,
            update_time: 0,
            create_time: 0,
        }
    }

    /// 造一个「已上传、磁盘版本与台账一致、超过保留期」的本地文件，返回磁盘实际的修改时间（毫秒）。
    fn aged_uploaded_file(base: &Path, path: &str, size: i64, age_days: i64) -> i64 {
        let target = paths::to_native(base, path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(&target, vec![0u8; size as usize]).unwrap();
        let wanted = std::time::UNIX_EPOCH
            + std::time::Duration::from_millis((db::now_millis() - age_days * DAY_MILLIS) as u64);
        let file = std::fs::OpenOptions::new().write(true).open(&target).unwrap();
        file.set_modified(wanted).unwrap();
        drop(file);
        std::fs::metadata(&target)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    }

    #[tokio::test]
    async fn clean_local_files_drops_ledger_row() {
        let base = test_dir("clean-ledger-test");
        // 测试库放在 .nas 下：扫描会跳过该目录，避免把库文件当成同步内容。
        let conn = db::init(&base.join(".nas").join("test.db"))
            .await
            .expect("初始化测试库");
        let folder = clean_folder(&base);
        let modify_time = aged_uploaded_file(&base, "nas:/report.txt", 128, 8);
        let saved = db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: 1,
                file_type: file_type::DOC,
                kind: kind::NONE,
                name: "report.txt".to_string(),
                path: "nas:/report.txt".to_string(),
                hash: None,
                size: 128,
                modify_time,
                scan: scan::NORMAL,
                nas_id: 9001,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("写入台账");

        assert!(clean_local_files(&base, &conn, &folder, 7, db::now_millis()).await);

        assert!(!paths::to_native(&base, "nas:/report.txt").exists(), "本地文件应被清理");
        assert!(
            db::list_uploaded_normal_docs(&conn, folder.id).await.unwrap().is_empty(),
            "清理后不得留下指向已删文件的台账行"
        );
        assert!(db::find_res_child(&conn, folder.id, saved.dir_id, file_type::DOC, "report.txt")
            .await
            .unwrap()
            .is_none());

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn mode_switch_after_clean_downloads_instead_of_deleting() {
        let base = test_dir("clean-switch-test");
        let conn = db::init(&base.join(".nas").join("test.db"))
            .await
            .expect("初始化测试库");
        let mut folder = clean_folder(&base);
        let root = db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: NORMAL_ID,
                file_type: file_type::DIR,
                kind: kind::NONE,
                name: "root".to_string(),
                path: paths::VIRTUAL_TAG.to_string(),
                hash: None,
                size: 0,
                modify_time: 0,
                scan: scan::NORMAL,
                nas_id: 5000,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("写入根目录台账");
        let modify_time = aged_uploaded_file(&base, "nas:/report.txt", 128, 8);
        db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: root.id,
                file_type: file_type::DOC,
                kind: kind::NONE,
                name: "report.txt".to_string(),
                path: "nas:/report.txt".to_string(),
                hash: None,
                size: 128,
                modify_time,
                scan: scan::NORMAL,
                nas_id: 9001,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("写入文件台账");

        assert!(clean_local_files(&base, &conn, &folder, 7, db::now_millis()).await);

        // 切成双向同步（inc 强制为否）：清理过的文件不得变成删除候选。
        folder.sync = sync_mode::BOTH;
        folder.inc = boolean::NO;
        let filter = Filter::from_folder(&folder, "");
        local::full_scan(&conn, &folder, &root, &filter)
            .await
            .expect("全量扫描");

        let deleted = db::list_res_by_scan(&conn, folder.id, scan::DELETE)
            .await
            .unwrap();
        assert!(deleted.is_empty(), "清理过的文件不得被判为本地删除");
        let uploads = db::pending_logs(&conn, folder.id, direction::UPLOAD, 50)
            .await
            .unwrap();
        assert!(
            !uploads.iter().any(|log| log.opt == opt::DELETE),
            "不得把清理当成用户删除上传到远端"
        );
        assert!(
            db::find_res_child(&conn, folder.id, root.id, file_type::DOC, "report.txt")
                .await
                .unwrap()
                .is_none(),
            "台账已摘除，远端扫描会按新增插回并触发下载"
        );

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }
}
