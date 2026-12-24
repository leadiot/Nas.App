use crate::db::{self, nas_cfg_folder, nas_res_file};
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::sync::filter::{self, Filter};
use crate::sync::model::{
    DEFAULT_VER, NORMAL_ID, allows_upload, boolean, direction, file_type, kind, opt, scan, source,
};
use crate::sync::paths;
use sea_orm::{ConnectionTrait, DatabaseConnection, TransactionTrait};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

/// 单次局部扫描最多处理的目录数量，超过后回退整树扫描。
const MAX_DIR_SCANS: usize = 32;
/// 扫描写库的单批提交条数：兼顾提交次数与写锁持有时间。
const WRITE_CHUNK: usize = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapEntry {
    pub size: i64,
    pub modify_time: i64,
    pub is_dir: bool,
}

/// 目录快照，键为虚拟路径；使用有序表便于按目录前缀取子树。
pub type Snapshot = BTreeMap<String, SnapEntry>;

/// 递归生成目录快照，键为虚拟路径。
///
/// 返回快照与本次扫描中读取失败的目录虚拟路径列表；失败目录的子树不会出现在快照中，
/// 交由调用方标记为 ERROR，避免被误判为本地删除。
pub fn build_snapshot(
    root: &Path,
    filter: &Filter,
    log_scope: Option<&str>,
) -> (Snapshot, Vec<String>) {
    let mut snapshot = Snapshot::new();
    snapshot.insert(
        paths::VIRTUAL_TAG.to_string(),
        SnapEntry {
            size: 0,
            modify_time: 0,
            is_dir: true,
        },
    );
    let (tree, failed) = scan_tree(root, "", filter, log_scope);
    snapshot.extend(tree);

    (snapshot, failed)
}

/// 递归扫描指定目录，返回其下条目的快照（不含起始目录自身），
/// 以及读取失败的目录虚拟路径列表。
fn scan_tree(
    start: &Path,
    start_relative: &str,
    filter: &Filter,
    log_scope: Option<&str>,
) -> (Snapshot, Vec<String>) {
    let mut snapshot = Snapshot::new();
    let mut failed: Vec<String> = Vec::new();
    let mut stack: Vec<(PathBuf, String)> = vec![(start.to_path_buf(), start_relative.to_string())];
    let mut visited: HashSet<PathBuf> = HashSet::new();
    while let Some((dir, relative_dir)) = stack.pop() {
        // `.nas` 为客户端自身的临时、备份与回收目录，不参与扫描。
        if paths::is_nas_path(&dir) {
            continue;
        }
        // 通过规范路径去重，避免目录联接（junction）导致循环扫描。
        let key = std::fs::canonicalize(&dir).unwrap_or_else(|_| dir.clone());
        if !visited.insert(key) {
            if let Some(scope) = log_scope {
                logger::warn(
                    scope,
                    format!("跳过重复目录：{}（可能存在链接循环）", dir.display()),
                );
            }
            continue;
        }

        if let Some(scope) = log_scope {
            logger::debug(
                scope,
                format!(
                    "本地扫描目录：{}（{}）",
                    paths::to_virtual(&relative_dir),
                    dir.display()
                ),
            );
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(error) => {
                if let Some(scope) = log_scope {
                    logger::warn(
                        scope,
                        format!("本地目录读取失败：{}（{error}）", dir.display()),
                    );
                }
                failed.push(paths::to_virtual(&relative_dir));
                continue;
            }
        };
        let mut items: Vec<_> = entries.flatten().collect();
        items.sort_by_key(|entry| entry.file_name());

        for entry in items {
            let name = entry.file_name().to_string_lossy().to_string();
            let path = entry.path();
            // 与 paths::is_nas_path 一致按大小写不敏感匹配，命中后不再读取元数据。
            if name.eq_ignore_ascii_case(".nas") {
                continue;
            }

            let Ok(metadata) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            // 跳过符号链接和目录联接（junction），避免扫描到工作目录之外或形成循环。
            if metadata.file_type().is_symlink()
                || (metadata.is_dir() && std::fs::read_link(&path).is_ok())
            {
                if let Some(scope) = log_scope {
                    logger::warn(scope, format!("跳过链接目录：{}", path.display()));
                }
                continue;
            }
            if filter::is_system_file(&path, &name) {
                continue;
            }

            let relative = if relative_dir.is_empty() {
                name.clone()
            } else {
                format!("{relative_dir}/{name}")
            };
            let virtual_path = paths::to_virtual(&relative);

            if metadata.is_dir() {
                if !filter.accepts_dir(&relative) {
                    continue;
                }
                snapshot.insert(
                    virtual_path,
                    SnapEntry {
                        size: 0,
                        // 与文件一致记录真实修改时间，上传日志中的 modify_time 才能反映最后修改时间
                        modify_time: modified(&metadata),
                        is_dir: true,
                    },
                );
                stack.push((path, relative));
            } else {
                let size = metadata.len() as i64;
                if !filter.is_accept(&relative_dir, &name, size) {
                    continue;
                }
                snapshot.insert(
                    virtual_path,
                    SnapEntry {
                        size,
                        modify_time: modified(&metadata),
                        is_dir: false,
                    },
                );
            }
        }
    }

    (snapshot, failed)
}

fn modified(metadata: &std::fs::Metadata) -> i64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

/// 下载完成后的快照回写：按磁盘实际状态更新这些虚拟路径及其缺失的父目录。
///
/// 下载写盘不经过文件事件（或被抑制），不回写快照会让下一次增量扫描把刚下载的文件
/// 判为新增并回传，`apply_created` 的台账比对只能兜底，这里让基线本身保持新鲜。
pub fn remember_paths(snapshot: &mut Snapshot, root: &Path, items: &[String]) {
    for path in items {
        let native = paths::to_native(root, path);
        let Ok(metadata) = std::fs::symlink_metadata(&native) else {
            continue;
        };
        snapshot.insert(
            path.clone(),
            SnapEntry {
                size: if metadata.is_dir() {
                    0
                } else {
                    metadata.len() as i64
                },
                modify_time: modified(&metadata),
                is_dir: metadata.is_dir(),
            },
        );

        // 跨目录下载时父目录由 create_dir_all 新建，也要补齐，否则扫描会把它们判为新增目录。
        let mut parent = paths::parent_virtual(path);
        while let Some(dir) = parent {
            if snapshot.contains_key(&dir) {
                break;
            }
            let native = paths::to_native(root, &dir);
            let Ok(meta) = std::fs::symlink_metadata(&native) else {
                break;
            };
            snapshot.insert(
                dir.clone(),
                SnapEntry {
                    size: 0,
                    modify_time: modified(&meta),
                    is_dir: true,
                },
            );
            parent = paths::parent_virtual(&dir);
        }
    }
}

