use crate::api;
use crate::db::{self, nas_cfg_folder, nas_log_file, nas_res_file};
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::sync::logger;
use crate::sync::model::{
    allows_upload, boolean, css, direction, dss, file_type, handle, kind, normalize_time, opt,
    scan, DEFAULT_VER,
};
use crate::sync::paths;
use crate::sync::transfer::{self, Transfer};
use crate::sync::watcher;
use sea_orm::DatabaseConnection;
use std::path::{Path, PathBuf};

const TAG: &str = "下载";

/// 处理一批下载日志。
pub async fn process(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    transfer: &Transfer,
    limit: u64,
) -> AppResult<()> {
    let logs = db::pending_logs(conn, folder.id, direction::DOWNLOAD, limit).await?;
    if !logs.is_empty() {
        logger::info(TAG, format!("待处理 {} 个下载任务", logs.len()));
    }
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
                    db::failure_log_file(conn, log.id, TAG, &error.to_string()).await?;
                }
            }
            continue;
        }
        logger::info(TAG, format!("开始下载：{} -> {}", log.name, log.path));
        db::mark_log_doing(conn, log.id).await?;
        match apply(conn, http, info, folder, root_res, transfer, &log).await {
            Ok(()) => {
                db::success_log_file(conn, log.id).await?;
                logger::info(TAG, format!("下载完成：{}", log.name));
            }
            Err(error) => {
                logger::error(TAG, format!("下载失败：{}，原因：{error}", log.name));
                db::failure_log_file(conn, log.id, TAG, &error.to_string()).await?;
            }
        }
    }

    Ok(())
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
                upsert_dir(conn, folder, root_res, &log.path).await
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

/// 覆盖前备份保留天数：纯内部保底副本，过期即丢弃。
const BACKUP_RETAIN_DAYS: i64 = 30;
/// 逻辑删除副本保留天数：属于用户数据，与覆盖备份分开配置。
const TRASH_RETAIN_DAYS: i64 = 30;

/// 清理逻辑删除副本。旧版本曾把覆盖备份写入 trash，仍会在此一并过期清理，无需迁移。
pub async fn clean_trash(root: &Path) {
    clean_expired(&paths::trash_dir(root), TRASH_RETAIN_DAYS, "回收副本").await;
}

/// 清理覆盖前备份，只作用于 `.nas/backup`，不影响逻辑删除副本。
pub async fn clean_backup(root: &Path) {
    clean_expired(&paths::backup_dir(root), BACKUP_RETAIN_DAYS, "覆盖备份").await;
}

/// 按修改时间清理单个目录中超过保留期的副本，文件与目录都删除。
async fn clean_expired(dir: &Path, retain_days: i64, label: &str) {
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return;
    };
    let cutoff = chrono::Utc::now().timestamp() - retain_days * 24 * 3600;
    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(meta) = entry.metadata().await else { continue; };
        let Ok(modified) = meta.modified() else { continue; };
        let Ok(elapsed) = modified.duration_since(std::time::UNIX_EPOCH) else { continue; };
        if elapsed.as_secs() as i64 >= cutoff {
            continue;
        }
        let path = entry.path();
        let result = if meta.is_dir() {
            tokio::fs::remove_dir_all(&path).await
        } else {
            tokio::fs::remove_file(&path).await
        };
        match result {
            Ok(()) => logger::info(TAG, format!("清理过期{label}：{}", path.display())),
            Err(error) => logger::warn(TAG, format!("清理{label}失败：{}：{error}", path.display())),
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
        delete_dir(conn, folder, &root, &target, &log.path, log.id).await
    } else {
        delete_doc(conn, folder, &root, &target, &log.path, log.id).await
    }
}

async fn delete_doc(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    _root: &Path,
    target: &Path,
    path: &str,
    log_id: i64,
) -> AppResult<()> {
    if folder.inc == boolean::YES || folder.dss == dss::SKIP {
        return Ok(());
    }

    if target.exists() {
        if folder.dss == dss::LOGICAL {
            // 每条日志一个容器目录，副本保留原文件名，便于事后辨认与恢复。
            let trash = paths::trash_dir(_root).join(log_id.to_string());
            tokio::fs::create_dir_all(&trash)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
            let name = target
                .file_name()
                .and_then(|item| item.to_str())
                .unwrap_or("file");
            let dest = unique_path(&trash, name);
            let _guard = watcher::suppress(&dest);
            move_path(target, &dest).await?;
            // 刷新容器目录的修改时间，标记文件不写入被保留的副本内部。
            refresh_mtime(&trash)?;
        } else {
            tokio::fs::remove_file(target)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
        }
    }
    if let Some(model) = db::find_res_by_path(conn, folder.id, path).await? {
        db::delete_res(conn, model.id).await?;
    }

    Ok(())
}

async fn delete_dir(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root: &Path,
    target: &Path,
    path: &str,
    log_id: i64,
) -> AppResult<()> {
    if folder.inc == boolean::YES || folder.dss == dss::SKIP {
        return Ok(());
    }

    if target.exists() {
        if folder.dss == dss::LOGICAL {
            let trash = paths::trash_dir(root).join(log_id.to_string());
            tokio::fs::create_dir_all(&trash)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
            let name = target
                .file_name()
                .and_then(|item| item.to_str())
                .unwrap_or("dir");
            let dest = unique_path(&trash, name);
            let _guard = watcher::suppress(&dest);
            move_path(target, &dest).await?;
            refresh_mtime(&trash)?;
        } else {
            tokio::fs::remove_dir_all(target)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
        }
    }

    let prefix = format!("{path}/");
    for model in db::list_res_all(conn, folder.id).await? {
        if model.path == path || model.path.starts_with(&prefix) {
            db::delete_res(conn, model.id).await?;
        }
    }

    Ok(())
}

