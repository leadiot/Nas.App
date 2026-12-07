use crate::api;
use crate::db::{self, nas_cfg_folder, nas_res_file};
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::session::TerminalInfo;
use crate::sync::filter::{self, Filter};
use crate::sync::model::{
    allows_download, allows_upload, direction, file_type, kind, normalize_time, opt, scan,
    DEFAULT_VER, NONE_ID,
};
use crate::sync::paths;
use sea_orm::DatabaseConnection;

const PAGE_LIMIT: u32 = 1000;
const LOG_LIMIT: u32 = 200;
/// 目录/文件分页的最大页数，防止服务端分页异常导致死循环。
const MAX_PAGES: u32 = 1000;
/// 增量日志分页的最大页数。
const LOG_MAX_PAGES: u32 = 500;

/// 解析目录配置对应的远端根目录编号。
pub async fn resolve_root(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &mut nas_cfg_folder::Model,
) -> AppResult<i64> {
    if folder.res_id > 0 {
        return Ok(folder.res_id);
    }

    // 以服务端登记的目录配置为准：编号与远端根目录由服务端维护。
    let configs = api::list_sync_folder_configs(http, info).await?;
    let found = configs
        .iter()
        .find(|item| item.id == folder.id)
        .or_else(|| {
            configs.iter().find(|item| {
                item.remote_path.trim_end_matches('/') == folder.remote_path.trim_end_matches('/')
            })
        })
        .ok_or_else(|| AppError::Api(format!("未在服务端找到同步目录: {}", folder.name)))?;

    if found.res_id <= 0 {
        return Err(AppError::Api(format!("远端目录未就绪: {}", folder.name)));
    }

    if found.id != folder.id {
        db::adopt_sync_folder_ids(conn, folder.id, found.id, found.res_id).await?;
        folder.id = found.id;
    }
    folder.res_id = found.res_id;

    Ok(found.res_id)
}

/// 远端全量扫描，建立本地索引并生成下载任务。
pub async fn full_scan(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    root: &nas_res_file::Model,
    filter: &Filter,
) -> AppResult<()> {
    if root.nas_id <= 0 {
        return Err(AppError::Api("远端根目录编号无效".to_string()));
    }

    logger::info(
        "远端",
        format!("开始远端全量扫描：{}（{}）", folder.name, folder.remote_path),
    );
    let visited = scan_subtree(conn, http, info, folder, filter, root.clone()).await?;

    logger::info(
        "远端",
        format!("远端全量扫描完成：{}，共 {visited} 个目录", folder.name),
    );

    Ok(())
}

/// 从指定远端目录向下扫描整棵子树，返回扫描过的目录数。
///
/// 恢复目录时服务端只在顶层目录写一条日志，子项需要据此补齐为下载任务。
pub async fn scan_subtree(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
    filter: &Filter,
    start: nas_res_file::Model,
) -> AppResult<usize> {
    if start.nas_id <= 0 {
        return Err(AppError::Api(format!("远端目录编号无效：{}", start.path)));
    }

    let mut stack = vec![start];
    let mut visited = std::collections::HashSet::new();
    let mut path_map = std::collections::HashMap::new();
    for model in db::list_res_all(conn, folder.id).await? {
        path_map.insert(model.path, model.id);
    }

    while let Some(parent) = stack.pop() {
        let marker = if parent.nas_id > 0 {
            parent.nas_id
        } else {
            parent.id
        };
        if !visited.insert(marker) {
            continue;
        }

        logger::info(
            "远端",
            format!(
                "远端扫描目录：{}（{}）",
                parent.path,
                paths::to_remote(&folder.remote_path, &parent.path)
            ),
        );

        let dirs = fetch_dirs(http, info, parent.nas_id).await?;
        for item in dirs {
            let name = item_name(&item);
            if name.is_empty() || name == ".nas" {
                continue;
            }
            if let Some(model) = upsert(
                conn,
                folder,
                &parent,
                &item,
                file_type::DIR,
                kind::NONE,
                filter,
                &mut path_map,
            )
            .await?
            {
                stack.push(model);
            }
        }

        let docs = fetch_docs(http, info, parent.nas_id).await?;
        for item in docs {
            let name = item_name(&item);
            if name.is_empty() {
                continue;
            }
            let _ = upsert(
                conn,
                folder,
                &parent,
                &item,
                file_type::DOC,
                filter::kind_of(&name),
                filter,
                &mut path_map,
            )
            .await?;
        }
    }

    Ok(visited.len())
}