/// 删除比例熔断：至少 10 条记录被判删，且占有效记录数的一半以上才触发。
///
/// 小目录整体删除（例如只有 3 个文件）不应被拦；大目录被误判清空才需要保护。
fn excessive_deletes(deleted: u64, total: u64) -> bool {
    deleted >= 10 && total >= 10 && deleted.saturating_mul(2) >= total
}

/// 本地全量扫描：以磁盘快照与 `nas_res_file` 台账的差集为准，
/// 标记新增/修改/删除并生成上传日志。文件系统只遍历一次，写入按块提交。
pub async fn full_scan(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    filter: &Filter,
) -> AppResult<Snapshot> {
    let root = paths::native_root(&folder.local_path);
    paths::ensure_nas_dirs(&root).ok();

    // 文件系统遍历放在阻塞线程池，随后所有判定都在内存快照上完成。
    let (snapshot, failed) = {
        let root = root.clone();
        let filter = filter.clone();
        tokio::task::spawn_blocking(move || build_snapshot(&root, &filter, Some("扫描")))
            .await
            .map_err(|e| AppError::Api(e.to_string()))?
    };

    // 全量扫描不再依赖 TODO 标记，先把上一轮残留状态复位。
    db::normalize_res_scan(conn, folder.id).await?;

    let models = db::list_res_all(conn, folder.id).await?;
    let mut by_path: HashMap<String, nas_res_file::Model> = models
        .iter()
        .cloned()
        .map(|model| (model.path.clone(), model))
        .collect();

    // 读取失败的目录子树整棵标 ERROR，且不参与删除判定。
    let failed_set: HashSet<String> = failed.iter().cloned().collect();
    let failed_top = collapse_dirs(&failed_set);
    for dir in &failed_top {
        if let Err(error) = db::set_res_scan_subtree(conn, folder.id, dir, scan::ERROR).await {
            logger::error("扫描", format!("标记扫描异常失败：{dir}（{error}）"));
        }
    }
    let in_failed = |path: &str| failed_top.iter().any(|dir| covers(dir, path));

    let mut creates: Vec<(String, SnapEntry)> = Vec::new();
    let mut changes: Vec<(nas_res_file::Model, SnapEntry)> = Vec::new();
    let mut older: Vec<nas_res_file::Model> = Vec::new();
    for (path, entry) in &snapshot {
        if path == paths::VIRTUAL_TAG {
            continue;
        }
        match by_path.get(path) {
            None => creates.push((path.clone(), *entry)),
            Some(model) => {
                // 目录元数据不参与比对；文件 size 与 mtime 都没变即视为未变化，不写库。
                if entry.is_dir
                    || (model.size == entry.size && model.modify_time == entry.modify_time)
                {
                    continue;
                }
                if entry.modify_time > model.modify_time {
                    changes.push((model.clone(), *entry));
                } else {
                    older.push(model.clone());
                }
            }
        }
    }

    let mut deletes: Vec<nas_res_file::Model> = models
        .into_iter()
        .filter(|model| {
            model.path != paths::VIRTUAL_TAG
                && model.dir_id != NORMAL_ID
                && !snapshot.contains_key(&model.path)
                && !paths::is_nas_text(&model.path)
                && !in_failed(&model.path)
                // 被规则排除的台账项只是退出候选集，不是用户删除，不能生成删除日志。
                && filter.accepts_path(
                    &model.path,
                    model.file_type == file_type::DIR,
                    model.size,
                )
        })
        .collect();
    // 删除比例熔断：目录被临时卸载、权限异常或过滤规则改错时，read_dir 可能
    // 成功返回空列表，导致大量历史记录被判为「本地已删除」并上传到云端。
    // 过半记录被判删且达到一定规模时，本轮不上传任何删除操作，宁可漏删不可误删。
    let total = by_path.len() as u64;
    let too_many_deletes = excessive_deletes(deletes.len() as u64, total);
    if too_many_deletes {
        logger::error(
            "扫描",
            format!(
                "目录「{}」本轮 {}/{} 条记录被判为删除，超过半数，已中止删除同步；请检查目录挂载与过滤规则",
                folder.name,
                deletes.len(),
                total
            ),
        );
    }
    // 只有「上传方向 + 完整策略 + 未熔断」才标记删除并生成删除日志。
    let propagate_delete =
        allows_upload(folder.sync) && folder.inc != boolean::YES && !too_many_deletes;

    // 待处理日志键一次性载入，块内入队不再逐条回查。
    let mut pending = db::pending_log_keys(conn, folder.id, direction::UPLOAD).await?;

    // 先建目录再建文件，保证子项能找到父目录编号。
    creates.sort_by_key(|(path, entry)| (entry.is_dir as u8 == 0, path.matches('/').count()));
    for chunk in creates.chunks(WRITE_CHUNK) {
        let txn = conn.begin().await?;
        for (path, entry) in chunk {
            let parent_path =
                paths::parent_virtual(path).unwrap_or_else(|| paths::VIRTUAL_TAG.to_string());
            let parent_id = by_path
                .get(&parent_path)
                .map(|model| model.id)
                .unwrap_or(root_res.id);
            let name = paths::virtual_name(path);
            let model = db::insert_res_file(
                &txn,
                db::NewResFile {
                    folder_id: folder.id,
                    dir_id: parent_id,
                    file_type: if entry.is_dir {
                        file_type::DIR
                    } else {
                        file_type::DOC
                    },
                    kind: if entry.is_dir {
                        kind::NONE
                    } else {
                        filter::kind_of(&name)
                    },
                    name,
                    path: path.clone(),
                    hash: None,
                    size: entry.size,
                    modify_time: entry.modify_time,
                    scan: if in_failed(path) {
                        scan::ERROR
                    } else {
                        scan::CREATE
                    },
                    nas_id: 0,
                    ver: DEFAULT_VER,
                },
            )
            .await?;
            by_path.insert(path.clone(), model.clone());
            if allows_upload(folder.sync) && !in_failed(path) {
                let native = paths::to_native(&root, path);
                enqueue_cached(
                    &txn,
                    folder,
                    &model,
                    opt::CREATE,
                    Some(native.to_string_lossy().to_string()),
                    &mut pending,
                )
                .await?;
            }
        }
        txn.commit().await?;
    }

    for chunk in changes.chunks(WRITE_CHUNK) {
        let txn = conn.begin().await?;
        for (model, entry) in chunk {
            let state = if allows_upload(folder.sync) {
                scan::CHANGE
            } else {
                scan::NORMAL
            };
            db::set_res_meta(&txn, model.id, entry.size, entry.modify_time, state).await?;
            if allows_upload(folder.sync) {
                let native = paths::to_native(&root, &model.path);
                enqueue_cached(
                    &txn,
                    folder,
                    model,
                    opt::CHANGE,
                    Some(native.to_string_lossy().to_string()),
                    &mut pending,
                )
                .await?;
            }
        }
        txn.commit().await?;
    }

    // 本地版本比台账更旧：标记 DOWNLOAD，避免把旧内容覆盖到远端。
    for chunk in older.chunks(WRITE_CHUNK) {
        let txn = conn.begin().await?;
        for model in chunk {
            db::set_res_meta(
                &txn,
                model.id,
                model.size,
                model.modify_time,
                scan::DOWNLOAD,
            )
            .await?;
        }
        txn.commit().await?;
    }

    if propagate_delete {
        // 删除行先标记再入队；上传成功后由 upload 侧物理删行。
        deletes.sort_by(|left, right| left.path.cmp(&right.path));
        for chunk in deletes.chunks(WRITE_CHUNK) {
            let txn = conn.begin().await?;
            for model in chunk {
                db::set_res_scan_one(&txn, model.id, scan::DELETE).await?;
                enqueue_cached(&txn, folder, model, opt::DELETE, None, &mut pending).await?;
            }
            txn.commit().await?;
        }
    }

    logger::info(
        "扫描",
        format!(
            "本地全量扫描完成：{}，共 {} 项",
            folder.name,
            snapshot.len()
        ),
    );

    Ok(snapshot)
}

