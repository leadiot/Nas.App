//! 相册备份：把 MediaStore 的行变化翻译成通用上传队列。
//!
//! 与目录同步的差异在于数据源是数据库行而不是文件树，因此不复用 `local::Snapshot`，
//! 改用 `nas_media_item` 记录每个 MediaStore._id 的状态，用 `nas_media_cursor` 记录水位线。
//! 产出仍然是 `nas_log_file`，上传、重试与日志展示全部复用现有流程。

use crate::db::{self, nas_cfg_folder, nas_media_item, nas_res_file};
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::sync::filter;
use crate::sync::local;
use crate::sync::model::{
    boolean, file_type, normalize_time, opt, scan, DEFAULT_VER,
};
use crate::sync::paths;
use sea_orm::DatabaseConnection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 相册数据源的 local_path 前缀，复用目录配置表而不新增字段。
pub const MEDIA_SCHEME: &str = "media://";
/// 单次增量最多翻页次数，避免持续拍照时扫描占满整个调度周期。
const MAX_DELTA_PAGES: usize = 4;
const PAGE_SIZE: u32 = 500;
/// 全量校准的最小间隔：generation 未变时不必反复遍历媒体库。
const RECONCILE_MILLIS: i64 = 6 * 60 * 60 * 1000;
/// 原图缓存的保留时间，超时清理；未上传的会在下一轮重新导出。
const CACHE_KEEP_MILLIS: i64 = 24 * 60 * 60 * 1000;

pub fn is_media_path(path: &str) -> bool {
    path.trim().starts_with(MEDIA_SCHEME)
}

pub fn is_media_folder(folder: &nas_cfg_folder::Model) -> bool {
    is_media_path(&folder.local_path)
}

pub fn volume_of(folder: &nas_cfg_folder::Model) -> String {
    let volume = folder
        .local_path
        .trim()
        .strip_prefix(MEDIA_SCHEME)
        .unwrap_or_default()
        .trim()
        .trim_matches('/');
    if volume.is_empty() {
        "external_primary".to_string()
    } else {
        volume.to_string()
    }
}

/// 一条 MediaStore 记录，字段与 Kotlin 侧查询结果一一对应。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaEntry {
    pub media_id: i64,
    pub uri: String,
    /// RELATIVE_PATH，例如 `DCIM/Camera/`。
    pub relative_path: String,
    pub display_name: String,
    pub size: i64,
    /// 秒级，与 MediaStore.DATE_MODIFIED 一致。
    pub date_modified: i64,
    /// 1 图片 / 2 视频。
    pub media_type: i32,
}

impl MediaEntry {
    /// 远端映射键：`nas:/DCIM/Camera/IMG_1.jpg`。
    pub fn virtual_path(&self) -> String {
        let relative = self.relative_path.trim_matches('/');
        if relative.is_empty() {
            paths::to_virtual(&self.display_name)
        } else {
            paths::to_virtual(&format!("{relative}/{}", self.display_name))
        }
    }

    fn modify_time(&self) -> i64 {
        normalize_time(self.date_modified)
    }
}

#[derive(Debug, Clone, Default)]
pub struct MediaPage {
    pub items: Vec<MediaEntry>,
    /// Android 14 部分照片授权：消失的行可能只是被收回授权，不能当作删除上报。
    pub partial_access: bool,
}

#[derive(Debug, Clone, Copy)]
// 字段由 Android 桥与单元测试读取，桌面构建只保留结构定义。
#[allow(dead_code)]
pub enum QuerySpec {
    /// 增量：`_id > max_id OR date_modified >= max_modified - 1`，重叠一秒防漏。
    Delta { max_id: i64, max_modified: i64, limit: u32 },
    /// 全量校准翻页：`_id > after_id` 按 _id 升序。
    Reconcile { after_id: i64, limit: u32 },
}

/// 平台媒体能力：Android 由 Kotlin 插件实现，桌面端仅用于测试与不支持的提示。
pub trait MediaBackend {
    fn generation(
        &self,
        volume: &str,
    ) -> impl std::future::Future<Output = AppResult<i64>> + Send;

    fn query(
        &self,
        volume: &str,
        spec: QuerySpec,
    ) -> impl std::future::Future<Output = AppResult<MediaPage>> + Send;