async fn fetch_dirs(
    http: &reqwest::Client,
    info: &TerminalInfo,
    dir_id: i64,
) -> AppResult<Vec<api::SyncEntry>> {
    let mut items = Vec::new();
    let mut page = 1u32;
    loop {
        let result = api::sync_remote_dirs(http, info, dir_id, page, PAGE_LIMIT).await?;
        let count = result.items.len();
        items.extend(result.items);
        if count == 0 {
            break;
        }
        if result.total_pages > 0 {
            if (page as i64) >= result.total_pages {
                break;
            }
        } else if count < PAGE_LIMIT as usize {
            // 服务端未返回总页数时，以不满一页作为最后一页。
            break;
        }
        page += 1;
        if page > MAX_PAGES {
            break;
        }
    }

    Ok(items)
}

async fn fetch_docs(
    http: &reqwest::Client,
    info: &TerminalInfo,
    dir_id: i64,
) -> AppResult<Vec<api::SyncEntry>> {
    let mut items = Vec::new();
    let mut page = 1u32;
    loop {
        let result = api::sync_remote_docs(http, info, dir_id, page, PAGE_LIMIT).await?;
        let count = result.items.len();
        items.extend(result.items);
        if count == 0 {
            break;
        }
        if result.total_pages > 0 {
            if (page as i64) >= result.total_pages {
                break;
            }
        } else if count < PAGE_LIMIT as usize {
            // 服务端未返回总页数时，以不满一页作为最后一页。
            break;
        }
        page += 1;
        if page > MAX_PAGES {
            break;
        }
    }

    Ok(items)
}

fn item_name(item: &api::SyncEntry) -> String {
    if !item.name.trim().is_empty() {
        item.name.trim().to_string()
    } else {
        paths::virtual_name(&item.path)
    }
}

fn item_path(
    folder: &nas_cfg_folder::Model,
    parent: &nas_res_file::Model,
    item: &api::SyncEntry,
    name: &str,
) -> String {
    if item.path.trim().is_empty() {
        paths::join_virtual(&parent.path, name)
    } else {
        // 服务端路径带有空间目录和同步目录前缀，需先移除再转虚拟路径
        paths::remote_to_virtual(&item.path, &folder.remote_path)
    }
}

