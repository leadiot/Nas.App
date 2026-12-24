use crate::api;
use crate::db::{self, nas_cfg_folder, nas_res_file};
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::session::TerminalInfo;
use crate::sync::filter::{self, Filter};
use crate::sync::model::{
    allows_download, allows_upload, direction, file_type, kind, normalize_time, opt, scan, source,
    DEFAULT_VER, NONE_ID,
};
use crate::sync::paths;
use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use std::collections::{HashMap, HashSet};

const PAGE_LIMIT: u32 = 1000;
const LOG_LIMIT: u32 = 200;
/// 目录/文件分页的最大页数，防止服务端分页异常导致死循环。
const MAX_PAGES: u32 = 1000;
/// 增量日志分页的最大页数。
const LOG_MAX_PAGES: u32 = 500;
/// 扫描写库的单批提交条数，与本地扫描一致。
const WRITE_CHUNK: usize = 200;
/// 每轮并发拉取的目录数；每个目录再并发 dirs/docs 两个请求。
const FETCH_BATCH: usize = 4;

/// 上传/下载两个方向的待处理日志键，扫描期间一次预载，块内入队在内存判重。
struct PendingSets {
    upload: HashSet<(i64, i32)>,
    download: HashSet<(i64, i32)>,
}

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
    let mut visited = HashSet::new();
    // 台账一次载入，upsert 直接内存比对，不再逐条 find_res_child。
    let mut path_map: HashMap<String, nas_res_file::Model> = HashMap::new();
    for model in db::list_res_all(conn, folder.id).await? {
        path_map.insert(model.path.clone(), model);
    }
    // 两个方向的待处理键各预载一次，块内入队不再逐条回查。
    let mut pending = PendingSets {
        upload: db::pending_log_keys(conn, folder.id, direction::UPLOAD).await?,
        download: db::pending_log_keys(conn, folder.id, direction::DOWNLOAD).await?,
    };
    // 待写入条目缓冲：只存父目录编号与路径，不整份克隆父记录；满 WRITE_CHUNK 在事务里 flush。
    let mut buffer: Vec<(i64, String, api::SyncEntry, i32, i32)> = Vec::new();

    while !stack.is_empty() {
        // 每轮取至多 FETCH_BATCH 个目录并发拉取；stack 模式保证父目录已 upsert。
        let mut batch = Vec::new();
        while batch.len() < FETCH_BATCH {
            let Some(parent) = stack.pop() else {
                break;
            };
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
            batch.push(parent);
        }
        if batch.is_empty() {
            break;
        }

        let results = fetch_batch(http, info, batch).await?;
        for (parent, dirs, docs) in results {
            for item in dirs {
                buffer.push((parent.id, parent.path.clone(), item, file_type::DIR, kind::NONE));
            }
            for item in docs {
                let kind_type = filter::kind_of(&item_name(&item));
                buffer.push((parent.id, parent.path.clone(), item, file_type::DOC, kind_type));
            }
        }
        if buffer.len() >= WRITE_CHUNK {
            flush_buffer(conn, folder, filter, &mut path_map, &mut pending, &mut buffer, &mut stack)
                .await?;
        }
    }
    flush_buffer(conn, folder, filter, &mut path_map, &mut pending, &mut buffer, &mut stack).await?;

    Ok(visited.len())
}

/// 并发拉取一批目录的子项：同一目录的 dirs/docs 用 try_join! 并发，目录之间用 JoinSet 并发。
/// 任一目录失败即整体中止，与原先串行处理的错误语义一致。
async fn fetch_batch(
    http: &reqwest::Client,
    info: &TerminalInfo,
    batch: Vec<nas_res_file::Model>,
) -> AppResult<Vec<(nas_res_file::Model, Vec<api::SyncEntry>, Vec<api::SyncEntry>)>> {
    let mut set = tokio::task::JoinSet::new();
    for parent in batch {
        let http = http.clone();
        let info = info.clone();
        set.spawn(async move {
            let (dirs, docs) = tokio::try_join!(
                fetch_dirs(&http, &info, parent.nas_id),
                fetch_docs(&http, &info, parent.nas_id)
            )?;
            Ok::<_, AppError>((parent, dirs, docs))
        });
    }
    let mut results = Vec::new();
    while let Some(joined) = set.join_next().await {
        results.push(joined.map_err(|e| AppError::Api(e.to_string()))??);
    }
    Ok(results)
}