    /// 导出原图到本地缓存文件，返回文件大小。
    fn export(
        &self,
        uri: &str,
        dest: &Path,
    ) -> impl std::future::Future<Output = AppResult<u64>> + Send;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct MediaStats {
    pub scanned: usize,
    pub enqueued: usize,
    pub deleted: usize,
    pub reconciled: bool,
}

struct ScanCtx<'a> {
    conn: &'a DatabaseConnection,
    folder: &'a nas_cfg_folder::Model,
    root_res: &'a nas_res_file::Model,
    volume: String,
    dirs: HashMap<String, i64>,
    stats: MediaStats,
}

impl<'a> ScanCtx<'a> {
    fn new(
        conn: &'a DatabaseConnection,
        folder: &'a nas_cfg_folder::Model,
        root_res: &'a nas_res_file::Model,
    ) -> Self {
        Self {
            conn,
            folder,
            root_res,
            volume: volume_of(folder),
            dirs: HashMap::new(),
            stats: MediaStats::default(),
        }
    }

    fn source_of(&self, media_id: i64) -> String {
        format!("{MEDIA_SCHEME}{}/{media_id}", self.volume)
    }

    /// 逐级建立 RELATIVE_PATH 对应的目录资源，保证上传时能算出远端父目录。
    async fn ensure_parent(&mut self, virtual_path: &str) -> AppResult<i64> {
        let parent = paths::parent_virtual(virtual_path)
            .unwrap_or_else(|| paths::VIRTUAL_TAG.to_string());
        if parent == paths::VIRTUAL_TAG {
            return Ok(self.root_res.id);
        }

        let mut current = paths::VIRTUAL_TAG.to_string();
        let mut current_id = self.root_res.id;
        for segment in parent
            .trim_start_matches(paths::VIRTUAL_TAG)
            .split('/')
            .filter(|part| !part.is_empty())
        {
            current = paths::join_virtual(&current, segment);
            if let Some(id) = self.dirs.get(&current) {
                current_id = *id;
                continue;
            }

            let model = match db::find_res_by_path(self.conn, self.folder.id, &current).await? {
                Some(model) => model,
                None => {
                    let model = db::insert_res_file(
                        self.conn,
                        db::NewResFile {
                            folder_id: self.folder.id,
                            dir_id: current_id,
                            file_type: file_type::DIR,
                            kind: 0,
                            name: segment.to_string(),
                            path: current.clone(),
                            hash: None,
                            size: 0,
                            modify_time: 0,
                            scan: scan::NORMAL,
                            nas_id: 0,
                            ver: DEFAULT_VER,
                        },
                    )
                    .await?;
                    local::enqueue_one(self.conn, self.folder, &model, opt::CREATE, None).await?;
                    self.stats.enqueued += 1;
                    model
                }
            };
            current_id = model.id;
            self.dirs.insert(current.clone(), model.id);
        }

        Ok(current_id)
    }

    /// 处理一行媒体：新增、修改、移动，或确认无变化（幂等）。
    async fn apply(&mut self, entry: &MediaEntry, generation: i64) -> AppResult<()> {
        self.stats.scanned += 1;
        let virtual_path = entry.virtual_path();
        let existing = db::find_media_item(self.conn, self.folder.id, entry.media_id).await?;
        let res_id = self
            .upsert_resource(&existing, entry, &virtual_path)
            .await?;

        db::save_media_item(
            self.conn,
            existing.as_ref(),
            self.folder.id,
            entry.media_id,
            &entry.uri,
            &entry.display_name,
            &virtual_path,
            entry.size,
            entry.date_modified,
            entry.media_type,
            generation,
            res_id,
        )
        .await?;

        Ok(())
    }