#[allow(clippy::too_many_arguments)]
async fn upsert(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    parent: &nas_res_file::Model,
    item: &api::SyncEntry,
    kind_type: i32,
    kind: i32,
    filter: &Filter,
    path_map: &mut std::collections::HashMap<String, i64>,
) -> AppResult<Option<nas_res_file::Model>> {
    let name = item_name(item);
    if name.is_empty() {
        return Ok(None);
    }
    let path = item_path(folder, parent, item, &name);
    // `.nas` 属于客户端自身的临时、备份与回收目录，远端返回的对应条目一律忽略。
    if paths::is_nas_text(&path) {
        return Ok(None);
    }
    if kind_type == file_type::DOC
        && !filter.is_accept(&relative_dir(&path), &name, item.size)
    {
        return Ok(None);
    }

    let modify_time = normalize_time(item.modify_time);
    let existing = db::find_res_child(conn, folder.id, parent.id, kind_type, &name).await?;
    let model = match existing {
        None => {
            let hash = if item.hash.trim().is_empty() {
                None
            } else {
                Some(item.hash.clone())
            };
            let model = db::insert_res_file(
                conn,
                db::NewResFile {
                    folder_id: folder.id,
                    dir_id: parent.id,
                    file_type: kind_type,
                    kind,
                    name,
                    path: path.clone(),
                    hash,
                    size: item.size,
                    modify_time,
                    scan: scan::NORMAL,
                    nas_id: item.id,
                    ver: item.ver.max(DEFAULT_VER),
                },
            )
            .await?;
            enqueue_download(conn, folder, &model, opt::CREATE).await?;
            model
        }
        Some(mut model) => {
            db::set_res_nas_id(conn, model.id, item.id).await?;
            let remote_newer = modify_time > model.modify_time + 1;
            let local_newer = model.modify_time > modify_time + 1;

            if remote_newer {
                db::set_res_meta(conn, model.id, item.size, modify_time, scan::DOWNLOAD).await?;
                model.size = item.size;
                model.modify_time = modify_time;
                enqueue_download(conn, folder, &model, opt::CHANGE).await?;
            } else if local_newer && allows_upload(folder.sync) {
                let native = paths::to_native(&paths::native_root(&folder.local_path), &model.path);
                let log = db::NewLogFile {
                    folder_id: folder.id,
                    dir_id: model.dir_id,
                    res_id: model.id,
                    name: model.name.clone(),
                    path: model.path.clone(),
                    hash: model.hash.clone(),
                    size: model.size,
                    modify_time: model.modify_time,
                    file_type: model.file_type,
                    kind: model.kind,
                    opt: opt::CHANGE,
                    dir: direction::UPLOAD,
                    src: Some(native.to_string_lossy().to_string()),
                    ver: model.ver,
                };
                if !db::has_pending_log(conn, folder.id, direction::UPLOAD, model.id, opt::CHANGE)
                    .await?
                {
                    db::insert_log_file(conn, log).await?;
                }
            } else {
                db::set_res_meta(conn, model.id, item.size, modify_time, scan::NORMAL).await?;
                model.size = item.size;
                model.modify_time = modify_time;
            }

            model.nas_id = item.id;
            model
        }
    };

    path_map.insert(path, model.id);

    Ok(Some(model))
}

fn relative_dir(path: &str) -> String {
    let parent = paths::parent_virtual(path).unwrap_or_else(|| paths::VIRTUAL_TAG.to_string());
    parent
        .trim_start_matches(paths::VIRTUAL_TAG)
        .trim_matches('/')
        .to_string()
}

async fn enqueue_download(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    model: &nas_res_file::Model,
    operation: i32,
) -> AppResult<()> {
    if !allows_download(folder.sync) {
        return Ok(());
    }
    if paths::is_nas_text(&model.path) {
        return Ok(());
    }
    let key = if model.nas_id > 0 {
        model.nas_id
    } else {
        model.id
    };
    if db::has_pending_log(conn, folder.id, direction::DOWNLOAD, key, operation).await? {
        return Ok(());
    }

    db::insert_log_file(
        conn,
        db::NewLogFile {
            folder_id: folder.id,
            dir_id: model.dir_id,
            res_id: key,
            name: model.name.clone(),
            path: model.path.clone(),
            hash: model.hash.clone(),
            size: model.size,
            modify_time: model.modify_time,
            file_type: model.file_type,
            kind: model.kind,
            opt: operation,
            dir: direction::DOWNLOAD,
            src: None,
            ver: model.ver,
        },
    )
    .await?;

    Ok(())
}