/// 全量扫描末尾的台账对账：补齐「台账遍历」与「最终快照构建」之间的变化。
///
/// 两次遍历看到的文件状态可能不同：两遍之间新建的文件没有台账记录，删除的文件
/// 台账仍是 NORMAL。若不在本轮落实，下一轮增量只比对快照，会认为没有差异而漏同步。
/// 删除沿用全量扫描的保护策略：`inc` 策略、删除熔断与读取失败目录均不生成删除日志。
#[cfg(test)]
async fn reconcile_snapshot(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root: &Path,
    root_res: &nas_res_file::Model,
    snapshot: &Snapshot,
    filter: &Filter,
    failed: &[String],
    too_many_deletes: bool,
) -> AppResult<()> {
    let mut path_map = snapshot_models(conn, folder).await?;

    // 快照里有、台账里没有：两遍之间新建，补建台账并生成上传日志。
    let mut fresh: Vec<(String, SnapEntry)> = snapshot
        .iter()
        .filter(|(path, _)| !path_map.contains_key(path.as_str()))
        .map(|(path, entry)| (path.clone(), *entry))
        .collect();

    // 读取失败的目录不参与删除判定，保持台账以便下轮恢复。
    let failed_set: HashSet<String> = failed.iter().cloned().collect();
    let failed_top = collapse_dirs(&failed_set);
    let missing: Vec<String> = path_map
        .keys()
        .filter(|path| !snapshot.contains_key(path.as_str()))
        .filter(|path| !failed_top.iter().any(|dir| covers(dir, path)))
        .filter(|path| {
            path_map
                .get(path.as_str())
                .is_some_and(|model| {
                    filter.accepts_path(path, model.file_type == file_type::DIR, model.size)
                })
        })
        .cloned()
        .collect();

    // 与全量扫描保持一致：增量策略不同步删除；本轮已熔断或候选再次过半时不开删除。
    let skip_delete = too_many_deletes
        || excessive_deletes(missing.len() as u64, path_map.len() as u64)
        || !allows_upload(folder.sync)
        || folder.inc == boolean::YES;
    let mut pending = db::pending_log_keys(conn, folder.id, direction::UPLOAD).await?;
    if !skip_delete {
        for path in missing {
            apply_deleted(conn, folder, &mut path_map, &path, &mut pending).await?;
        }
    }

    // 先建目录再建文件，保证 apply_created 能找到 parent_id。
    fresh.sort_by_key(|(path, entry)| (entry.is_dir as u8 == 0, path.matches('/').count()));
    for (path, entry) in fresh {
        apply_created(
            conn,
            folder,
            root,
            &mut path_map,
            root_res,
            &path,
            entry,
            &mut pending,
        )
        .await?;
    }

    Ok(())
}

/// 整树增量扫描：重新生成完整快照后比对差异。
pub async fn incremental(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    filter: &Filter,
    snapshot: &mut Snapshot,
    hints: &[(String, String)],
) -> AppResult<()> {
    let root = paths::native_root(&folder.local_path);
    let (mut next, failed) = {
        let root = root.clone();
        let filter = filter.clone();
        tokio::task::spawn_blocking(move || build_snapshot(&root, &filter, Some("扫描")))
            .await
            .map_err(|e| AppError::Api(e.to_string()))?
    };

    apply_diff(
        conn,
        folder,
        &root,
        root_res,
        snapshot,
        &next,
        hints,
        "本地增量扫描",
        &failed,
    )
    .await?;
    // 扫描失败的目录保留旧快照子树，维持比对基线，等下次扫描恢复。
    preserve_failed(&mut next, snapshot, &failed);
    *snapshot = next;
    logger::info("扫描", format!("本地增量扫描完成：{}", folder.name));

    Ok(())
}