/// 把缓冲的条目按块写入：每块一个事务，块内只做 DB 写入与入队。
/// 目录条目 upsert 成功后压回 stack，等待下一轮拉取。
#[allow(clippy::too_many_arguments)]
async fn flush_buffer(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    filter: &Filter,
    path_map: &mut HashMap<String, nas_res_file::Model>,
    pending: &mut PendingSets,
    buffer: &mut Vec<(i64, String, api::SyncEntry, i32, i32)>,
    stack: &mut Vec<nas_res_file::Model>,
) -> AppResult<()> {
    for chunk in buffer.chunks(WRITE_CHUNK) {
        let txn = conn.begin().await?;
        for (parent_id, parent_path, item, kind_type, kind) in chunk {
            if let Some(model) = upsert(
                &txn,
                folder,
                *parent_id,
                parent_path,
                item,
                *kind_type,
                *kind,
                filter,
                path_map,
                pending,
            )
            .await?
            {
                if *kind_type == file_type::DIR {
                    stack.push(model);
                }
            }
        }
        txn.commit().await?;
    }
    buffer.clear();
    Ok(())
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
            logger::warn(
                "远端",
                format!(
                    "目录分页超过 {MAX_PAGES} 页（已拉取 {} 条），后续子目录本轮未扫描：dir_id={dir_id}",
                    items.len()
                ),
            );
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
            logger::warn(
                "远端",
                format!(
                    "文件分页超过 {MAX_PAGES} 页（已拉取 {} 条），后续文件本轮未扫描：dir_id={dir_id}",
                    items.len()
                ),
            );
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
    parent_path: &str,
    item: &api::SyncEntry,
    name: &str,
) -> String {
    if item.path.trim().is_empty() {
        paths::join_virtual(parent_path, name)
    } else {
        // 服务端路径带有空间目录和同步目录前缀，需先移除再转虚拟路径
        paths::remote_to_virtual(&item.path, &folder.remote_path)
    }
}

#[allow(clippy::too_many_arguments)]
async fn upsert<C>(
    conn: &C,
    folder: &nas_cfg_folder::Model,
    parent_id: i64,
    parent_path: &str,
    item: &api::SyncEntry,
    kind_type: i32,
    kind: i32,
    filter: &Filter,
    path_map: &mut HashMap<String, nas_res_file::Model>,
    pending: &mut PendingSets,
) -> AppResult<Option<nas_res_file::Model>>
where
    C: ConnectionTrait,
{
    let name = item_name(item);
    if name.is_empty() {
        return Ok(None);
    }
    let path = item_path(folder, parent_path, item, &name);
    // `.nas` 属于客户端自身的临时、备份与回收目录，远端返回的对应条目一律忽略。
    if paths::is_nas_text(&path) {
        return Ok(None);
    }
    if kind_type == file_type::DIR && !filter.accepts_path(&path, true, 0) {
        return Ok(None);
    }
    if kind_type == file_type::DOC
        && !filter.is_accept(&relative_dir(&path), &name, item.size)
    {
        return Ok(None);
    }

    let modify_time = normalize_time(item.modify_time);
    // 台账已一次载入，路径唯一，直接内存比对，不再逐条 find_res_child。
    let existing = path_map.get(&path).cloned();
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
                    dir_id: parent_id,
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
            enqueue_download(conn, folder, &model, opt::CREATE, pending).await?;
            model
        }
        Some(mut model) => {
            // nas_id 只在变化时回填，未变化条目不再每次扫描都写库。
            if model.nas_id != item.id {
                db::set_res_nas_id(conn, model.id, item.id).await?;
            }
            let remote_newer = modify_time > model.modify_time + 1;
            let local_newer = model.modify_time > modify_time + 1;

            if remote_newer {
                db::set_res_meta(conn, model.id, item.size, modify_time, scan::DOWNLOAD).await?;
                model.size = item.size;
                model.modify_time = modify_time;
                enqueue_download(conn, folder, &model, opt::CHANGE, pending).await?;
            } else if local_newer && allows_upload(folder.sync) {
                if pending.upload.insert((model.id, opt::CHANGE)) {
                    let native =
                        paths::to_native(&paths::native_root(&folder.local_path), &model.path);
                    db::insert_log_file(
                        conn,
                        db::NewLogFile {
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
                            source: source::SYSTEM,
                            remark: None,
                            ver: model.ver,
                        },
                    )
                    .await?;
                }
            } else if model.size != item.size || model.modify_time != modify_time {
                // 时间一致但元数据不同：对齐台账；完全一致则不写库。
                db::set_res_meta(conn, model.id, item.size, modify_time, scan::NORMAL).await?;
                model.size = item.size;
                model.modify_time = modify_time;
            }

            model.nas_id = item.id;
            model
        }
    };

    path_map.insert(path, model.clone());

    Ok(Some(model))
}