    async fn upsert_resource(
        &mut self,
        existing: &Option<nas_media_item::Model>,
        entry: &MediaEntry,
        virtual_path: &str,
    ) -> AppResult<i64> {
        let parent_id = self.ensure_parent(virtual_path).await?;
        let kind = filter::kind_of(&entry.display_name);
        let modify_time = entry.modify_time();

        let Some(previous) = existing else {
            // 同一媒体重复扫描时按资源路径命中，避免重复建远端文件。
            if let Some(model) = db::find_res_by_path(self.conn, self.folder.id, virtual_path).await?
            {
                return Ok(model.id);
            }

            let model = db::insert_res_file(
                self.conn,
                db::NewResFile {
                    folder_id: self.folder.id,
                    dir_id: parent_id,
                    file_type: file_type::DOC,
                    kind,
                    name: entry.display_name.clone(),
                    path: virtual_path.to_string(),
                    hash: None,
                    size: entry.size,
                    modify_time,
                    scan: scan::NORMAL,
                    nas_id: 0,
                    ver: DEFAULT_VER,
                },
            )
            .await?;
            local::enqueue_one(
                self.conn,
                self.folder,
                &model,
                opt::CREATE,
                Some(self.source_of(entry.media_id)),
            )
            .await?;
            self.stats.enqueued += 1;
            return Ok(model.id);
        };

        let Some(model) = db::find_res_by_path(self.conn, self.folder.id, &previous.virtual_path)
            .await?
        else {
            // 索引存在但资源记录缺失（例如手动清理过），按新文件重建。
            return self.rebuild(entry, virtual_path, parent_id, kind).await;
        };
        let res_id = model.id;

        if previous.virtual_path != virtual_path {
            let operation = if paths::parent_virtual(&previous.virtual_path)
                == paths::parent_virtual(virtual_path)
            {
                opt::RENAME
            } else {
                opt::MOVE
            };
            db::set_res_parent(self.conn, model.id, parent_id, &entry.display_name, virtual_path)
                .await?;
            db::set_res_meta(self.conn, model.id, entry.size, modify_time, scan::NORMAL).await?;
            // 移动与更名只提交路径，源为旧虚拟路径，由上传流程换算成远端路径。
            let updated = db::find_res_by_path(self.conn, self.folder.id, virtual_path)
                .await?
                .unwrap_or(model);
            local::enqueue_one(
                self.conn,
                self.folder,
                &updated,
                operation,
                Some(previous.virtual_path.clone()),
            )
            .await?;
            self.stats.enqueued += 1;
            return Ok(updated.id);
        }

        if previous.size != entry.size || previous.date_modified != entry.date_modified {
            db::set_res_meta(self.conn, model.id, entry.size, modify_time, scan::NORMAL).await?;
            let updated = db::find_res_by_path(self.conn, self.folder.id, virtual_path)
                .await?
                .unwrap_or(model);
            local::enqueue_one(
                self.conn,
                self.folder,
                &updated,
                opt::CHANGE,
                Some(self.source_of(entry.media_id)),
            )
            .await?;
            self.stats.enqueued += 1;
        }

        Ok(res_id)
    }

    async fn rebuild(
        &mut self,
        entry: &MediaEntry,
        virtual_path: &str,
        parent_id: i64,
        kind: i32,
    ) -> AppResult<i64> {
        let model = db::insert_res_file(
            self.conn,
            db::NewResFile {
                folder_id: self.folder.id,
                dir_id: parent_id,
                file_type: file_type::DOC,
                kind,
                name: entry.display_name.clone(),
                path: virtual_path.to_string(),
                hash: None,
                size: entry.size,
                modify_time: entry.modify_time(),
                scan: scan::NORMAL,
                nas_id: 0,
                ver: DEFAULT_VER,
            },
        )
        .await?;
        local::enqueue_one(
            self.conn,
            self.folder,
            &model,
            opt::CREATE,
            Some(self.source_of(entry.media_id)),
        )
        .await?;
        self.stats.enqueued += 1;
        Ok(model.id)
    }
}

/// 增量扫描：只取水位线之后的行，进程被杀或事件丢失时也能靠水位线补齐。
async fn sync_delta<B: MediaBackend>(
    ctx: &mut ScanCtx<'_>,
    backend: &B,
    cursor: &mut db::nas_media_cursor::Model,
) -> AppResult<()> {
    for _ in 0..MAX_DELTA_PAGES {
        let page = backend
            .query(
                &ctx.volume,
                QuerySpec::Delta {
                    max_id: cursor.max_id,
                    max_modified: cursor.max_date_modified,
                    limit: PAGE_SIZE,
                },
            )
            .await?;
        if page.items.is_empty() {
            break;
        }

        let count = page.items.len();
        for entry in &page.items {
            ctx.apply(entry, cursor.generation).await?;
            cursor.max_id = cursor.max_id.max(entry.media_id);
            cursor.max_date_modified = cursor.max_date_modified.max(entry.date_modified);
        }
        if (count as u32) < PAGE_SIZE {
            break;
        }
    }

    Ok(())
}