/// 局部增量扫描：只重建事件涉及的目录子树，降低大目录持续写入时的扫描开销。
pub async fn incremental_dirs(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    filter: &Filter,
    snapshot: &mut Snapshot,
    dirs: &HashSet<String>,
    hints: &[(String, String)],
) -> AppResult<()> {
    let root = paths::native_root(&folder.local_path);
    // 根目录变化或路径无法解析时，局部扫描没有意义，直接整树增量。
    if dirs.is_empty() || dirs.contains(paths::VIRTUAL_TAG) {
        return incremental(conn, folder, root_res, filter, snapshot, hints).await;
    }

    let dirs: Vec<String> = collapse_dirs(dirs)
        .into_iter()
        .filter(|dir| !paths::is_nas_path(Path::new(dir)))
        .collect();
    if dirs.is_empty() {
        return Ok(());
    }
    let covered: usize = dirs.iter().map(|dir| subtree(snapshot, dir).len()).sum();
    // 变化目录过多或覆盖快照比例过高时，整树扫描更划算。
    if dirs.len() > MAX_DIR_SCANS || covered * 5 > snapshot.len() {
        logger::info(
            "扫描",
            format!(
                "变化目录 {} 个、覆盖 {covered} 项，回退整树增量扫描",
                dirs.len()
            ),
        );
        return incremental(conn, folder, root_res, filter, snapshot, hints).await;
    }

    // 只扫描变化目录的子树，其他目录沿用快照。
    let mut next = Snapshot::new();
    let mut failed: Vec<String> = Vec::new();
    for dir in &dirs {
        let native = paths::to_native(&root, dir);
        if !native.is_dir() {
            continue;
        }
        next.insert(
            dir.clone(),
            SnapEntry {
                size: 0,
                modify_time: 0,
                is_dir: true,
            },
        );
        let start = native;
        let relative = virtual_relative(dir).to_string();
        let filter = filter.clone();
        let (scanned, dir_failed) = tokio::task::spawn_blocking(move || {
            scan_tree(&start, &relative, &filter, Some("扫描"))
        })
        .await
        .map_err(|e| AppError::Api(e.to_string()))?;
        next.extend(scanned);
        failed.extend(dir_failed);
    }

    // 只针对变化目录的旧子树判断删除，避免读取失败被误判为全局删除。
    let mut old = Snapshot::new();
    for dir in &dirs {
        for (path, entry) in subtree(snapshot, dir) {
            old.insert(path.clone(), *entry);
        }
    }

    apply_diff(
        conn,
        folder,
        &root,
        root_res,
        &old,
        &next,
        hints,
        "本地局部增量扫描",
        &failed,
    )
    .await?;

    // 清除变化目录的旧子树并用新结果替换；扫描失败的目录保留旧快照基线。
    let failed_set: HashSet<String> = failed.iter().cloned().collect();
    let failed_top = collapse_dirs(&failed_set);
    for dir in &dirs {
        let prefix = child_prefix(dir);
        snapshot.retain(|path, _| {
            if failed_top.iter().any(|d| covers(d, path)) {
                return true;
            }
            path != dir && !path.starts_with(&prefix)
        });
    }
    snapshot.extend(next);

    logger::info(
        "扫描",
        format!(
            "本地局部增量扫描完成：{}（{} 个目录）",
            folder.name,
            dirs.len()
        ),
    );

    Ok(())
}

/// 虚拟路径去掉根前缀后的相对路径。
fn virtual_relative(virtual_path: &str) -> &str {
    virtual_path
        .strip_prefix(paths::VIRTUAL_TAG)
        .unwrap_or(virtual_path)
        .trim_matches('/')
}

/// 子路径前缀：`nas:/a` 转 `nas:/a/`。
fn child_prefix(dir: &str) -> String {
    if dir.ends_with('/') {
        dir.to_string()
    } else {
        format!("{dir}/")
    }
}

/// 折叠嵌套目录，只保留最上层的变化目录。
fn collapse_dirs(dirs: &HashSet<String>) -> Vec<String> {
    let mut sorted: Vec<&String> = dirs.iter().collect();
    sorted.sort_by_key(|dir| dir.matches('/').count());

    let mut result: Vec<String> = Vec::new();
    for dir in sorted {
        if result.iter().any(|kept| covers(kept, dir)) {
            continue;
        }
        result.push(dir.clone());
    }

    result
}

/// 判断 `child` 是否等于 `parent` 或位于其下。
fn covers(parent: &str, child: &str) -> bool {
    child == parent || child.starts_with(&child_prefix(parent))
}

/// 取快照中某个目录及其子孙条目。
fn subtree<'a>(snapshot: &'a Snapshot, dir: &str) -> Vec<(&'a String, &'a SnapEntry)> {
    let prefix = child_prefix(dir);
    snapshot
        .range(dir.to_string()..)
        .take_while(|(path, _)| {
            let path = path.as_str();
            path == dir || path.starts_with(&prefix)
        })
        .map(|(path, entry)| (path, entry))
        .collect()
}

/// 把扫描失败目录的旧子树保留到目标快照，维持下次增量的比对基线。
fn preserve_failed(target: &mut Snapshot, baseline: &Snapshot, failed: &[String]) {
    let set: HashSet<String> = failed.iter().cloned().collect();
    for dir in collapse_dirs(&set) {
        for (path, entry) in subtree(baseline, &dir) {
            target.insert(path.clone(), *entry);
        }
    }
}

