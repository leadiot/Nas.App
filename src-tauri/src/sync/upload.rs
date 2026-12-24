use crate::api;
use crate::db::{self, nas_cfg_folder, nas_log_file, nas_res_file};
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::session::TerminalInfo;
use crate::sync::model::{
    boolean, direction, file_type, handle, kind, normalize_time, opt, scan, source, NORMAL_ID,
};
use crate::sync::paths;
use crate::sync::transfer::{self, Transfer};
use sea_orm::{DatabaseConnection, EntityTrait};
use std::path::Path;

const TAG: &str = "上传";

/// 日志来源路径转远端路径：虚拟路径直接转换，兼容早期记录的本地绝对路径。
fn remote_src(folder: &nas_cfg_folder::Model, src: Option<&str>) -> String {
    let Some(src) = src.map(str::trim).filter(|text| !text.is_empty()) else {
        return String::new();
    };
    if src.starts_with(paths::VIRTUAL_TAG) {
        return paths::to_remote(&folder.remote_path, src);
    }

    let root = paths::native_root(&folder.local_path);
    match Path::new(src).strip_prefix(&root) {
        Ok(relative) => paths::to_remote(
            &folder.remote_path,
            &paths::to_virtual(&relative.to_string_lossy()),
        ),
        Err(_) => src.to_string(),
    }
}

