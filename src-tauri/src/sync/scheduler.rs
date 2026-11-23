use crate::db::{self, folder_map};
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::sync::filter::Filter;
use crate::sync::local::{self, Snapshot};
use crate::sync::model::{
    allows_download, allows_upload, direction, feq, feq_uom, row_status, watch, FolderStatus,
    DEFAULT_BATCH,
};
use crate::sync::remote;
use crate::sync::transfer::Transfer;
use crate::sync::{download, logger, paths, upload, watcher};
use sea_orm::DatabaseConnection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const BATCH: u64 = DEFAULT_BATCH as u64;
/// 后台巡检间隔（秒）。
const BOOT_CHECK_SECS: u64 = 5;
/// 调度循环间隔（秒）。
const TICK_SECS: u64 = 1;
/// 异常后的重试间隔（秒）。
const ERROR_RETRY_SECS: u64 = 2;
/// 文件事件缺失时的校准扫描间隔（秒）。
const RECONCILE_SECS: u64 = 300;
/// 两次本地增量扫描的最小间隔（秒），避免持续写入时反复整树扫描。
const MIN_SCAN_SECS: u64 = 5;
/// 侦听启动失败后的首次重试间隔（秒）。
const WATCH_RETRY_FIRST_SECS: u64 = 30;
/// 侦听启动失败后的最大重试间隔（秒）。
const WATCH_RETRY_MAX_SECS: u64 = 300;
/// 每执行多少次调度推送一次状态。
const STATUS_EMIT_TICKS: u64 = 5;
/// 一天的毫秒数。
const MILLIS_PER_DAY: i64 = 86_400_000;
const STOP_MARK: &str = "__SYNC_STOP__";

#[derive(Clone)]
pub struct SyncEngine {
    inner: Arc<Inner>,
}

struct Inner {
    db: DatabaseConnection,
    http: reqwest::Client,
    data_dir: PathBuf,
    app: AppHandle,
    transfer: Transfer,
    controllers: tokio::sync::Mutex<HashMap<i64, Controller>>,
}

struct Controller {
    cancel: Arc<AtomicBool>,
    handle: tauri::async_runtime::JoinHandle<()>,
}

#[derive(Default)]
struct FolderState {
    initialized: bool,
    day: i64,
    snapshot: Snapshot,
    ticks: u64,
    /// 实时目录的文件事件监听，失败时为空并回退为定时扫描。
    watcher: Option<watcher::FolderWatcher>,
    /// 监听启动失败后的重试状态。
    watcher_retry: Option<WatcherRetry>,
    /// 上次本地增量扫描时间，用于事件缺失时的定时校准。
    last_scan: Option<Instant>,
}

/// 文件侦听启动失败后的低频重试状态。
struct WatcherRetry {
    root: PathBuf,
    attempts: u32,
    next_try: Instant,
}

impl SyncEngine {
    pub fn new(
        db: DatabaseConnection,
        http: reqwest::Client,
        data_dir: PathBuf,
        app: AppHandle,
        chunk_size: u64,
        concurrency: usize,
    ) -> Self {
        logger::init(&data_dir);
        logger::info(
            "引擎",
            format!("同步引擎初始化，数据目录 {}", data_dir.display()),
        );

        Self {
            inner: Arc::new(Inner {
                db,
                http,
                data_dir,
                app,
                transfer: Transfer::new(chunk_size, concurrency),
                controllers: tokio::sync::Mutex::new(HashMap::new()),
            }),
        }
    }