/// 全量校准：遍历所有行并写入 seen_generation，未再次出现的行即为消失的行。
async fn reconcile<B: MediaBackend>(
    ctx: &mut ScanCtx<'_>,
    backend: &B,
    cursor: &mut db::nas_media_cursor::Model,
    generation: i64,
    now: i64,
) -> AppResult<()> {
    let mut after_id = 0;
    let mut partial_access = false;
    loop {
        let page = backend
            .query(
                &ctx.volume,
                QuerySpec::Reconcile {
                    after_id,
                    limit: PAGE_SIZE,
                },
            )
            .await?;
        partial_access |= page.partial_access;
        if page.items.is_empty() {
            break;
        }

        let count = page.items.len();
        for entry in &page.items {
            ctx.apply(entry, generation).await?;
            after_id = after_id.max(entry.media_id);
            cursor.max_id = cursor.max_id.max(entry.media_id);
            cursor.max_date_modified = cursor.max_date_modified.max(entry.date_modified);
        }
        if (count as u32) < PAGE_SIZE {
            break;
        }
    }

    let unseen = db::list_unseen_media_items(ctx.conn, ctx.folder.id, generation).await?;
    for item in &unseen {
        // 部分授权时消失可能只是授权被收回，只清本地索引，绝不上报远端删除。
        if !partial_access {
            if let Some(model) = db::find_res_by_path(ctx.conn, ctx.folder.id, &item.virtual_path).await?
            {
                local::enqueue_one(ctx.conn, ctx.folder, &model, opt::DELETE, None).await?;
                ctx.stats.deleted += 1;
            }
        }
    }
    // 一批删除代替逐行删除；本批已 apply 的行 generation 已更新，不会被误删。
    db::delete_unseen_media_items(ctx.conn, ctx.folder.id, generation).await?;

    cursor.generation = generation;
    cursor.last_reconcile = now;
    cursor.partial_access = if partial_access {
        boolean::YES
    } else {
        boolean::NO
    };
    ctx.stats.reconciled = true;

    Ok(())
}

/// 相册数据源的一次调度：按 generation 决定走增量还是全量校准。
pub async fn tick<B: MediaBackend>(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    root_res: &nas_res_file::Model,
    backend: &B,
) -> AppResult<MediaStats> {
    let volume = volume_of(folder);
    let now = db::now_millis();
    let mut cursor = db::get_media_cursor(conn, folder.id)
        .await?
        .unwrap_or_else(|| db::empty_cursor(folder.id, &volume));
    let generation = backend.generation(&volume).await?;

    let mut ctx = ScanCtx::new(conn, folder, root_res);
    let stale = cursor.last_reconcile == 0 || now - cursor.last_reconcile >= RECONCILE_MILLIS;
    if cursor.generation == 0 || generation != cursor.generation || stale {
        reconcile(&mut ctx, backend, &mut cursor, generation, now).await?;
    } else {
        sync_delta(&mut ctx, backend, &mut cursor).await?;
    }

    db::save_media_cursor(
        conn,
        folder.id,
        &volume,
        cursor.generation,
        cursor.max_id,
        cursor.max_date_modified,
        cursor.last_reconcile,
        cursor.partial_access,
    )
    .await?;

    let stats = ctx.stats;
    if stats.enqueued > 0 || stats.deleted > 0 {
        logger::info(
            "相册",
            format!(
                "{}：扫描 {} 项，新增任务 {} 个，删除 {} 个{}",
                folder.name,
                stats.scanned,
                stats.enqueued,
                stats.deleted,
                if stats.reconciled { "（全量校准）" } else { "" }
            ),
        );
    }

    Ok(stats)
}