/// 处理一批上传日志；cutoff 有值时只处理该 id 之前的日志（手动同步的队列上限）。
pub async fn process(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    transfer: &Transfer,
    limit: u64,
    cutoff: Option<i64>,
) -> AppResult<()> {
    let logs = match cutoff {
        Some(cutoff) => {
            db::pending_logs_upto(conn, folder.id, direction::UPLOAD, limit, cutoff).await?
        }
        None => db::pending_logs(conn, folder.id, direction::UPLOAD, limit).await?,
    };
    if !logs.is_empty() {
        logger::info(TAG, format!("待处理 {} 个上传任务", logs.len()));
    }
    for log in logs {
        if log.handle == handle::DONE {
            continue;
        }
        // `.nas` 属于客户端自身的临时、备份与回收目录，不参与同步。
        if paths::is_nas_text(&log.path)
            || log.src.as_deref().map(paths::is_nas_text).unwrap_or(false)
        {
            db::complete_log_file(conn, log.id, "忽略 .nas 目录").await?;
            logger::info(TAG, format!("忽略 .nas 目录：{}", log.path));
            continue;
        }
        // 增量策略下自动删除不向远端同步；用户显式勾选的删除仍执行。
        if folder.inc == boolean::YES && log.opt == opt::DELETE && log.source != source::USER {
            db::complete_log_file(conn, log.id, "增量策略下不做同步").await?;
            logger::info(TAG, format!("跳过删除：{}（增量策略下不做同步）", log.name));
            continue;
        }
        logger::info(TAG, format!("开始上传：{} -> {}", log.name, log.path));
        if !db::mark_log_doing(conn, log.id).await? {
            logger::warn(TAG, format!("日志已被其他任务领取，跳过：{}", log.name));
            continue;
        }
        match apply(conn, http, info, folder, root_res, transfer, &log).await {
            Ok(()) => {
                db::success_log_file(conn, log.id).await?;
                logger::info(TAG, format!("上传完成：{}", log.name));
            }
            Err(error) => {
                logger::error(TAG, format!("上传失败：{}，原因：{error}", log.name));
                let kind = if error.is_network() {
                    db::FailureKind::Network
                } else {
                    db::FailureKind::Normal
                };
                db::failure_log_file(conn, log.id, TAG, &error.to_string(), kind).await?;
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
    let record = get_record(conn, log).await?;
    let nas_id = record.as_ref().map(|model| model.nas_id).unwrap_or(0);
    let parent_nas = parent_nas(conn, root_res, log.dir_id).await?;
    // 服务端的 path 是远端完整路径，不是本地虚拟路径。
    let remote_path = paths::to_remote(&folder.remote_path, &log.path);

    if log.file_type == file_type::DIR {
        let operation = if log.opt == opt::NONE {
            opt::CREATE
        } else {
            log.opt
        };
        let src = if operation == opt::RENAME || operation == opt::MOVE {
            remote_src(folder, log.src.as_deref())
        } else {
            String::new()
        };
        let body = serde_json::json!({
            "id": nas_id,
            "folder_id": folder.id,
            "dir_id": parent_nas,
            "name": log.name,
            "path": remote_path,
            "hash": log.hash.clone().unwrap_or_default(),
            "size": log.size,
            "modify_time": log.modify_time,
            "type": file_type::DIR,
            "kind": kind::NONE,
            "opt": operation,
            "src": src,
            "ver": log.ver,
        });
        let remote_id = api::sync_by_file(http, info, &body).await?;
        if let Some(model) = record {
            if remote_id > 0 {
                db::set_res_nas_id(conn, model.id, remote_id).await?;
            }
            if operation == opt::DELETE {
                db::delete_res(conn, model.id).await?;
            } else {
                db::set_res_scan_one(conn, model.id, scan::NORMAL).await?;
            }
        }
        return Ok(());
    }

    let operation = if log.opt == opt::NONE {
        opt::CREATE
    } else {
        log.opt
    };

    if operation == opt::DELETE {
        if nas_id > 0 {
            let body = serde_json::json!({
                "id": nas_id,
                "folder_id": folder.id,
                "name": log.name,
                "path": remote_path,
                "type": file_type::DOC,
                "opt": opt::DELETE,
                "ver": log.ver,
                "src": "",
            });
            api::sync_by_file(http, info, &body).await?;
        }
        if let Some(model) = record {
            db::delete_res(conn, model.id).await?;
        }
        return Ok(());
    }

    if operation == opt::RENAME || operation == opt::MOVE {
        // 更名和移动不上传文件内容，只提交新路径和来源路径，由服务端调整。
        let body = serde_json::json!({
            "id": nas_id,
            "folder_id": folder.id,
            "dir_id": parent_nas,
            "name": log.name,
            "path": remote_path,
            "hash": log.hash.clone().unwrap_or_default(),
            "size": log.size,
            "modify_time": log.modify_time,
            "type": file_type::DOC,
            "kind": log.kind,
            "opt": operation,
            "src": remote_src(folder, log.src.as_deref()),
            "ver": log.ver,
        });
        let remote_id = api::sync_by_file(http, info, &body).await?;
        if let Some(model) = &record {
            if remote_id > 0 {
                db::set_res_nas_id(conn, model.id, remote_id).await?;
            }
            db::set_res_scan_one(conn, model.id, scan::NORMAL).await?;
        }
        return Ok(());
    }

    let root = paths::native_root(&folder.local_path);
    let local = if let Some(src) = log.src.as_deref().filter(|text| !text.trim().is_empty()) {
        std::path::PathBuf::from(src)
    } else {
        paths::to_native(&root, &log.path)
    };
    if !local.is_file() {
        return Err(AppError::Api(format!("文件不存在: {}", local.display())));
    }

    let operation = if nas_id > 0 && operation == opt::CREATE {
        opt::CHANGE
    } else {
        operation
    };

    // 本地新增或修改时上传文件；其他场景由服务端复制原文件。
    let metadata = tokio::fs::metadata(&local).await.ok();
    let size = metadata
        .as_ref()
        .map(|meta| meta.len() as i64)
        .unwrap_or(log.size);
    let modify_time = metadata
        .as_ref()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0);

    let mut hash = String::new();
    let mut src_name = String::new();
    let mut remote_id = 0i64;
    if operation == opt::CREATE || operation == opt::CHANGE {
        // 文件未被修改时先用日志中的 hash 尝试复用服务端已有文件，
        // 命中则无需计算本地摘要，也无需传输文件内容。
        if let Some(stored) = log
            .hash
            .as_deref()
            .filter(|hash| !hash.is_empty() && log_hash_valid(log, size, modify_time))
        {
            remote_id = reuse_by_hash(
                http,
                info,
                folder.id,
                nas_id,
                parent_nas,
                log,
                stored,
                size,
                operation,
                &remote_path,
            )
            .await?;
            if remote_id > 0 {
                hash = stored.to_string();
            }
        }
        if remote_id == 0 {
            // 回退：重新计算本地摘要，再尝试复用或上传文件内容。
            hash = transfer::sha256_file(&local).await?;
            remote_id = reuse_by_hash(
                http,
                info,
                folder.id,
                nas_id,
                parent_nas,
                log,
                &hash,
                size,
                operation,
                &remote_path,
            )
            .await?;
            if remote_id == 0 {
                src_name = format!("{hash}.nas");
                transfer::upload(http, info, &src_name, &local, &hash, transfer).await?;
            }
        }
    } else {
        hash = transfer::sha256_file(&local).await?;
    }

    if remote_id == 0 {
        let body = serde_json::json!({
            "id": nas_id,
            "folder_id": folder.id,
            "dir_id": parent_nas,
            "name": log.name,
            "path": remote_path,
            "hash": hash,
            "size": size,
            "modify_time": log.modify_time,
            "type": file_type::DOC,
            "kind": log.kind,
            "opt": operation,
            "src": src_name,
            "ver": log.ver,
        });
        remote_id = api::sync_by_file(http, info, &body).await?;
    }

    if let Some(model) = record {
        db::set_res_hash(conn, model.id, &hash).await?;
        if remote_id > 0 {
            db::set_res_nas_id(conn, model.id, remote_id).await?;
        }
        db::set_res_meta(conn, model.id, size, log.modify_time, scan::NORMAL).await?;
    }

    Ok(())
}

/// 日志中的 hash 是否仍对应当前文件：大小与修改时间都未变化。
fn log_hash_valid(log: &nas_log_file::Model, size: i64, modify_time: i64) -> bool {
    log.size == size && normalize_time(log.modify_time) == modify_time
}

/// 按摘要请求服务端复用已有文件，返回复用的文件编号（0 表示未命中）。
#[allow(clippy::too_many_arguments)]
async fn reuse_by_hash(
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder_id: i64,
    nas_id: i64,
    parent_nas: i64,
    log: &nas_log_file::Model,
    hash: &str,
    size: i64,
    operation: i32,
    remote_path: &str,
) -> AppResult<i64> {
    let body = serde_json::json!({
        "id": nas_id,
        "folder_id": folder_id,
        "dir_id": parent_nas,
        "name": log.name,
        "path": remote_path,
        "hash": hash,
        "size": size,
        "modify_time": log.modify_time,
        "type": file_type::DOC,
        "kind": log.kind,
        "opt": operation,
        "ver": log.ver,
    });
    // 服务端已有相同摘要时直接复用，不再调用文件登记接口（与旧客户端一致）。
    api::sync_by_hash(http, info, &body).await
}

async fn get_record(
    conn: &DatabaseConnection,
    log: &nas_log_file::Model,
) -> AppResult<Option<nas_res_file::Model>> {
    if log.res_id > 0 {
        if let Some(model) = nas_res_file::Entity::find_by_id(log.res_id).one(conn).await? {
            return Ok(Some(model));
        }
    }

    Ok(db::find_res_by_path(conn, log.folder_id, &log.path).await?)
}

async fn parent_nas(
    conn: &DatabaseConnection,
    root_res: &nas_res_file::Model,
    dir_id: i64,
) -> AppResult<i64> {
    if dir_id > NORMAL_ID {
        if let Some(parent) = nas_res_file::Entity::find_by_id(dir_id).one(conn).await? {
            if parent.nas_id > 0 {
                return Ok(parent.nas_id);
            }
        }
    }

    Ok(root_res.nas_id)
}

#[cfg(test)]
mod tests {
    use super::remote_src;
    use crate::sync::model::{
        boolean, css, dss, feq_type, row_status, sync_mode, watch,
    };
    use crate::db::nas_cfg_folder;

    fn folder() -> nas_cfg_folder::Model {
        nas_cfg_folder::Model {
            id: 1,
            terminal_id: 1,
            name: "测试目录".to_string(),
            local_path: "D:/nas".to_string(),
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
            auto_clean: boolean::NO,
            keep_days: 0,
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

    #[test]
    fn converts_virtual_and_absolute_sources_to_remote() {
        let folder = folder();
        assert_eq!(remote_src(&folder, None), "");
        assert_eq!(
            remote_src(&folder, Some("nas:/照片/a.txt")),
            "/Public/照片/a.txt"
        );
        assert_eq!(
            remote_src(&folder, Some("D:/nas/照片/a.txt")),
            "/Public/照片/a.txt"
        );
        assert_eq!(remote_src(&folder, Some("E:/outside/a.txt")), "E:/outside/a.txt");
    }
}