/// 拉取远端增量日志，写入本地下载队列。
pub async fn poll_logs(
    conn: &DatabaseConnection,
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &nas_cfg_folder::Model,
) -> AppResult<()> {
    if !allows_download(folder.sync) {
        return Ok(());
    }

    if folder.log_id <= 0 {
        let latest = api::sync_latest_log_id(http, info, folder.id).await?;
        db::set_folder_log_id(conn, folder.id, latest).await?;
        logger::info("远端", format!("初始化增量游标：{} -> {latest}", folder.name));
        return Ok(());
    }

    let mut inserted = 0usize;
    // `id` 是本次拉取的固定锚点：循环内推进的 cursor 只用于最后写回，
    // 绝不能当成下一页请求参数，否则会漏掉同一游标下的后续分页。
    let anchor = folder.log_id;
    let mut cursor = anchor;
    // 本轮已存在的待处理键预载进内存，逐条判重不再查库；新建的键同步写回集合。
    let mut pending = db::pending_log_keys(conn, folder.id, direction::DOWNLOAD).await?;
    let mut page = 1u32;
    loop {
        if page > LOG_MAX_PAGES {
            // 超限日志本轮不写游标，下一轮仍从 anchor 重拉，避免永久漏同步。
            logger::warn(
                "远端",
                format!("增量日志超过 {LOG_MAX_PAGES} 页，本轮不推进游标：{}", folder.name),
            );
            return Ok(());
        }
        let result = api::sync_logs(http, info, folder.id, anchor, page, LOG_LIMIT).await?;
        if result.items.is_empty() {
            break;
        }
        for item in &result.items {
            if item.folder_id == folder.id {
                cursor = cursor.max(item.id);
                continue;
            }
            let operation = if item.opt > 0 {
                item.opt as i32
            } else {
                opt::CREATE
            };
            // 服务端保证增量日志返回资源 id，直接取用；异常值跳过本条但推进游标，避免卡住增量扫描。
            let remote_id = item.res_id;
            if remote_id <= 0 {
                cursor = cursor.max(item.id);
                continue;
            }
            let path = if item.path.trim().is_empty() {
                paths::remote_to_virtual(&item.src, &folder.remote_path)
            } else {
                paths::remote_to_virtual(&item.path, &folder.remote_path)
            };
            let name = if item.name.trim().is_empty() {
                paths::virtual_name(&path)
            } else {
                item.name.clone()
            };
            // `.nas` 下的变动属于客户端自身，不生成下载任务。
            if paths::is_nas_text(&path) || paths::is_nas_text(&item.src) {
                cursor = cursor.max(item.id);
                continue;
            }
            if !pending.insert((remote_id, operation)) {
                cursor = cursor.max(item.id);
                continue;
            }

            db::insert_log_file(
                conn,
                db::NewLogFile {
                    folder_id: folder.id,
                    dir_id: NONE_ID,
                    res_id: remote_id,
                    name,
                    path,
                    hash: if item.hash.trim().is_empty() {
                        None
                    } else {
                        Some(item.hash.clone())
                    },
                    size: item.size,
                    modify_time: normalize_time(item.modify_time),
                    file_type: if item.file_type == file_type::DIR as i64 {
                        file_type::DIR
                    } else {
                        file_type::DOC
                    },
                    kind: item.kind as i32,
                    opt: operation,
                    dir: direction::DOWNLOAD,
                    src: if item.src.trim().is_empty() {
                        None
                    } else {
                        Some(paths::remote_to_virtual(&item.src, &folder.remote_path))
                    },
                    ver: item.ver,
                },
            )
            .await?;
            inserted += 1;
            cursor = cursor.max(item.id);
        }
        if result.total_pages > 0 && (page as i64) >= result.total_pages {
            break;
        }
        page += 1;
    }

    if cursor != folder.log_id {
        db::set_folder_log_id(conn, folder.id, cursor).await?;
    }

    logger::info(
        "远端",
        format!(
            "远端增量扫描完成：{}，新增 {inserted} 条下载任务，游标 {cursor}",
            folder.name
        ),
    );

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{item_name, relative_dir};
    use crate::api::SyncEntry;

    #[test]
    fn item_name_prefers_trimmed_server_name() {
        let item: SyncEntry = serde_json::from_value(serde_json::json!({
            "name": "  文档.txt  ",
            "path": "/Public/other.txt"
        }))
        .expect("构造同步条目失败");
        assert_eq!(item_name(&item), "文档.txt");
    }

    #[test]
    fn relative_dir_strips_virtual_prefix() {
        assert_eq!(relative_dir("nas:/照片/2026/a.jpg"), "照片/2026");
        assert_eq!(relative_dir("nas:/a.jpg"), "");
    }
}
