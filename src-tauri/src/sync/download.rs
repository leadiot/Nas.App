use crate::api;
use crate::db::{self, folder_map, log_file, res_file};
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
    folder: &folder_map::Model,
    root_res: &res_file::Model,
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
        // `.nas` 属于客户端自身的临时与回收目录，所有同步操作一律忽略。
        if is_nas_log(&log) {
            db::complete_log_file(conn, log.id, "忽略 .nas 目录").await?;
            logger::info(TAG, format!("忽略 .nas 目录：{}", log.path));
            continue;
        }
        // 删除属于纯本地操作：不请求网络，直接标记完成并执行物理或逻辑删除。
        if log.opt == opt::DELETE {
            db::success_log_file(conn, log.id).await?;
            match delete_local(conn, folder, &log).await {
                Ok(()) => logger::info(TAG, format!("删除完成：{}", log.name)),
                Err(error) => logger::error(TAG, format!("删除失败：{}，原因：{error}", log.name)),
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
    folder: &folder_map::Model,
    root_res: &res_file::Model,
    transfer: &Transfer,
    log: &log_file::Model,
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
                    move_path(&source, &target).await?;
                } else {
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
                    transfer::copy_local(&source, &target).await?;
                    upsert_doc(conn, folder, root_res, log).await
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
    folder: &folder_map::Model,
    root_res: &res_file::Model,
    root: &Path,
    transfer: &Transfer,
    log: &log_file::Model,
) -> AppResult<()> {
    let target = paths::to_native(root, &log.path);
    let existing = db::find_res_by_path(conn, folder.id, &log.path).await?;

    if target.exists() {
        match decide(folder, log, existing.as_ref()) {
            Decision::Upload => {
                if let Some(model) = &existing {
                    let log = db::NewLogFile {
                        folder_id: folder.id,
                        dir_id: model.dir_id,
                        res_id: model.id,
                        name: model.name.clone(),
                        path: model.path.clone(),
                        hash: model.hash.clone(),
                        size: model.size,
                        modify_time: model.modify_time,
                        file_type: file_type::DOC,
                        kind: model.kind,
                        opt: opt::CHANGE,
                        dir: direction::UPLOAD,
                        src: Some(target.to_string_lossy().to_string()),
                        ver: model.ver,
                    };
                    if !db::has_pending_log(
                        conn,
                        folder.id,
                        direction::UPLOAD,
                        model.id,
                        opt::CHANGE,
                    )
                    .await?
                    {
                        db::insert_log_file(conn, log).await?;
                    }
                }
                return Ok(());
            }
            Decision::KeepBoth => {
                let name = target
                    .file_name()
                    .and_then(|item| item.to_str())
                    .unwrap_or(&log.name);
                let conflict = paths::conflict_name(name, 1);
                let conflict_path = target.with_file_name(conflict);
                let _conflict_guard = watcher::suppress(&conflict_path);
                move_path(&target, &conflict_path).await?;
            }
            Decision::Download => {}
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
        )
        .await?;
    }
    transfer::restore_modified(&target, normalize_time(log.modify_time))?;
    upsert_doc(conn, folder, root_res, log).await
}

fn decide(folder: &folder_map::Model, log: &log_file::Model, existing: Option<&res_file::Model>) -> Decision {
    decide_strategy(
        folder.css,
        existing.map(|model| model.modify_time),
        normalize_time(log.modify_time),
    )
}

fn decide_strategy(css_mode: i32, local_time: Option<i64>, remote_time: i64) -> Decision {
    match css_mode {
        css::LOCAL_FIRST => Decision::Upload,
        css::KEEP_BOTH => Decision::KeepBoth,
        css::REMOTE_FIRST => Decision::Download,
        _ => {
            if let Some(local_time) = local_time {
                if local_time > remote_time {
                    return Decision::Upload;
                }
            }
            Decision::Download
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Decision {
    Download,
    Upload,
    KeepBoth,
}

/// 日志路径是否指向 `.nas` 目录。
fn is_nas_log(log: &log_file::Model) -> bool {
    paths::is_nas_text(&log.path)
        || log.src.as_deref().map(paths::is_nas_text).unwrap_or(false)
}

/// 下载方向的删除：不访问网络，直接按目录策略物理删除或移入回收目录。
async fn delete_local(
    conn: &DatabaseConnection,
    folder: &folder_map::Model,
    log: &log_file::Model,
) -> AppResult<()> {
    let root = paths::native_root(&folder.local_path);
    let target = paths::to_native(&root, &log.path);
    let _guard = watcher::suppress(&target);
    if log.file_type == file_type::DIR {
        delete_dir(conn, folder, &root, &target, &log.path).await
    } else {
        delete_doc(conn, folder, &root, &target, &log.path).await
    }
}

async fn delete_doc(
    conn: &DatabaseConnection,
    folder: &folder_map::Model,
    _root: &Path,
    target: &Path,
    path: &str,
) -> AppResult<()> {
    if folder.inc == boolean::YES || folder.dss == dss::SKIP {
        return Ok(());
    }

    if target.exists() {
        if folder.dss == dss::LOGICAL {
            let trash = paths::trash_dir(_root);
            tokio::fs::create_dir_all(&trash)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
            let name = target
                .file_name()
                .and_then(|item| item.to_str())
                .unwrap_or("file");
            let dest = trash.join(name);
            move_path(target, &dest).await?;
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
    folder: &folder_map::Model,
    root: &Path,
    target: &Path,
    path: &str,
) -> AppResult<()> {
    if folder.inc == boolean::YES || folder.dss == dss::SKIP {
        return Ok(());
    }

    if target.exists() {
        if folder.dss == dss::LOGICAL {
            let trash = paths::trash_dir(root);
            tokio::fs::create_dir_all(&trash)
                .await
                .map_err(|e| AppError::Io(e.to_string()))?;
            let name = target
                .file_name()
                .and_then(|item| item.to_str())
                .unwrap_or("dir");
            let dest = unique_dir(&trash, name);
            move_path(target, &dest).await?;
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

fn unique_dir(dir: &Path, name: &str) -> PathBuf {
    let mut target = dir.join(name);
    let mut index = 1;
    while target.exists() {
        target = dir.join(format!("{name}-{index}"));
        index += 1;
    }

    target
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
    folder: &folder_map::Model,
    root_res: &res_file::Model,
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
    folder: &folder_map::Model,
    root_res: &res_file::Model,
    log: &log_file::Model,
) -> AppResult<()> {
    let parent_id = ensure_parent(conn, folder, root_res, &log.path).await?;
    if let Some(model) = db::find_res_by_path(conn, folder.id, &log.path).await? {
        if log.res_id > 0 {
            db::set_res_nas_id(conn, model.id, log.res_id).await?;
        }
        if let Some(hash) = log.hash.as_deref().filter(|hash| !hash.is_empty()) {
            db::set_res_hash(conn, model.id, hash).await?;
        }
        db::set_res_meta(
            conn,
            model.id,
            log.size,
            normalize_time(log.modify_time),
            scan::NORMAL,
        )
        .await?;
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
                modify_time: normalize_time(log.modify_time),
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
    folder: &folder_map::Model,
    root_res: &res_file::Model,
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
pub fn can_upload(folder: &folder_map::Model) -> bool {
    allows_upload(folder.sync)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_upload_when_local_first() {
        assert_eq!(
            decide_strategy(css::LOCAL_FIRST, Some(100), 200),
            Decision::Upload
        );
    }

    #[test]
    fn keeps_both_when_configured() {
        assert_eq!(
            decide_strategy(css::KEEP_BOTH, Some(100), 200),
            Decision::KeepBoth
        );
    }

    #[test]
    fn prefers_download_when_remote_first() {
        assert_eq!(
            decide_strategy(css::REMOTE_FIRST, Some(200), 100),
            Decision::Download
        );
    }

    #[test]
    fn uses_newer_time_by_default() {
        assert_eq!(
            decide_strategy(css::TIME_FIRST, Some(200), 100),
            Decision::Upload
        );
        assert_eq!(
            decide_strategy(css::TIME_FIRST, Some(100), 200),
            Decision::Download
        );
    }

    #[test]
    fn downloads_when_local_missing() {
        assert_eq!(decide_strategy(css::TIME_FIRST, None, 100), Decision::Download);
    }
}