/// 比对旧快照与重新扫描结果，处理新增、修改、删除与重命名。
/// `hints` 为文件事件提供的重命名对，优先于元数据启发式配对。
#[allow(clippy::too_many_arguments)]
async fn apply_diff(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root: &Path,
    root_res: &nas_res_file::Model,
    old: &Snapshot,
    next: &Snapshot,
    hints: &[(String, String)],
    label: &str,
    failed_dirs: &[String],
) -> AppResult<()> {
    // 扫描读不到的目录：标记为 ERROR 并从删除判定中排除，
    // 避免权限不足 / 临时不可用被误判为本地删除而触发远端删除。
    let failed_set: HashSet<String> = failed_dirs.iter().cloned().collect();
    let failed_top = collapse_dirs(&failed_set);
    for dir in &failed_top {
        if let Err(e) = db::set_res_scan_subtree(conn, folder.id, dir, scan::ERROR).await {
            logger::error("扫描", format!("标记扫描异常失败：{dir}（{e}）"));
        }
    }

    let mut created: Vec<(String, SnapEntry)> = Vec::new();
    let mut changed: Vec<(String, SnapEntry)> = Vec::new();
    let mut deleted: Vec<(String, SnapEntry)> = Vec::new();

    for (path, entry) in next {
        match old.get(path) {
            None => created.push((path.clone(), *entry)),
            Some(previous)
                if previous.size != entry.size || previous.modify_time != entry.modify_time =>
            {
                if !entry.is_dir {
                    changed.push((path.clone(), *entry));
                }
            }
            _ => {}
        }
    }
    for (path, entry) in old.iter() {
        if !next.contains_key(path) {
            // 落在扫描失败目录子树下的条目不判删除，已在上方标记为 ERROR。
            if failed_top.iter().any(|d| covers(d, path)) {
                continue;
            }
            deleted.push((path.clone(), *entry));
        }
    }

    let mut used: HashSet<usize> = HashSet::new();
    let mut renames: Vec<(String, String, SnapEntry)> = Vec::new();
    let mut fresh: Vec<(String, SnapEntry)> = Vec::new();
    let mut hinted: HashSet<String> = HashSet::new();

    // 优先采用文件事件给出的明确重命名对，尤其是目录改名。
    for (old_hint, new_hint) in hints {
        if hinted.contains(new_hint) {
            continue;
        }
        let Some((_, entry)) = created.iter().find(|(path, _)| path == new_hint) else {
            continue;
        };
        let index = deleted
            .iter()
            .enumerate()
            .find_map(|(index, (path, old_entry))| {
                if used.contains(&index) || path != old_hint || old_entry.is_dir != entry.is_dir {
                    return None;
                }
                Some(index)
            });
        let Some(index) = index else {
            continue;
        };
        let old_entry = deleted[index].1;
        // 文件内容或时间也变化时不按纯重命名处理，交给快照逻辑生成修改或新增。
        if !entry.is_dir
            && (old_entry.size != entry.size || old_entry.modify_time != entry.modify_time)
        {
            continue;
        }
        used.insert(index);
        hinted.insert(new_hint.clone());
        renames.push((old_hint.clone(), new_hint.clone(), *entry));
    }

    // 重命名配对按 (是否目录, 大小, 修改时间) 建索引，避免 O(新增×删除) 双循环。
    let mut pair_index: HashMap<(bool, i64, i64), VecDeque<usize>> = HashMap::new();
    for (index, (_, old_entry)) in deleted.iter().enumerate() {
        pair_index
            .entry((old_entry.is_dir, old_entry.size, old_entry.modify_time))
            .or_default()
            .push_back(index);
    }

    for (new_path, entry) in created {
        if hinted.contains(&new_path) {
            continue;
        }
        let mut paired = false;
        if let Some(queue) = pair_index.get_mut(&(entry.is_dir, entry.size, entry.modify_time)) {
            while let Some(index) = queue.pop_front() {
                if used.contains(&index) {
                    continue;
                }
                used.insert(index);
                renames.push((deleted[index].0.clone(), new_path.clone(), entry));
                paired = true;
                break;
            }
        }
        if !paired {
            fresh.push((new_path, entry));
        }
    }

    let mut path_map = snapshot_models(conn, folder).await?;
    logger::info(
        "扫描",
        format!(
            "{label}：新增 {}，修改 {}，删除 {}，重命名 {}",
            fresh.len(),
            changed.len(),
            deleted.len(),
            renames.len()
        ),
    );

    // 待处理日志键一次性载入，块内入队不再逐条回查。
    let mut pending = db::pending_log_keys(conn, folder.id, direction::UPLOAD).await?;

    let deleted_paths: Vec<String> = deleted
        .iter()
        .enumerate()
        .filter(|(index, _)| !used.contains(index))
        .map(|(_, (path, _))| path.clone())
        .collect();
    for chunk in deleted_paths.chunks(WRITE_CHUNK) {
        let txn = conn.begin().await?;
        for path in chunk {
            apply_deleted(&txn, folder, &mut path_map, path, &mut pending).await?;
        }
        txn.commit().await?;
    }

    // 目录重命名会级联更新整棵子树，单条重命名独占一个事务。
    for (old_path, new_path, entry) in renames {
        let txn = conn.begin().await?;
        apply_rename(
            &txn,
            folder,
            &mut path_map,
            &old_path,
            &new_path,
            entry,
            &mut pending,
        )
        .await?;
        txn.commit().await?;
    }

    fresh.sort_by_key(|(path, entry)| (entry.is_dir as u8 == 0, path.matches('/').count()));
    for chunk in fresh.chunks(WRITE_CHUNK) {
        let txn = conn.begin().await?;
        for (path, entry) in chunk {
            apply_created(
                &txn,
                folder,
                root,
                &mut path_map,
                root_res,
                path,
                *entry,
                &mut pending,
            )
            .await?;
        }
        txn.commit().await?;
    }

    for chunk in changed.chunks(WRITE_CHUNK) {
        let txn = conn.begin().await?;
        for (path, entry) in chunk {
            if let Some(model) = path_map.get(path) {
                let native = paths::to_native(root, path);
                db::set_res_meta(&txn, model.id, entry.size, entry.modify_time, scan::CHANGE)
                    .await?;
                if allows_upload(folder.sync) {
                    enqueue_cached(
                        &txn,
                        folder,
                        model,
                        opt::CHANGE,
                        Some(native.to_string_lossy().to_string()),
                        &mut pending,
                    )
                    .await?;
                }
            }
        }
        txn.commit().await?;
    }

    Ok(())
}

/// 目录下全部资源记录，键为虚拟路径；差异比较前一次载入，避免逐条回查。
async fn snapshot_models(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
) -> AppResult<HashMap<String, nas_res_file::Model>> {
    let mut map = HashMap::new();
    for model in db::list_res_all(conn, folder.id).await? {
        map.insert(model.path.clone(), model);
    }

    Ok(map)
}

async fn apply_deleted<C>(
    conn: &C,
    folder: &nas_cfg_folder::Model,
    path_map: &mut HashMap<String, nas_res_file::Model>,
    path: &str,
    pending: &mut HashSet<(i64, i32)>,
) -> AppResult<()>
where
    C: ConnectionTrait,
{
    let model = path_map.remove(path);
    if !allows_upload(folder.sync) {
        return Ok(());
    }
    let Some(model) = model else {
        return Ok(());
    };

    // 删除先统一入日志队列，是否真正上传由上传阶段按同步策略判断。
    enqueue_cached(conn, folder, &model, opt::DELETE, None, pending).await?;
    logger::info("扫描", format!("发现本地删除：{path}（已加入上传队列）"));

    Ok(())
}