/// 把待上传日志里的 media:// 源导出成真实文件，之后上传流程与目录同步完全一致。
///
/// 采用导出而不是流式读取，是为了复用现有分片、重试与哈希逻辑；代价是原图会
/// 在应用私有缓存里暂存一份，缓存按 CACHE_KEEP_MILLIS 定期清理。
pub async fn materialize<B: MediaBackend>(
    conn: &DatabaseConnection,
    folder: &nas_cfg_folder::Model,
    backend: &B,
    cache_root: &Path,
    limit: u64,
) -> AppResult<usize> {
    let logs = db::pending_media_logs(conn, folder.id, limit).await?;
    if logs.is_empty() {
        return Ok(0);
    }

    let dir = cache_root.join(folder.id.to_string());
    std::fs::create_dir_all(&dir).map_err(|error| AppError::Api(error.to_string()))?;
    let mut exported = 0;
    for log in logs {
        let Some(media_id) = log.src.as_deref().and_then(parse_media_id) else {
            continue;
        };
        let Some(item) = db::find_media_item(conn, folder.id, media_id).await? else {
            // 媒体已被删除或授权被收回，直接结束这条日志，避免队列被永久卡住。
            db::complete_log_file(conn, log.id, "媒体已不存在，跳过上传").await?;
            continue;
        };

        let dest = dir.join(format!("{media_id}-{}", item.name));
        let ready = std::fs::metadata(&dest)
            .map(|meta| meta.len() as i64 == item.size && item.size > 0)
            .unwrap_or(false);
        if !ready {
            backend.export(&item.uri, &dest).await?;
        }
        db::set_log_source(conn, log.id, &dest.to_string_lossy()).await?;
        exported += 1;
    }

    Ok(exported)
}

fn parse_media_id(src: &str) -> Option<i64> {
    src.strip_prefix(MEDIA_SCHEME)?
        .rsplit('/')
        .next()
        .and_then(|value| value.parse().ok())
}

/// 清理超期缓存；仍在队列里的文件会被 materialize 重新导出。
pub fn cleanup_cache(cache_root: &Path, folder_id: i64) {
    let dir = cache_root.join(folder_id.to_string());
    let cutoff = std::time::SystemTime::now()
        - std::time::Duration::from_millis(CACHE_KEEP_MILLIS as u64);
    let entries = std::fs::read_dir(&dir).ok().into_iter().flatten();
    for entry in entries.flatten() {
        let expired = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .map(|time| time < cutoff)
            .unwrap_or(false);
        if expired {
            std::fs::remove_file(entry.path()).ok();
        }
    }
}