    /// 启动后台巡检：未手动停止的启用目录会自动进入调度。
    pub fn bootstrap(&self) {
        logger::info("引擎", "启动后台同步巡检");
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                if let Some(info) = TerminalInfo::load(&engine.inner.data_dir) {
                    if info.is_bound() {
                        if let Ok(folders) =
                            db::list_sync_folders(&engine.inner.db, info.terminal_id).await
                        {
                            for folder in folders {
                                if folder.row_status != row_status::ENABLED
                                    || folder.watch == watch::PAUSED
                                    || folder.watch == watch::STOPPED
                                {
                                    continue;
                                }
                                let running = engine
                                    .inner
                                    .controllers
                                    .lock()
                                    .await
                                    .contains_key(&folder.id);
                                if !running {
                                    if let Err(error) = engine.start(folder.id).await {
                                        logger::warn(
                                            "调度",
                                            format!(
                                                "目录 {} 自动启动失败：{error}",
                                                folder.name
                                            ),
                                        );
                                    }
                                }
                            }
                        }
                    }
                }
                tokio::time::sleep(Duration::from_secs(BOOT_CHECK_SECS)).await;
            }
        });
    }

    pub async fn start(&self, folder_id: i64) -> AppResult<()> {
        let folder = db::get_sync_folder(&self.inner.db, folder_id)
            .await?
            .ok_or_else(|| AppError::Api("目录配置不存在".to_string()))?;
        if folder.row_status != row_status::ENABLED {
            return Err(AppError::Api("目录配置已停用".to_string()));
        }
        if self
            .inner
            .controllers
            .lock()
            .await
            .contains_key(&folder_id)
        {
            return Ok(());
        }

        db::set_folder_watch(&self.inner.db, folder_id, watch::RUNNING).await?;
        db::set_folder_error(&self.inner.db, folder_id, 0, None).await?;
        logger::info(
            "调度",
            format!(
                "启动目录同步：{}（{}）",
                folder.name, folder.local_path
            ),
        );

        let cancel = Arc::new(AtomicBool::new(false));
        let engine = self.clone();
        let token = cancel.clone();
        let handle = tauri::async_runtime::spawn(async move {
            engine.folder_loop(folder_id, token).await;
        });
        self.inner
            .controllers
            .lock()
            .await
            .insert(folder_id, Controller { cancel, handle });

        let _ = self.inner.app.emit("sync://status", self.status().await);

        Ok(())
    }

    pub async fn stop(&self, folder_id: i64) -> AppResult<()> {
        if let Some(controller) = self.inner.controllers.lock().await.remove(&folder_id) {
            controller.cancel.store(true, Ordering::Relaxed);
            controller.handle.abort();
        }
        logger::info("调度", format!("停止目录同步：{folder_id}"));
        db::set_folder_watch(&self.inner.db, folder_id, watch::STOPPED).await?;
        let _ = self.inner.app.emit("sync://status", self.status().await);

        Ok(())
    }

    /// 立即执行一次全量扫描。
    pub async fn scan_now(&self, folder_id: i64) -> AppResult<()> {
        let info = require_info(&self.inner.data_dir)?;
        let mut folder = db::get_sync_folder(&self.inner.db, folder_id)
            .await?
            .ok_or_else(|| AppError::Api("目录配置不存在".to_string()))?;
        logger::info(
            "扫描",
            format!("开始手动扫描：{}（{}）", folder.name, folder.local_path),
        );
        let root_nas =
            remote::resolve_root(&self.inner.db, &self.inner.http, &info, &mut folder).await?;
        let root = db::ensure_root_res(&self.inner.db, folder.id, &folder.name, root_nas).await?;
        let filter = Filter::from_folder(&folder);

        local::full_scan(&self.inner.db, &folder, &root, &filter).await?;
        if allows_download(folder.sync) {
            remote::full_scan(
                &self.inner.db,
                &self.inner.http,
                &info,
                &folder,
                &root,
                &filter,
            )
            .await?;
        }
        upload::process(
            &self.inner.db,
            &self.inner.http,
            &info,
            &folder,
            &root,
            &self.inner.transfer,
            BATCH,
        )
        .await?;
        download::process(
            &self.inner.db,
            &self.inner.http,
            &info,
            &folder,
            &root,
            &self.inner.transfer,
            BATCH,
        )
        .await?;

        logger::info("扫描", format!("手动扫描完成：{}", folder.name));
        let _ = self.inner.app.emit("sync://status", self.status().await);

        Ok(())
    }

    /// 分页获取运行状态，limit 为 0 时返回全部。
    pub async fn status_page(&self, page: u32, limit: u32) -> (Vec<FolderStatus>, i64) {
        let all = self.status().await;
        let total = all.len() as i64;
        if limit == 0 {
            return (all, total);
        }

        let start = ((page.max(1) - 1) as usize) * (limit as usize);
        let items = all.into_iter().skip(start).take(limit as usize).collect();
        (items, total)
    }

    pub async fn status(&self) -> Vec<FolderStatus> {
        let Some(info) = TerminalInfo::load(&self.inner.data_dir).filter(|info| info.is_bound())
        else {
            return Vec::new();
        };
        let Ok(folders) = db::list_sync_folders(&self.inner.db, info.terminal_id).await else {
            return Vec::new();
        };

        let running: Vec<i64> = self.inner.controllers.lock().await.keys().copied().collect();
        let mut result = Vec::new();
        for folder in folders {
            let upload_count = db::folder_pending_count(&self.inner.db, folder.id, direction::UPLOAD)
                .await
                .unwrap_or(0);
            let download_count =
                db::folder_pending_count(&self.inner.db, folder.id, direction::DOWNLOAD)
                    .await
                    .unwrap_or(0);
            result.push(FolderStatus {
                folder_id: folder.id.to_string(),
                name: folder.name,
                local_path: folder.local_path,
                sync: folder.sync,
                watch: folder.watch,
                running: running.contains(&folder.id),
                pending_upload: upload_count,
                pending_download: download_count,
                error: folder.error_message.unwrap_or_default(),
                last_time: folder.last_time,
            });
        }

        result
    }

    async fn folder_loop(&self, folder_id: i64, cancel: Arc<AtomicBool>) {
        let mut state = FolderState::default();
        loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }

            match self.tick(folder_id, &mut state).await {
                Ok(()) => {
                    state.ticks = state.ticks.wrapping_add(1);
                    if state.ticks % STATUS_EMIT_TICKS == 0 {
                        let _ = self.inner.app.emit("sync://status", self.status().await);
                    }
                }
                Err(error) => {
                    let message = error.to_string();
                    if message == STOP_MARK {
                        logger::info("调度", format!("目录同步结束：{folder_id}"));
                        break;
                    }
                    logger::error("调度", format!("目录 {folder_id} 同步失败：{message}"));
                    let _ = db::set_folder_error(&self.inner.db, folder_id, 1, Some(&message)).await;
                    let _ = self.inner.app.emit("sync://status", self.status().await);
                    tokio::time::sleep(Duration::from_secs(ERROR_RETRY_SECS)).await;
                }
            }

            tokio::time::sleep(Duration::from_secs(TICK_SECS)).await;
        }

        // 循环自行结束时清理控制器，避免残留记录让目录无法重新启动。
        {
            let mut controllers = self.inner.controllers.lock().await;
            let stale = controllers
                .get(&folder_id)
                .map(|current| Arc::ptr_eq(&current.cancel, &cancel))
                .unwrap_or(false);
            if stale {
                controllers.remove(&folder_id);
            }
        }
        let _ = self.inner.app.emit("sync://status", self.status().await);
    }

    async fn tick(&self, folder_id: i64, state: &mut FolderState) -> AppResult<()> {
        let info = require_info(&self.inner.data_dir)?;
        let Some(mut folder) = db::get_sync_folder(&self.inner.db, folder_id).await? else {
            return Err(AppError::Api(STOP_MARK.to_string()));
        };
        if folder.row_status != row_status::ENABLED || folder.watch == watch::STOPPED {
            return Err(AppError::Api(STOP_MARK.to_string()));
        }

        let now = db::now();
        if !is_due(&folder, now) {
            return Ok(());
        }

        let root_nas =
            remote::resolve_root(&self.inner.db, &self.inner.http, &info, &mut folder).await?;
        let root = db::ensure_root_res(&self.inner.db, folder.id, &folder.name, root_nas).await?;
        let filter = Filter::from_folder(&folder);
        let day = now / MILLIS_PER_DAY;
        let watch_root = paths::native_root(&folder.local_path);
        // 实时上传目录使用事件监听；其他频次和下载目录保持原有定时扫描。
        let watcher_ready = folder.feq == feq::REALTIME
            && allows_upload(folder.sync)
            && ensure_watcher(state, &watch_root, &folder.name).await;
        if folder.feq != feq::REALTIME || !allows_upload(folder.sync) {
            state.watcher = None;
            state.watcher_retry = None;
        }

        let full = !state.initialized || state.day != day;
        if full {
            // 全量扫描前的变化会被本次扫描覆盖，扫描期间的新变化继续保留。
            if let Some(current) = &state.watcher {
                current.take_changes();
            }
            logger::info("扫描", format!("开始本地全量扫描：{}（{}）", folder.name, folder.local_path));
            state.snapshot = local::full_scan(&self.inner.db, &folder, &root, &filter).await?;
            if allows_download(folder.sync) {
                remote::full_scan(
                    &self.inner.db,
                    &self.inner.http,
                    &info,
                    &folder,
                    &root,
                    &filter,
                )
                .await?;
            }
            logger::info(
                "扫描",
                format!(
                    "全量扫描完成：{}，共发现 {} 项",
                    folder.name,
                    state.snapshot.len()
                ),
            );
            state.initialized = true;
            state.day = day;
            state.last_scan = Some(Instant::now());
        } else {
            if allows_download(folder.sync) {
                remote::poll_logs(&self.inner.db, &self.inner.http, &info, &folder).await?;
            }
            let cooled = state
                .last_scan
                .map(|last| last.elapsed() >= Duration::from_secs(MIN_SCAN_SECS))
                .unwrap_or(true);
            let reconcile = state
                .last_scan
                .map(|last| last.elapsed() >= Duration::from_secs(RECONCILE_SECS))
                .unwrap_or(true);
            let scan = if watcher_ready && state.watcher.is_some() {
                let pending = state
                    .watcher
                    .as_ref()
                    .map(|current| current.peek_dirty())
                    .unwrap_or(false);
                if !pending && reconcile && cooled {
                    logger::info("扫描", format!("定时校准扫描：{}", folder.name));
                }
                (pending || reconcile) && cooled
            } else {
                // 侦听不可用时按最小间隔轮询，避免每个周期遍历整棵目录树。
                cooled
            };

            if scan {
                let changes = state
                    .watcher
                    .as_ref()
                    .map(|current| current.take_changes());
                if let Some(current) = changes.as_ref() {
                    logger::info(
                        "扫描",
                        format!(
                            "文件事件汇总：{} 个目录、{} 个重命名{}",
                            current.dirs.len(),
                            current.renames.len(),
                            if current.full { "，需整树校准" } else { "" }
                        ),
                    );
                }
                let use_full = reconcile
                    || changes
                        .as_ref()
                        .map(|current| current.full || current.dirs.is_empty())
                        .unwrap_or(true);
                if use_full {
                    local::incremental(
                        &self.inner.db,
                        &folder,
                        &root,
                        &filter,
                        &mut state.snapshot,
                        changes
                            .as_ref()
                            .map(|current| current.renames.as_slice())
                            .unwrap_or(&[]),
                    )
                    .await?;
                } else if let Some(changes) = changes {
                    local::incremental_dirs(
                        &self.inner.db,
                        &folder,
                        &root,
                        &filter,
                        &mut state.snapshot,
                        &changes.dirs,
                        &changes.renames,
                    )
                    .await?;
                }
                state.last_scan = Some(Instant::now());
            }
        }

        upload::process(
            &self.inner.db,
            &self.inner.http,
            &info,
            &folder,
            &root,
            &self.inner.transfer,
            BATCH,
        )
        .await?;
        download::process(
            &self.inner.db,
            &self.inner.http,
            &info,
            &folder,
            &root,
            &self.inner.transfer,
            BATCH,
        )
        .await?;

        db::set_folder_error(&self.inner.db, folder.id, 0, None).await?;
        let next = next_time(&folder, now);
        db::set_folder_times(&self.inner.db, folder.id, now, next).await?;

        Ok(())
    }
}