async fn apply_created<C>(
    conn: &C,
    folder: &nas_cfg_folder::Model,
    root: &Path,
    path_map: &mut HashMap<String, nas_res_file::Model>,
    root_res: &nas_res_file::Model,
    path: &str,
    entry: SnapEntry,
    pending: &mut HashSet<(i64, i32)>,
) -> AppResult<()>
where
    C: ConnectionTrait,
{
    let parent_path = paths::parent_virtual(path).unwrap_or_else(|| paths::VIRTUAL_TAG.to_string());
    let parent_id = path_map
        .get(&parent_path)
        .map(|model| model.id)
        .unwrap_or(root_res.id);
    let name = paths::virtual_name(path);

    if let Some(model) = path_map.get(path) {
        // 台账已存在且磁盘元数据未变：典型是刚下载完的文件，扫描快照落后于台账，
        // 不能据此再上传一次。与 full_scan 的判定保持一致，只有 size 或修改时间变化才算本地修改。
        if !entry.is_dir && model.size == entry.size && model.modify_time == entry.modify_time {
            db::set_res_scan_one(conn, model.id, scan::NORMAL).await?;
            return Ok(());
        }
        if !entry.is_dir {
            db::set_res_meta(conn, model.id, entry.size, entry.modify_time, scan::CHANGE).await?;
        }
        if allows_upload(folder.sync) {
            let native = paths::to_native(root, path);
            enqueue_cached(
                conn,
                folder,
                model,
                opt::CHANGE,
                Some(native.to_string_lossy().to_string()),
                pending,
            )
            .await?;
        }
        return Ok(());
    }

    let model = db::insert_res_file(
        conn,
        db::NewResFile {
            folder_id: folder.id,
            dir_id: parent_id,
            file_type: if entry.is_dir {
                file_type::DIR
            } else {
                file_type::DOC
            },
            kind: if entry.is_dir {
                kind::NONE
            } else {
                filter::kind_of(&name)
            },
            name,
            path: path.to_string(),
            hash: None,
            size: entry.size,
            modify_time: entry.modify_time,
            scan: scan::CREATE,
            nas_id: 0,
            ver: DEFAULT_VER,
        },
    )
    .await?;
    path_map.insert(path.to_string(), model.clone());

    if allows_upload(folder.sync) {
        let native = paths::to_native(root, path);
        enqueue_cached(
            conn,
            folder,
            &model,
            opt::CREATE,
            Some(native.to_string_lossy().to_string()),
            pending,
        )
        .await?;
    }

    Ok(())
}

async fn apply_rename<C>(
    conn: &C,
    folder: &nas_cfg_folder::Model,
    path_map: &mut HashMap<String, nas_res_file::Model>,
    old_path: &str,
    new_path: &str,
    entry: SnapEntry,
    pending: &mut HashSet<(i64, i32)>,
) -> AppResult<()>
where
    C: ConnectionTrait,
{
    let Some(mut model) = path_map.remove(old_path) else {
        return Ok(());
    };
    let parent_path =
        paths::parent_virtual(new_path).unwrap_or_else(|| paths::VIRTUAL_TAG.to_string());
    let parent_id = path_map
        .get(&parent_path)
        .map(|item| item.id)
        .unwrap_or(NORMAL_ID);
    let name = paths::virtual_name(new_path);

    db::set_res_parent(conn, model.id, parent_id, &name, new_path).await?;
    path_map.insert(new_path.to_string(), model.clone());

    if entry.is_dir {
        let prefix = format!("{old_path}/");
        let descendants: Vec<(String, nas_res_file::Model)> = path_map
            .iter()
            .filter(|(path, _)| path.starts_with(&prefix))
            .map(|(path, item)| (path.clone(), item.clone()))
            .collect();
        for (path, mut child) in descendants {
            let suffix = &path[prefix.len()..];
            let updated = format!("{new_path}/{suffix}");
            let child_name = paths::virtual_name(&updated);
            db::set_res_parent(conn, child.id, model.id, &child_name, &updated).await?;
            child.dir_id = model.id;
            child.name = child_name;
            child.path = updated.clone();
            path_map.remove(&path);
            path_map.insert(updated, child);
        }
    }

    if allows_upload(folder.sync) {
        // 父目录相同为更名，否则为移动；src 保存旧虚拟路径，上传时转换为远端路径。
        let operation = if paths::parent_virtual(old_path) == paths::parent_virtual(new_path) {
            opt::RENAME
        } else {
            opt::MOVE
        };
        model.dir_id = parent_id;
        model.name = name;
        model.path = new_path.to_string();
        enqueue_cached(
            conn,
            folder,
            &model,
            operation,
            Some(old_path.to_string()),
            pending,
        )
        .await?;
    }

    Ok(())
}

/// 入队去重后写入上传日志，目录同步与相册备份共用。
pub(crate) async fn enqueue_one<C>(
    conn: &C,
    folder: &nas_cfg_folder::Model,
    model: &nas_res_file::Model,
    operation: i32,
    src: Option<String>,
) -> AppResult<()>
where
    C: ConnectionTrait,
{
    if db::has_pending_log(conn, folder.id, direction::UPLOAD, model.id, operation).await? {
        return Ok(());
    }

    enqueue_cached(conn, folder, model, operation, src, &mut HashSet::new()).await
}