/// 相册源缓存目录：位于应用数据目录内，移动端无需额外存储权限。
pub fn cache_root(data_dir: &Path) -> PathBuf {
    data_dir.join("media_cache")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::nas_log_file;
    use crate::sync::model::{css, direction, dss, feq_type, row_status, sync_mode, watch};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;

    /// 并行测试共用临时目录，文件名必须带序号，避免同毫秒创建的库互相串数据。
    static SEQ: AtomicU64 = AtomicU64::new(0);

    fn unique_path(prefix: &str, ext: &str) -> PathBuf {
        let seq = SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "{prefix}-{}-{seq}-{}{ext}",
            std::process::id(),
            db::now_millis()
        ))
    }

    struct MockBackend {
        items: Mutex<Vec<MediaEntry>>,
        generation: Mutex<i64>,
        partial: bool,
    }

    impl MockBackend {
        fn new(items: Vec<MediaEntry>, generation: i64) -> Self {
            Self {
                items: Mutex::new(items),
                generation: Mutex::new(generation),
                partial: false,
            }
        }

        fn replace(&self, items: Vec<MediaEntry>, generation: i64) {
            *self.items.lock().expect("items") = items;
            *self.generation.lock().expect("generation") = generation;
        }
    }

    impl MediaBackend for MockBackend {
        async fn generation(&self, _volume: &str) -> AppResult<i64> {
            Ok(*self.generation.lock().expect("generation"))
        }

        async fn query(&self, _volume: &str, spec: QuerySpec) -> AppResult<MediaPage> {
            let items = self.items.lock().expect("items").clone();
            let limit = match spec {
                QuerySpec::Delta { limit, .. } | QuerySpec::Reconcile { limit, .. } => limit,
            } as usize;
            let mut selected: Vec<MediaEntry> = match spec {
                QuerySpec::Delta {
                    max_id,
                    max_modified,
                    ..
                } => items
                    .into_iter()
                    .filter(|entry| {
                        entry.media_id > max_id || entry.date_modified >= max_modified - 1
                    })
                    .collect(),
                QuerySpec::Reconcile { after_id, .. } => items
                    .into_iter()
                    .filter(|entry| entry.media_id > after_id)
                    .collect(),
            };
            selected.sort_by_key(|entry| entry.media_id);
            selected.truncate(limit);
            Ok(MediaPage {
                items: selected,
                partial_access: self.partial,
            })
        }

        async fn export(&self, _uri: &str, dest: &Path) -> AppResult<u64> {
            if let Some(parent) = dest.parent() {
                std::fs::create_dir_all(parent).ok();
            }
            std::fs::write(dest, b"image-bytes").expect("write cache");
            Ok(11)
        }
    }

    fn entry(id: i64, dir: &str, name: &str, size: i64, modified: i64) -> MediaEntry {
        MediaEntry {
            media_id: id,
            uri: format!("content://media/external/images/media/{id}"),
            relative_path: dir.to_string(),
            display_name: name.to_string(),
            size,
            date_modified: modified,
            media_type: 1,
        }
    }

    fn folder() -> nas_cfg_folder::Model {
        nas_cfg_folder::Model {
            id: 42,
            terminal_id: 1,
            name: "系统相册".to_string(),
            local_path: "media://external_primary".to_string(),
            remote_node: 4,
            remote_path: "/Photo".to_string(),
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
            watch: watch::RUNNING,
            res_id: 0,
            log_id: 0,
            error_code: 0,
            error_message: None,
            row_status: row_status::ENABLED,
            update_time: 0,
            create_time: 0,
        }
    }

    struct Fixture {
        conn: DatabaseConnection,
        folder: nas_cfg_folder::Model,
        root: nas_res_file::Model,
        path: PathBuf,
    }

    async fn boot() -> Fixture {
        let path = unique_path("nas-media", ".db");
        let conn = db::init(&path).await.expect("init database");
        let folder = folder();
        let root = db::insert_res_file(
            &conn,
            db::NewResFile {
                folder_id: folder.id,
                dir_id: 0,
                file_type: file_type::DIR,
                kind: 0,
                name: "系统相册".to_string(),
                path: paths::VIRTUAL_TAG.to_string(),
                hash: None,
                size: 0,
                modify_time: 0,
                scan: scan::NORMAL,
                nas_id: 0,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("insert root");
        Fixture {
            conn,
            folder,
            root,
            path,
        }
    }

    impl Fixture {
        async fn logs(&self) -> Vec<nas_log_file::Model> {
            db::pending_logs(&self.conn, self.folder.id, direction::UPLOAD, 200)
                .await
                .expect("pending logs")
        }

        async fn file_logs(&self, operation: i32) -> Vec<nas_log_file::Model> {
            self.logs()
                .await
                .into_iter()
                .filter(|log| log.file_type == file_type::DOC && log.opt == operation)
                .collect()
        }

        async fn finish(self) {
            self.conn.close().await.ok();
            db::remove_test_database(&self.path);
        }
    }

    #[tokio::test]
    async fn first_scan_enqueues_files_and_parent_dirs() {
        let fixture = boot().await;
        let backend = MockBackend::new(
            vec![
                entry(1, "DCIM/Camera/", "a.jpg", 100, 1_700_000_000),
                entry(2, "DCIM/Camera/", "b.jpg", 120, 1_700_000_001),
            ],
            10,
        );

        let stats = tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("first tick");
        assert!(stats.reconciled);
        assert_eq!(fixture.file_logs(opt::CREATE).await.len(), 2);

        let dir_logs: Vec<_> = fixture
            .logs()
            .await
            .into_iter()
            .filter(|log| log.file_type == file_type::DIR)
            .collect();
        assert_eq!(dir_logs.len(), 2, "DCIM 与 Camera 两级目录都应建立");

        let cursor = db::get_media_cursor(&fixture.conn, fixture.folder.id)
            .await
            .expect("cursor")
            .expect("cursor exists");
        assert_eq!(cursor.generation, 10);
        assert_eq!(cursor.max_id, 2);
        assert_eq!(cursor.max_date_modified, 1_700_000_001);

        // 第二次调度没有新事件：幂等，不产生任何新日志。
        let again = tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("second tick");
        assert_eq!(again.enqueued, 0);
        assert_eq!(fixture.logs().await.len(), 4);

        fixture.finish().await;
    }

    #[tokio::test]
    async fn detects_change_move_and_delete() {
        let fixture = boot().await;
        let backend = MockBackend::new(
            vec![
                entry(1, "DCIM/Camera/", "a.jpg", 100, 1_700_000_000),
                entry(2, "DCIM/Camera/", "b.jpg", 120, 1_700_000_001),
            ],
            10,
        );
        tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("first tick");

        backend.replace(
            vec![
                entry(1, "DCIM/Camera/", "a.jpg", 260, 1_700_000_100),
                entry(2, "DCIM/Camera/", "b.jpg", 120, 1_700_000_001),
            ],
            11,
        );
        tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("change tick");
        assert_eq!(fixture.file_logs(opt::CHANGE).await.len(), 1);

        backend.replace(
            vec![
                entry(1, "DCIM/Other/", "a.jpg", 260, 1_700_000_100),
                entry(2, "DCIM/Camera/", "b.jpg", 120, 1_700_000_001),
            ],
            12,
        );
        tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("move tick");
        let moves = fixture.file_logs(opt::MOVE).await;
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].src.as_deref(), Some("nas:/DCIM/Camera/a.jpg"));
        assert_eq!(moves[0].path, "nas:/DCIM/Other/a.jpg");

        backend.replace(vec![entry(1, "DCIM/Other/", "a.jpg", 260, 1_700_000_100)], 13);
        let stats = tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("delete tick");
        assert_eq!(stats.deleted, 1);
        assert_eq!(fixture.file_logs(opt::DELETE).await.len(), 1);
        assert!(
            db::find_media_item(&fixture.conn, fixture.folder.id, 2)
                .await
                .expect("query item")
                .is_none(),
            "消失的媒体应清理本地索引"
        );

        fixture.finish().await;
    }

    #[tokio::test]
    async fn partial_access_never_reports_remote_delete() {
        let fixture = boot().await;
        let backend = MockBackend::new(
            vec![
                entry(1, "DCIM/Camera/", "a.jpg", 100, 1_700_000_000),
                entry(2, "DCIM/Camera/", "b.jpg", 120, 1_700_000_001),
            ],
            10,
        );
        tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("first tick");

        let partial = MockBackend {
            items: Mutex::new(vec![entry(1, "DCIM/Camera/", "a.jpg", 100, 1_700_000_000)]),
            generation: Mutex::new(11),
            partial: true,
        };
        let stats = tick(&fixture.conn, &fixture.folder, &fixture.root, &partial)
            .await
            .expect("partial tick");
        assert_eq!(stats.deleted, 0);
        assert!(fixture.file_logs(opt::DELETE).await.is_empty());
        assert!(
            db::find_media_item(&fixture.conn, fixture.folder.id, 2)
                .await
                .expect("query item")
                .is_none()
        );

        fixture.finish().await;
    }

    #[tokio::test]
    async fn materialize_exports_original_and_rewrites_source() {
        let fixture = boot().await;
        let backend = MockBackend::new(
            vec![entry(7, "DCIM/Camera/", "a.jpg", 11, 1_700_000_000)],
            10,
        );
        tick(&fixture.conn, &fixture.folder, &fixture.root, &backend)
            .await
            .expect("tick");

        let cache = unique_path("nas-media-cache", "");
        let exported = materialize(&fixture.conn, &fixture.folder, &backend, &cache, 10)
            .await
            .expect("materialize");
        assert_eq!(exported, 1);

        let logs = fixture.file_logs(opt::CREATE).await;
        assert_eq!(logs.len(), 1);
        let src = logs[0].src.clone().expect("source");
        assert!(!src.starts_with(MEDIA_SCHEME));
        assert!(Path::new(&src).is_file(), "原图应已导出到缓存");

        std::fs::remove_dir_all(&cache).ok();
        fixture.finish().await;
    }
}