/// 覆盖前把本地目标移入 `.nas/backup/{log_id}/` 保底。
/// 备份是纯内部数据，与 `.nas/trash` 的逻辑删除副本分开存放、分开清理。
/// 用日志 id 建子目录保证唯一、可溯源；同一日志重试时用序号避让，不覆盖前一次备份。
/// 目标不存在时是空操作，返回是否真的做了备份。
async fn stash_before_overwrite(
    root: &Path,
    target: &Path,
    log: &nas_log_file::Model,
) -> AppResult<bool> {
    if !target.exists() {
        return Ok(false);
    }
    let backup = paths::backup_dir(root).join(log.id.to_string());
    tokio::fs::create_dir_all(&backup)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    let name = target
        .file_name()
        .and_then(|item| item.to_str())
        .unwrap_or(&log.name);
    let dest = unique_path(&backup, name);
    let _guard = watcher::suppress(&dest);
    move_path(target, &dest).await?;
    // rename 会保留原文件的修改时间，容器目录需刷新，否则刚备份进去的副本会被每日清理立即删掉。
    refresh_mtime(&backup)?;
    logger::info(
        TAG,
        format!("覆盖前备份本地文件：{} -> {}", log.path, dest.display()),
    );
    Ok(true)
}

/// 把路径的修改时间刷新为当前时间，内容保持不变。
/// 目录通过写入 `.stashed` 标记刷新（调用方传容器目录，不污染副本内部）；文件通过写回原内容实现。
fn refresh_mtime(path: &Path) -> AppResult<()> {
    if path.is_dir() {
        // 目录内写入标记文件即可刷新目录的修改时间。
        std::fs::write(path.join(".stashed"), b"")
            .map_err(|e| AppError::Io(e.to_string()))?;
        return Ok(());
    }
    // 读出原内容再写回，内容不变但修改时间刷新为当前时刻。
    // 用 write 而非 append/truncate，兼容受限的文件访问环境。
    let bytes = std::fs::read(path).map_err(|e| AppError::Io(e.to_string()))?;
    std::fs::write(path, bytes).map_err(|e| AppError::Io(e.to_string()))?;
    Ok(())
}

/// 在目录下生成不冲突的路径，用于备份与回收副本避让。
fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let mut target = dir.join(name);
    let mut index = 1;
    while target.exists() {
        target = dir.join(format!("{name}-{index}"));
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

/// 上传方向是否可用（供调度器判断）。
pub fn can_upload(folder: &nas_cfg_folder::Model) -> bool {
    allows_upload(folder.sync)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn refresh_mtime_preserves_content() {
        let base = std::env::temp_dir().join(format!(
            "nas-mtime-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&base);
        let file = base.join("data.bin");
        let content = b"keep my bytes";
        std::fs::write(&file, content).unwrap();

        refresh_mtime(&file).unwrap();

        assert_eq!(std::fs::read(&file).unwrap(), content);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn stash_moves_file_into_backup_dir() {
        let base = std::env::temp_dir().join(format!(
            "nas-stash-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&base);
        let target = base.join("report.txt");
        std::fs::write(&target, b"local edit").unwrap();

        // 构造日志模型；stash 只用到 id/name/path，其余填中性值。
        let log = nas_log_file::Model {
            id: 42,
            folder_id: 0,
            dir_id: 0,
            res_id: 0,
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
            ver: 0,
            row_status: 0,
            update_time: 0,
            create_time: 0,
        };
        let stashed = stash_before_overwrite(&base, &target, &log).await.unwrap();
        assert!(stashed);
        assert!(!target.exists(), "原路径应被移走，供远端版本写入");
        let backup = base.join(".nas").join("backup").join("42").join("report.txt");
        assert_eq!(std::fs::read(&backup).unwrap(), b"local edit");
        // 目标不存在时应是空操作。
        assert!(!stash_before_overwrite(&base, &target, &log).await.unwrap());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn backup_and_trash_expire_independently() {
        let base = std::env::temp_dir().join(format!(
            "nas-clean-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let backup = base.join(".nas").join("backup");
        let trash = base.join(".nas").join("trash");
        std::fs::create_dir_all(&backup).unwrap();
        std::fs::create_dir_all(&trash).unwrap();
        std::fs::write(backup.join("old.txt"), b"backup").unwrap();
        std::fs::create_dir_all(trash.join("88")).unwrap();
        std::fs::write(trash.join("88").join("a.txt"), b"deleted").unwrap();

        // 负保留期让截止时间落在未来，所有条目立即视为过期，避免依赖真实时间。
        clean_expired(&backup, -1, "覆盖备份").await;
        assert!(!backup.join("old.txt").exists(), "覆盖备份应被清理");
        assert!(trash.join("88").exists(), "清理备份不能影响逻辑删除副本");

        clean_expired(&trash, -1, "回收副本").await;
        assert!(!trash.join("88").exists(), "逻辑删除目录副本应被整目录清理");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn unique_path_avoids_existing_entries() {
        let base = std::env::temp_dir().join(format!(
            "nas-unique-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::create_dir_all(&base);

        // 目录为空时直接用原名；每占用一次就递增序号避让。
        let first = unique_path(&base, "note.txt");
        assert_eq!(first, base.join("note.txt"));
        let _ = std::fs::write(&first, b"a");

        let second = unique_path(&base, "note.txt");
        assert_eq!(second, base.join("note.txt-1"));
        let _ = std::fs::write(&second, b"b");

        let third = unique_path(&base, "note.txt");
        assert_eq!(third, base.join("note.txt-2"));

        let _ = std::fs::remove_dir_all(&base);
    }
}