fn relative_dir(path: &str) -> String {
    let parent = paths::parent_virtual(path).unwrap_or_else(|| paths::VIRTUAL_TAG.to_string());
    parent
        .trim_start_matches(paths::VIRTUAL_TAG)
        .trim_matches('/')
        .to_string()
}

async fn enqueue_download<C>(
    conn: &C,
    folder: &nas_cfg_folder::Model,
    model: &nas_res_file::Model,
    operation: i32,
    pending: &mut PendingSets,
) -> AppResult<()>
where
    C: ConnectionTrait,
{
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
    // 预载键内存判重，新建键同步写回集合；与 poll_logs 的做法一致。
    if !pending.download.insert((key, operation)) {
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
            source: source::SYSTEM,
            remark: None,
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
                    source: source::SYSTEM,
                    remark: None,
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
    use super::*;
    use crate::api::SyncEntry;
    use crate::sync::model::{boolean, css, dss, feq_type, row_status, sync_mode, watch, NORMAL_ID};
    use std::path::{Path, PathBuf};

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

    async fn test_env(tag: &str) -> (DatabaseConnection, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "nas-remote-upsert-{tag}-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).expect("create test root");
        let conn = db::init(&base.join(".nas").join("test.db"))
            .await
            .expect("init test database");
        (conn, base)
    }

    fn test_folder(base: &Path) -> nas_cfg_folder::Model {
        nas_cfg_folder::Model {
            id: 7,
            terminal_id: 1,
            name: "远端测试".to_string(),
            local_path: base.to_string_lossy().to_string(),
            remote_node: 7,
            remote_path: "/Public".to_string(),
            sync: sync_mode::BOTH,
            inc: boolean::NO,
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

    async fn test_root(conn: &DatabaseConnection, folder: &nas_cfg_folder::Model) -> nas_res_file::Model {
        db::insert_res_file(
            conn,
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
        .expect("insert root ledger")
    }

    async fn insert_doc(
        conn: &DatabaseConnection,
        folder: &nas_cfg_folder::Model,
        parent_id: i64,
        name: &str,
        size: i64,
        modify_time: i64,
        nas_id: i64,
    ) -> nas_res_file::Model {
        db::insert_res_file(
            conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: parent_id,
                file_type: file_type::DOC,
                kind: kind::NONE,
                name: name.to_string(),
                path: format!("nas:/{name}"),
                hash: None,
                size,
                modify_time,
                scan: scan::NORMAL,
                nas_id,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("insert doc ledger")
    }

    fn pending_sets() -> PendingSets {
        PendingSets {
            upload: HashSet::new(),
            download: HashSet::new(),
        }
    }

    async fn path_map(
        conn: &DatabaseConnection,
        folder_id: i64,
    ) -> HashMap<String, nas_res_file::Model> {
        db::list_res_all(conn, folder_id)
            .await
            .expect("list ledger")
            .into_iter()
            .map(|model| (model.path.clone(), model))
            .collect()
    }

    fn entry(id: i64, name: &str, size: i64, modify_time: i64) -> SyncEntry {
        SyncEntry {
            id,
            name: name.to_string(),
            size,
            modify_time,
            ..Default::default()
        }
    }

    async fn ledger_row(conn: &DatabaseConnection, folder_id: i64, id: i64) -> nas_res_file::Model {
        db::list_res_all(conn, folder_id)
            .await
            .expect("list ledger")
            .into_iter()
            .find(|model| model.id == id)
            .expect("ledger row")
    }

    #[tokio::test]
    async fn upsert_leaves_unchanged_row_untouched() {
        let (conn, base) = test_env("unchanged").await;
        let folder = test_folder(&base);
        let root_res = test_root(&conn, &folder).await;
        let time = 1_000_000_000_000i64;
        let doc = insert_doc(&conn, &folder, root_res.id, "a.txt", 3, time, 9001).await;
        let filter = Filter::from_folder(&folder, "");
        let mut map = path_map(&conn, folder.id).await;
        let mut pending = pending_sets();
        let item = entry(9001, "a.txt", 3, time);

        upsert(
            &conn,
            &folder,
            root_res.id,
            &root_res.path,
            &item,
            file_type::DOC,
            kind::NONE,
            &filter,
            &mut map,
            &mut pending,
        )
            .await
            .expect("upsert unchanged");

        let after = ledger_row(&conn, folder.id, doc.id).await;
        assert_eq!(doc.update_time, after.update_time, "未变化条目不应写库");
        assert_eq!(after.scan, scan::NORMAL);
        assert!(pending.upload.is_empty() && pending.download.is_empty());
        assert!(db::pending_logs(&conn, folder.id, direction::DOWNLOAD, 10)
            .await
            .expect("download logs")
            .is_empty());
        assert!(db::pending_logs(&conn, folder.id, direction::UPLOAD, 10)
            .await
            .expect("upload logs")
            .is_empty());

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn upsert_backfills_nas_id_only_when_changed() {
        let (conn, base) = test_env("backfill").await;
        let folder = test_folder(&base);
        let root_res = test_root(&conn, &folder).await;
        let time = 1_000_000_000_000i64;
        let doc = insert_doc(&conn, &folder, root_res.id, "a.txt", 3, time, 0).await;
        let filter = Filter::from_folder(&folder, "");
        let mut map = path_map(&conn, folder.id).await;
        let mut pending = pending_sets();
        let item = entry(9001, "a.txt", 3, time);

        // nas_id 从 0 回填为 9001。
        upsert(
            &conn,
            &folder,
            root_res.id,
            &root_res.path,
            &item,
            file_type::DOC,
            kind::NONE,
            &filter,
            &mut map,
            &mut pending,
        )
            .await
            .expect("upsert backfill");
        let after = ledger_row(&conn, folder.id, doc.id).await;
        assert_eq!(after.nas_id, 9001);

        // 再次 upsert：nas_id 已一致，不再写库。
        upsert(
            &conn,
            &folder,
            root_res.id,
            &root_res.path,
            &item,
            file_type::DOC,
            kind::NONE,
            &filter,
            &mut map,
            &mut pending,
        )
            .await
            .expect("upsert unchanged");
        let again = ledger_row(&conn, folder.id, doc.id).await;
        assert_eq!(after.update_time, again.update_time, "nas_id 一致后不应再写库");

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn upsert_enqueues_change_for_newer_side() {
        let (conn, base) = test_env("newer").await;
        let folder = test_folder(&base);
        let root_res = test_root(&conn, &folder).await;
        let time = 1_000_000_000_000i64;
        let filter = Filter::from_folder(&folder, "");
        let mut map = path_map(&conn, folder.id).await;
        let mut pending = pending_sets();

        // 远端更新：标记 DOWNLOAD 并生成下载 CHANGE 日志。
        let remote = insert_doc(&conn, &folder, root_res.id, "r.txt", 3, time, 9001).await;
        map.insert(remote.path.clone(), remote.clone());
        let item = entry(9001, "r.txt", 4, time + 2000);
        upsert(
            &conn,
            &folder,
            root_res.id,
            &root_res.path,
            &item,
            file_type::DOC,
            kind::NONE,
            &filter,
            &mut map,
            &mut pending,
        )
            .await
            .expect("upsert remote newer");
        let after = ledger_row(&conn, folder.id, remote.id).await;
        assert_eq!(after.scan, scan::DOWNLOAD);
        assert_eq!(after.size, 4);
        assert_eq!(after.modify_time, time + 2000);
        assert!(pending.download.contains(&(9001, opt::CHANGE)));
        let downloads = db::pending_logs(&conn, folder.id, direction::DOWNLOAD, 10)
            .await
            .expect("download logs");
        assert_eq!(downloads.len(), 1);
        assert_eq!(downloads[0].opt, opt::CHANGE);

        // 本地更新：生成上传 CHANGE 日志。
        let local = insert_doc(&conn, &folder, root_res.id, "l.txt", 3, time + 5000, 9002).await;
        map.insert(local.path.clone(), local.clone());
        let item = entry(9002, "l.txt", 3, time);
        upsert(
            &conn,
            &folder,
            root_res.id,
            &root_res.path,
            &item,
            file_type::DOC,
            kind::NONE,
            &filter,
            &mut map,
            &mut pending,
        )
            .await
            .expect("upsert local newer");
        assert!(pending.upload.contains(&(local.id, opt::CHANGE)));
        let uploads = db::pending_logs(&conn, folder.id, direction::UPLOAD, 10)
            .await
            .expect("upload logs");
        assert_eq!(uploads.len(), 1);
        assert_eq!(uploads[0].res_id, local.id);
        assert_eq!(uploads[0].opt, opt::CHANGE);

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }
}