fn require_info(data_dir: &std::path::Path) -> AppResult<TerminalInfo> {
    TerminalInfo::load(data_dir)
        .filter(|info| info.is_bound())
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))
}

fn is_due(folder: &folder_map::Model, now: i64) -> bool {
    match folder.feq {
        feq::INTERVAL | feq::AT => folder.next_time <= now,
        feq::MANUAL => false,
        _ => true,
    }
}

fn next_time(folder: &folder_map::Model, now: i64) -> i64 {
    match folder.feq {
        feq::INTERVAL | feq::AT => {
            // 时间统一使用毫秒，单位换算结果需再乘 1000。
            now + (folder.feq_qty.max(1) as i64) * feq_uom::seconds(folder.feq_uom) * 1000
        }
        _ => now,
    }
}

/// 确保实时目录已建立文件侦听；失败后按指数退避重试，避免永久退化为轮询。
async fn ensure_watcher(state: &mut FolderState, root: &Path, name: &str) -> bool {
    if let Some(current) = &state.watcher {
        if current.root() == root {
            return true;
        }
        logger::info(
            "侦听",
            format!(
                "监听目录已变化，重建侦听：{} -> {}",
                current.root().display(),
                root.display()
            ),
        );
        state.watcher = None;
        state.watcher_retry = None;
    }

    // 尚未到重试时间时沿用定时扫描，避免每个调度周期都重复启动。
    if let Some(retry) = &state.watcher_retry {
        if retry.root == root && Instant::now() < retry.next_try {
            return false;
        }
    }

    let target = root.to_path_buf();
    let started = tokio::task::spawn_blocking(move || watcher::FolderWatcher::start(&target))
        .await
        .unwrap_or_else(|error| Err(AppError::Api(format!("启动文件侦听失败：{error}"))));

    match started {
        Ok(created) => {
            let recovered = state
                .watcher_retry
                .as_ref()
                .filter(|retry| retry.root == root)
                .map(|retry| retry.attempts)
                .unwrap_or(0);
            logger::info(
                "侦听",
                format!("文件侦听已启动：{name}（{}）", root.display()),
            );
            // 启动或恢复后补齐事件空窗，由下一次扫描整树校准。
            created.mark_full();
            state.watcher = Some(created);
            state.watcher_retry = None;
            if recovered > 0 {
                logger::info("侦听", format!("{name} 文件侦听已恢复，执行一次校准扫描"));
            }
            true
        }
        Err(error) => {
            let attempts = state
                .watcher_retry
                .as_ref()
                .filter(|retry| retry.root == root)
                .map(|retry| retry.attempts)
                .unwrap_or(0)
                + 1;
            let delay = retry_delay(attempts);
            // 仅首次和每 10 次记录，避免长时间失败时刷屏。
            if attempts == 1 || attempts % 10 == 0 {
                logger::warn(
                    "侦听",
                    format!(
                        "{name} 文件侦听启动失败（第 {attempts} 次），改用定时扫描，{delay} 秒后重试：{error}"
                    ),
                );
            }
            state.watcher_retry = Some(WatcherRetry {
                root: root.to_path_buf(),
                attempts,
                next_try: Instant::now() + Duration::from_secs(delay),
            });
            false
        }
    }
}

/// 侦听失败后的退避间隔：30、60、120 秒后封顶 300 秒。
fn retry_delay(attempts: u32) -> u64 {
    match attempts {
        0 | 1 => WATCH_RETRY_FIRST_SECS,
        2 => WATCH_RETRY_FIRST_SECS * 2,
        3 => WATCH_RETRY_FIRST_SECS * 4,
        _ => WATCH_RETRY_MAX_SECS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backs_off_watch_retries() {
        assert_eq!(retry_delay(1), 30);
        assert_eq!(retry_delay(2), 60);
        assert_eq!(retry_delay(3), 120);
        assert_eq!(retry_delay(4), 300);
        assert_eq!(retry_delay(100), 300);
    }
}