/// 用预载的待处理键去重后写入日志，供块事务内的批量入队使用。
async fn enqueue_cached<C>(
    conn: &C,
    folder: &nas_cfg_folder::Model,
    model: &nas_res_file::Model,
    operation: i32,
    src: Option<String>,
    pending: &mut HashSet<(i64, i32)>,
) -> AppResult<()>
where
    C: ConnectionTrait,
{
    if !pending.insert((model.id, operation)) {
        return Ok(());
    }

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
            opt: operation,
            dir: direction::UPLOAD,
            src,
            source: source::SYSTEM,
            remark: None,
            ver: model.ver,
        },
    )
    .await?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(size: i64) -> SnapEntry {
        SnapEntry {
            size,
            modify_time: 0,
            is_dir: false,
        }
    }

    #[test]
    fn folds_nested_change_dirs() {
        let dirs: HashSet<String> = ["nas:/a", "nas:/a/b", "nas:/c"]
            .into_iter()
            .map(str::to_string)
            .collect();

        let mut folded = collapse_dirs(&dirs);
        folded.sort();
        assert_eq!(folded, vec!["nas:/a".to_string(), "nas:/c".to_string()]);
    }

    #[test]
    fn covers_only_descendants() {
        assert!(covers("nas:/a", "nas:/a/b"));
        assert!(!covers("nas:/a", "nas:/ab"));
        assert!(!covers("nas:/a", "nas:/"));
    }

    #[test]
    fn takes_directory_subtree_from_snapshot() {
        let mut snapshot = Snapshot::new();
        snapshot.insert(
            "nas:/a".to_string(),
            SnapEntry {
                size: 0,
                modify_time: 0,
                is_dir: true,
            },
        );
        snapshot.insert("nas:/a/b.txt".to_string(), entry(1));
        snapshot.insert("nas:/ab".to_string(), entry(2));

        let paths: Vec<&str> = subtree(&snapshot, "nas:/a")
            .iter()
            .map(|(path, _)| path.as_str())
            .collect();
        assert_eq!(paths, vec!["nas:/a", "nas:/a/b.txt"]);
    }

    #[test]
    fn remembers_downloaded_paths_and_missing_parents() {
        let root = std::env::temp_dir().join("nas-local-remember-test");
        let _ = std::fs::remove_dir_all(&root);
        let nested = root.join("a").join("b");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("x.txt"), b"hello").unwrap();

        let mut snapshot = Snapshot::new();
        snapshot.insert(
            paths::VIRTUAL_TAG.to_string(),
            SnapEntry {
                size: 0,
                modify_time: 0,
                is_dir: true,
            },
        );
        remember_paths(&mut snapshot, &root, &["nas:/a/b/x.txt".to_string()]);

        assert_eq!(
            snapshot.get("nas:/a/b/x.txt").map(|entry| entry.size),
            Some(5)
        );
        // create_dir_all 新建的父目录也要补齐，否则下次扫描会判为新增目录。
        assert!(
            snapshot
                .get("nas:/a/b")
                .map(|entry| entry.is_dir)
                .unwrap_or(false)
        );
        assert!(
            snapshot
                .get("nas:/a")
                .map(|entry| entry.is_dir)
                .unwrap_or(false)
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn guards_against_mass_deletion_but_allows_small_folders() {
        // 小目录整体删除不拦截
        assert!(!excessive_deletes(3, 3));
        assert!(!excessive_deletes(9, 20));
        // 大目录过半被判删时熔断
        assert!(excessive_deletes(10, 20));
        assert!(excessive_deletes(80, 100));
        // 正常少量删除不拦截
        assert!(!excessive_deletes(2, 100));
        // 无记录时不触发
        assert!(!excessive_deletes(0, 0));
    }

    use crate::sync::model::{css, dss, feq_type, row_status, sync_mode, watch};

    async fn test_env(tag: &str) -> (DatabaseConnection, PathBuf) {
        let base = std::env::temp_dir().join(format!(
            "nas-local-reconcile-{tag}-{}-{}",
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

    fn test_folder(base: &Path, inc: i32) -> nas_cfg_folder::Model {
        nas_cfg_folder::Model {
            id: 7,
            terminal_id: 1,
            name: "对账测试".to_string(),
            local_path: base.to_string_lossy().to_string(),
            remote_node: 7,
            remote_path: "/Public".to_string(),
            sync: sync_mode::UPLOAD,
            inc,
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

    async fn test_root(
        conn: &DatabaseConnection,
        folder: &nas_cfg_folder::Model,
    ) -> nas_res_file::Model {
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

    async fn upload_logs(
        conn: &DatabaseConnection,
        folder_id: i64,
    ) -> Vec<db::nas_log_file::Model> {
        db::pending_logs(conn, folder_id, direction::UPLOAD, 200)
            .await
            .expect("list pending uploads")
    }

    #[tokio::test]
    async fn reconcile_adds_file_created_between_ledger_and_snapshot() {
        let (conn, base) = test_env("create").await;
        let folder = test_folder(&base, boolean::NO);
        let root_res = test_root(&conn, &folder).await;
        let root = paths::native_root(&folder.local_path);

        // 台账遍历已过该目录，但快照构建时新文件已落盘。
        std::fs::write(root.join("new.txt"), b"created").expect("write new file");
        let filter = Filter::from_folder(&folder, "");
        let (snapshot, failed) = build_snapshot(&root, &filter, None);

        reconcile_snapshot(&conn, &folder, &root, &root_res, &snapshot, &filter, &failed, false)
            .await
            .expect("reconcile");

        let rows = db::list_res_all(&conn, folder.id)
            .await
            .expect("list ledger");
        let row = rows
            .iter()
            .find(|item| item.path == "nas:/new.txt")
            .expect("new file must enter ledger");
        assert_eq!(row.size, 7);
        assert_eq!(row.file_type, file_type::DOC);
        assert!(
            upload_logs(&conn, folder.id)
                .await
                .iter()
                .any(|log| log.res_id == row.id && log.opt == opt::CREATE),
            "new file must be queued for upload"
        );

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn reconcile_queues_delete_when_file_vanishes_after_ledger_pass() {
        let (conn, base) = test_env("delete").await;
        let folder = test_folder(&base, boolean::NO);
        let root_res = test_root(&conn, &folder).await;
        let root = paths::native_root(&folder.local_path);

        // 台账遍历时文件还在，快照构建时已被人为删除。
        let gone = db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: root_res.id,
                file_type: file_type::DOC,
                kind: kind::NONE,
                name: "gone.txt".to_string(),
                path: "nas:/gone.txt".to_string(),
                hash: None,
                size: 3,
                modify_time: 1000,
                scan: scan::NORMAL,
                nas_id: 9001,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("insert deleted file ledger");

        let filter = Filter::from_folder(&folder, "");
        let (snapshot, failed) = build_snapshot(&root, &filter, None);
        assert!(!snapshot.contains_key("nas:/gone.txt"));

        reconcile_snapshot(&conn, &folder, &root, &root_res, &snapshot, &filter, &failed, false)
            .await
            .expect("reconcile");

        assert!(
            upload_logs(&conn, folder.id)
                .await
                .iter()
                .any(|log| log.res_id == gone.id && log.opt == opt::DELETE),
            "vanished file must be queued for delete"
        );
        // 台账保留到上传阶段处理，不在扫描阶段物理删除。
        assert!(
            db::list_res_all(&conn, folder.id)
                .await
                .expect("list ledger")
                .iter()
                .any(|item| item.id == gone.id)
        );

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn reconcile_respects_delete_policies_and_failed_dirs() {
        let (conn, base) = test_env("policies").await;
        let mut folder = test_folder(&base, boolean::YES);
        let root_res = test_root(&conn, &folder).await;
        let root = paths::native_root(&folder.local_path);

        let gone = db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: root_res.id,
                file_type: file_type::DOC,
                kind: kind::NONE,
                name: "gone.txt".to_string(),
                path: "nas:/gone.txt".to_string(),
                hash: None,
                size: 3,
                modify_time: 1000,
                scan: scan::NORMAL,
                nas_id: 9002,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("insert deleted file ledger");
        let unreadable = db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: root_res.id,
                file_type: file_type::DIR,
                kind: kind::NONE,
                name: "broken".to_string(),
                path: "nas:/broken".to_string(),
                hash: None,
                size: 0,
                modify_time: 0,
                scan: scan::NORMAL,
                nas_id: 9003,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("insert unreadable dir ledger");

        let filter = Filter::from_folder(&folder, "");
        let (snapshot, _) = build_snapshot(&root, &filter, None);
        let failed = vec!["nas:/broken".to_string()];

        // 增量策略：不生成删除日志。
        reconcile_snapshot(&conn, &folder, &root, &root_res, &snapshot, &filter, &failed, false)
            .await
            .expect("reconcile incremental policy");
        assert!(upload_logs(&conn, folder.id).await.is_empty());

        // 全量扫描已熔断：即使切换为完整同步也不再补删除。
        folder.inc = boolean::NO;
        reconcile_snapshot(&conn, &folder, &root, &root_res, &snapshot, &filter, &failed, true)
            .await
            .expect("reconcile fuse");
        assert!(upload_logs(&conn, folder.id).await.is_empty());

        // 正常情况只删 gone.txt，读取失败的目录保留台账。
        reconcile_snapshot(&conn, &folder, &root, &root_res, &snapshot, &filter, &failed, false)
            .await
            .expect("reconcile normal");
        let logs = upload_logs(&conn, folder.id).await;
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].res_id, gone.id);
        assert_eq!(logs[0].opt, opt::DELETE);
        assert_ne!(logs[0].res_id, unreadable.id);

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn full_scan_builds_nested_ledger_once_and_skips_unchanged_writes() {
        let (conn, base) = test_env("full-idempotent").await;
        let folder = test_folder(&base, boolean::NO);
        let root_res = test_root(&conn, &folder).await;
        let root = paths::native_root(&folder.local_path);
        std::fs::create_dir_all(root.join("sub")).expect("create sub dir");
        std::fs::write(root.join("sub").join("a.txt"), b"abc").expect("write file");

        let filter = Filter::from_folder(&folder, "");
        let snapshot = full_scan(&conn, &folder, &root_res, &filter)
            .await
            .expect("首次全量扫描");
        assert!(snapshot.contains_key("nas:/sub/a.txt"));

        let rows = db::list_res_all(&conn, folder.id)
            .await
            .expect("list ledger");
        let sub = rows
            .iter()
            .find(|row| row.path == "nas:/sub")
            .expect("目录台账");
        assert_eq!(sub.dir_id, root_res.id);
        let file = rows
            .iter()
            .find(|row| row.path == "nas:/sub/a.txt")
            .expect("文件台账");
        assert_eq!(file.dir_id, sub.id);
        assert!(
            upload_logs(&conn, folder.id)
                .await
                .iter()
                .any(|log| log.res_id == file.id && log.opt == opt::CREATE)
        );

        // 模拟上传完成：文件状态回到 NORMAL 并记下 update_time。
        db::set_res_scan_one(&conn, file.id, scan::NORMAL)
            .await
            .expect("mark normal");
        let before = db::list_res_all(&conn, folder.id)
            .await
            .expect("list ledger")
            .into_iter()
            .find(|row| row.id == file.id)
            .expect("文件台账")
            .update_time;
        let logs_before = upload_logs(&conn, folder.id).await.len();

        // 第二次扫描：未变化文件不写库、不重复入队。
        full_scan(&conn, &folder, &root_res, &filter)
            .await
            .expect("再次全量扫描");
        let after = db::list_res_all(&conn, folder.id)
            .await
            .expect("list ledger")
            .into_iter()
            .find(|row| row.id == file.id)
            .expect("文件台账")
            .update_time;
        assert_eq!(before, after, "未变化文件不应刷新 update_time");
        assert_eq!(
            upload_logs(&conn, folder.id).await.len(),
            logs_before,
            "未变化文件不应重复入队"
        );

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn full_scan_respects_incremental_delete_policy() {
        let (conn, base) = test_env("full-delete").await;
        let mut folder = test_folder(&base, boolean::YES);
        let root_res = test_root(&conn, &folder).await;
        let gone = db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: root_res.id,
                file_type: file_type::DOC,
                kind: kind::NONE,
                name: "gone.txt".to_string(),
                path: "nas:/gone.txt".to_string(),
                hash: None,
                size: 3,
                modify_time: 1000,
                scan: scan::NORMAL,
                nas_id: 9004,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("insert ledger");

        let filter = Filter::from_folder(&folder, "");
        full_scan(&conn, &folder, &root_res, &filter)
            .await
            .expect("增量策略扫描");
        assert!(
            upload_logs(&conn, folder.id).await.is_empty(),
            "增量策略不应生成删除日志"
        );

        // 切换为完整策略后下一轮补发删除。
        folder.inc = boolean::NO;
        full_scan(&conn, &folder, &root_res, &filter)
            .await
            .expect("完整策略扫描");
        assert!(
            upload_logs(&conn, folder.id)
                .await
                .iter()
                .any(|log| log.res_id == gone.id && log.opt == opt::DELETE),
            "完整策略必须生成删除日志"
        );

        conn.close().await.ok();
        let _ = std::fs::remove_dir_all(&base);
    }
}
