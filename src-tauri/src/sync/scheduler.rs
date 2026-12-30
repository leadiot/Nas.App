use crate::api;
use crate::db::{self, nas_cfg_folder};
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::session::TerminalInfo;
use crate::sync::filter::Filter;
use crate::sync::local::{self, Snapshot};
use crate::sync::model::{
    allows_download, allows_upload, boolean, direction, feq_type, feq_unit, manual, remote_node,
    row_status, sync_mode, watch, FolderStatus, DEFAULT_BATCH, MAX_FEQ_QTY,
};
use crate::sync::remote;
use crate::sync::transfer::Transfer;
use crate::sync::{download, media, paths, upload, watcher, SyncGate};
use sea_orm::DatabaseConnection;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

const BATCH: u64 = DEFAULT_BATCH as u64;
/// 后台巡检间隔（秒）。
const BOOT_CHECK_SECS: u64 = 5;
/// 规则备份重试间隔（秒）。
const RULE_BACKUP_RETRY_SECS: u64 = 60;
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
/// 手动扫描等待目录锁的最长时间（秒）。
const SCAN_WAIT_SECS: u64 = 10;
/// 手动任务抢不到目录锁时的提示：属于"忙"而非真错误，不写入目录错误列。
const MANUAL_BUSY_MSG: &str = "该目录正在同步中，请稍后再试";
/// 手动同步整轮无进展时等待退避重试的时长（秒），之后仍无进展就收尾。
const RUN_RETRY_WAIT_SECS: u64 = 6;
/// 令牌刷新冷却间隔（毫秒），成功和失败都计时，避免反复冲击刷新接口。
const RENEW_COOLDOWN_MILLIS: i64 = 60_000;
/// 一天的毫秒数。
const MILLIS_PER_DAY: i64 = 86_400_000;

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
    /// 每个目录一把互斥锁，调度循环与手动扫描共用，保证同目录只有一条流水线。
    gates: tokio::sync::Mutex<HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
    /// 正在执行的手动任务（目录 -> manual 取值），用于拒绝重复提交并回报进度。
    manual: tokio::sync::Mutex<HashMap<i64, i32>>,
    /// 同步闸门：网络可用性与连续失败退避，全局共享一条曲线。
    gate: SyncGate,
    /// 下次允许刷新令牌的时间（毫秒），成功和失败都按冷却期计时。
    next_renew: AtomicI64,
    /// 是否自动清理过期备份文件。
    backup_auto_clean: AtomicBool,
    /// 备份保留天数。
    backup_retain_days: AtomicU32,
    /// 是否自动清理过期回收副本。
    trash_auto_clean: AtomicBool,
    /// 回收副本保留天数。
    trash_retain_days: AtomicU32,
}

struct Controller {
    cancel: Arc<AtomicBool>,
    /// 任务句柄在启动期间为空，占位可以防止并发启动同一目录。
    handle: Option<tauri::async_runtime::JoinHandle<()>>,
    /// 手动扫描后置位，调度循环下一次执行改为全量扫描。
    force_full: Arc<AtomicBool>,
}

impl Controller {
    /// 槽位是否还在用：未被取消且任务没有结束（任务已退出时句柄会失效）。
    fn alive(&self) -> bool {
        !self.cancel.load(Ordering::Relaxed)
            && self
                .handle
                .as_ref()
                .map(|handle| !handle.inner().is_finished())
                .unwrap_or(true)
    }
}

#[derive(Default)]
struct FolderState {
    initialized: bool,
    day: i64,
    /// 上次成功清理回收副本的日期，与扫描分开记账，扫描失败不影响清理重试。
    trash_clean_day: i64,
    /// 上次执行备份清理的日期，与回收副本清理独立记账。
    backup_clean_day: i64,
    /// 上次成功清理本目录原始文件的日期，与共用根目录的副本清理分开记账。
    local_clean_day: i64,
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
        backup: crate::config::BackupConfig,
        trash: crate::config::TrashConfig,
        environment: crate::startup::AppEnvironment,
    ) -> Self {
        logger::init(&data_dir, environment.default_log_level());
        // 调试模式持久化在配置里，启动后恢复；显式设置 NAS_LOG_LEVEL 时以其为准
        if std::env::var("NAS_LOG_LEVEL").is_err() && crate::config::load(&data_dir).debug.enabled {
            logger::set_level("DEBUG");
        }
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
                gates: tokio::sync::Mutex::new(HashMap::new()),
                manual: tokio::sync::Mutex::new(HashMap::new()),
                gate: SyncGate::new(),
                next_renew: AtomicI64::new(0),
                backup_auto_clean: AtomicBool::new(backup.auto_clean),
                backup_retain_days: AtomicU32::new(backup.retain_days.max(1)),
                trash_auto_clean: AtomicBool::new(trash.auto_clean),
                trash_retain_days: AtomicU32::new(trash.retain_days.max(1)),
            }),
        }
    }

    /// 设置页改动同步参数后立即更新传输器，不必重启引擎。
    pub fn apply_transfer_config(&self, chunk_size: u64, concurrency: usize) {
        self.inner.transfer.update_limits(chunk_size, concurrency);
        logger::info(
            "引擎",
            format!("同步参数已更新：分片 {chunk_size} 字节，并发 {concurrency}"),
        );
    }

    /// 设置页改动备份清理参数后立即生效，不必重启引擎。
    pub fn apply_backup_config(&self, auto_clean: bool, retain_days: u32) {
        self.inner.backup_auto_clean.store(auto_clean, Ordering::Relaxed);
        self.inner
            .backup_retain_days
            .store(retain_days.max(1), Ordering::Relaxed);
    }

    /// 设置页改动回收站清理参数后立即生效，不必重启引擎。
    pub fn apply_trash_config(&self, auto_clean: bool, retain_days: u32) {
        self.inner.trash_auto_clean.store(auto_clean, Ordering::Relaxed);
        self.inner
            .trash_retain_days
            .store(retain_days.max(1), Ordering::Relaxed);
    }

    /// 切换「仅 WiFi 同步」：状态变化会唤醒所有等待中的目录循环。
    pub fn apply_network_config(&self, wifi_only: bool) {
        self.inner.gate.set_wifi_only(wifi_only);
        logger::info("引擎", format!("仅 WiFi 同步：{}", if wifi_only { "开启" } else { "关闭" }));
    }

    /// 当前闸门快照，供前端判断同步是否被网络/退避暂停。
    pub fn net_state(&self) -> crate::sync::gate::GateSnapshot {
        self.inner.gate.snapshot()
    }

    /// 取目录级互斥锁，锁本身常驻，成本只是一个空 Mutex。
    async fn gate(&self, folder_id: i64) -> Arc<tokio::sync::Mutex<()>> {
        let mut gates = self.inner.gates.lock().await;
        Arc::clone(
            gates
                .entry(folder_id)
                .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(()))),
        )
    }

    /// 刷新访问令牌，冷却期内直接跳过；返回是否真的换到了新令牌。
    /// 冷却时间对成功和失败同样生效，刷新锁与手动刷新命令共用，避免并发覆盖。
    async fn renew_token(&self) -> AppResult<bool> {
        let _renew = crate::session::refresh_lock().await;
        let info = bound_info(&self.inner.data_dir)?;
        if info.refresh_token.is_empty() {
            return Err(AppError::Unauthorized("登录已过期".to_string()));
        }

        let now = db::now();
        if now < self.inner.next_renew.load(Ordering::Relaxed) {
            return Ok(false);
        }
        self.inner
            .next_renew
            .store(now + RENEW_COOLDOWN_MILLIS, Ordering::Relaxed);

        let next = api::refresh(&self.inner.http, &info).await?;
        next.save(&self.inner.data_dir)?;
        logger::info("授权", "访问令牌已刷新");

        Ok(true)
    }

    /// 取可用的授权信息，临近过期时刷新，避免令牌到期后同步静默停摆。
    async fn fresh_info(&self) -> AppResult<TerminalInfo> {
        let info = bound_info(&self.inner.data_dir)?;
        if !info.is_expires() {
            return Ok(info);
        }

        if let Err(error) = self.renew_token().await {
            logger::warn("授权", format!("访问令牌刷新失败：{error}"));
            if info.is_expired() {
                return Err(AppError::Unauthorized(format!("登录已过期：{error}")));
            }
        }

        // 刷新成功读到新令牌，失败时旧令牌还没失效就继续用。
        bound_info(&self.inner.data_dir)
    }

    /// 服务端拒绝令牌时强制刷新一次，并把此前判为最终失败的日志重新排队。
    async fn renew_forced(&self, folder_id: i64) {
        match self.renew_token().await {
            Ok(true) => {
                logger::info("授权", format!("目录 {folder_id} 令牌被服务端拒绝，已重新刷新"));
                match db::revive_failed_logs(&self.inner.db, folder_id).await {
                    Ok(0) => {}
                    Ok(count) => {
                        logger::info("授权", format!("目录 {folder_id} 重新排队 {count} 条失败日志"))
                    }
                    Err(error) => {
                        logger::warn("授权", format!("失败日志重新排队失败：{error}"));
                    }
                }
            }
            Ok(false) => {}
            Err(error) => {
                logger::warn("授权", format!("目录 {folder_id} 令牌被拒，强制刷新失败：{error}"));
            }
        }
    }

    /// 网络恢复后，把此前因重试耗尽或断网被判死的日志重新排队。
    async fn revive_failed_logs(&self) {
        let Ok(info) = self.fresh_info().await else {
            return;
        };
        let Ok(folders) = db::list_sync_folders(&self.inner.db, info.terminal_id).await else {
            return;
        };
        for folder in folders {
            match db::revive_transient_failed_logs(&self.inner.db, folder.id).await {
                Ok(0) => {}
                Ok(count) => logger::info(
                    "调度",
                    format!("目录 {} 重新排队 {count} 条失败日志", folder.name),
                ),
                Err(error) => {
                    logger::warn("调度", format!("失败日志重新排队失败：{error}"));
                }
            }
        }
    }

    /// Android 端轮询系统网络状态并写入闸门；桌面端恒为可用网络，无需轮询。
    #[cfg(target_os = "android")]
    fn start_network_watcher(&self) {
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            loop {
                match crate::plugins::network_plugin::current(&engine.inner.app).await {
                    Ok(state) => engine.inner.gate.set_net(state),
                    Err(error) => {
                        logger::warn("引擎", format!("网络状态读取失败：{error}"));
                    }
                }
                // 与闸门 wait_ready 的 5 秒切片对齐：切网后最迟 10 秒内恢复同步。
                tokio::time::sleep(Duration::from_secs(10)).await;
            }
        });
    }

    #[cfg(not(target_os = "android"))]
    fn start_network_watcher(&self) {}

    /// 重试本地规则版本高于备份版本的目录；失败时保持脏状态，下轮再试。
    async fn retry_rule_backups(&self) {
        let Ok(info) = self.fresh_info().await else {
            return;
        };
        let Ok(folder_ids) = db::has_pending_backup(&self.inner.db).await else {
            return;
        };
        for folder_id in folder_ids {
            let Ok(Some(folder)) = db::get_sync_folder(&self.inner.db, folder_id).await else {
                continue;
            };
            let rules_text = db::rules_text(&self.inner.db, folder_id)
                .await
                .unwrap_or_default();
            let version = folder.rules_version;
            if let Ok(final_version) =
                api::save_sync_rules(&self.inner.http, &info, &folder, &rules_text, version).await
            {
                let _ = db::set_backup_version(&self.inner.db, folder_id, final_version).await;
            }
        }
    }

    /// 启动后台巡检：未手动停止的启用目录会自动进入调度。
    pub fn bootstrap(&self) {
        logger::info("引擎", "启动后台同步巡检");
        self.start_network_watcher();
        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let mut next_rule_retry = 0i64;
            loop {
                if db::now() >= next_rule_retry {
                    engine.retry_rule_backups().await;
                    next_rule_retry = db::now() + RULE_BACKUP_RETRY_SECS as i64 * 1000;
                }
                // 未绑定或令牌彻底失效时什么都不做，恢复后自动继续巡检。
                if let Ok(info) = engine.fresh_info().await {
                    if let Ok(folders) =
                        db::list_sync_folders(&engine.inner.db, info.terminal_id).await
                    {
                        for folder in folders {
                            if folder.remote_node == remote_node::SECRET
                                || folder.row_status != row_status::ENABLED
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
                            if !running && let Err(error) = engine.start(folder.id).await {
                                logger::warn(
                                    "调度",
                                    format!("目录 {} 自动启动失败：{error}", folder.name),
                                );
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
        if folder.remote_node == remote_node::SECRET {
            return Err(AppError::Api(
                "私密空间不支持目录同步，请在私密空间内使用「上传」添加文件".to_string(),
            ));
        }

        // 先占住槽位再写库、起任务，并发启动同一目录只会有一个循环跑起来。
        let cancel = Arc::new(AtomicBool::new(false));
        let force_full = Arc::new(AtomicBool::new(false));
        {
            let mut controllers = self.inner.controllers.lock().await;
            // 槽位被占用：还在运行就直接复用；已停止或已退出的由本次启动接管，
            // 旧循环发现自己已被取消会尽快退出，两者的扫描仍被目录锁串行化。
            if controllers.get(&folder_id).map(Controller::alive).unwrap_or(false) {
                return Ok(());
            }
            controllers.insert(
                folder_id,
                Controller {
                    cancel: Arc::clone(&cancel),
                    handle: None,
                    force_full: Arc::clone(&force_full),
                },
            );
        }

        let spawned: AppResult<tauri::async_runtime::JoinHandle<()>> = async {
            db::set_folder_watch(&self.inner.db, folder_id, watch::RUNNING).await?;
            db::set_folder_error(&self.inner.db, folder_id, 0, None).await?;
            logger::info(
                "调度",
                format!(
                    "启动目录同步：{}（{}）",
                    folder.name, folder.local_path
                ),
            );

            Ok(tauri::async_runtime::spawn({
                let engine = self.clone();
                let token = Arc::clone(&cancel);
                let forced = Arc::clone(&force_full);
                async move { engine.folder_loop(folder_id, token, forced).await }
            }))
        }
        .await;

        match spawned {
            Ok(handle) => self.attach(folder_id, &cancel, handle).await,
            Err(error) => {
                self.release(folder_id, &cancel).await;
                return Err(error);
            }
        }

        let _ = self.inner.app.emit("sync://status", self.status().await);

        Ok(())
    }

    /// 任务起来后补写句柄；若槽位在启动期间已被停止则回收任务。
    async fn attach(
        &self,
        folder_id: i64,
        cancel: &Arc<AtomicBool>,
        handle: tauri::async_runtime::JoinHandle<()>,
    ) {
        let mut controllers = self.inner.controllers.lock().await;
        match controllers.get_mut(&folder_id) {
            Some(item) if Arc::ptr_eq(&item.cancel, cancel) => item.handle = Some(handle),
            // 槽位已被其他启动接管，让刚起的任务自行退出，不覆盖新记录。
            _ => {
                cancel.store(true, Ordering::Relaxed);
                drop(handle);
            }
        }
    }

    /// 回收本次启动占用的槽位，槽位已属于其他启动时不动。
    async fn release(&self, folder_id: i64, cancel: &Arc<AtomicBool>) {
        let mut controllers = self.inner.controllers.lock().await;
        if controllers
            .get(&folder_id)
            .is_some_and(|item| Arc::ptr_eq(&item.cancel, cancel))
        {
            controllers.remove(&folder_id);
        }
    }

    pub async fn stop(&self, folder_id: i64) -> AppResult<()> {
        // 只置取消标志，不强杀任务：让当前一轮扫描/传输自然收尾，
        // 避免在文件替换、分片合并中途被切断留下半文件。槽位保留到循环自己退出。
        if let Some(controller) = self.inner.controllers.lock().await.get_mut(&folder_id) {
            controller.cancel.store(true, Ordering::Relaxed);
        }
        logger::info("调度", format!("停止目录同步：{folder_id}"));
        db::set_folder_watch(&self.inner.db, folder_id, watch::STOPPED).await?;
        let _ = self.inner.app.emit("sync://status", self.status().await);

        Ok(())
    }

    /// 提交一次手动扫描：登记后立即返回，实际扫描在后台执行。
    pub async fn submit_scan(&self, folder_id: i64) -> AppResult<()> {
        self.submit_manual(folder_id, manual::SCAN).await
    }

    /// 提交一次手动同步：登记后立即返回，队列排空在后台执行。
    pub async fn submit_run(&self, folder_id: i64) -> AppResult<()> {
        self.submit_manual(folder_id, manual::RUN).await
    }

    /// 手动任务只有一个槽位，重复提交直接拒绝，避免前端反复点造成排队。
    async fn submit_manual(&self, folder_id: i64, kind: i32) -> AppResult<()> {
        // 闸门关闭时不放行手动任务，避免用户在断网 / 计费网络下看到无意义的失败。
        if !self.inner.gate.should_run() {
            return Err(AppError::Api("当前网络不满足同步条件，请稍后再试".to_string()));
        }
        let folder = db::get_sync_folder(&self.inner.db, folder_id)
            .await?
            .ok_or_else(|| AppError::Api("目录配置不存在".to_string()))?;
        {
            let mut manual = self.inner.manual.lock().await;
            if manual.contains_key(&folder_id) {
                return Err(AppError::Api("该目录正在执行手动任务，请稍后再试".to_string()));
            }
            manual.insert(folder_id, kind);
        }

        let engine = self.clone();
        tauri::async_runtime::spawn(async move {
            let result = match kind {
                manual::SCAN => engine.scan_now(folder_id).await,
                _ => engine.run_now(folder_id).await,
            };
            match result {
                // 手动任务跑通说明目录当前可用，顺手清掉此前残留的错误。
                Ok(()) => {
                    let _ = db::set_folder_error(&engine.inner.db, folder_id, 0, None).await;
                }
                Err(error) => {
                    let message = error.to_string();
                    logger::error("手动", format!("目录 {} 手动任务失败：{message}", folder.name));
                    // 抢不到目录锁只是忙，不是真错误，避免污染错误列。
                    if message != MANUAL_BUSY_MSG {
                        let _ =
                            db::set_folder_error(&engine.inner.db, folder_id, 1, Some(&message))
                                .await;
                    }
                }
            }
            engine.inner.manual.lock().await.remove(&folder_id);
            let _ = engine.inner.app.emit("sync://status", engine.status().await);
        });

        // 立刻推一次状态，前端提交后马上能显示"扫描中 / 同步中"。
        let _ = self.inner.app.emit("sync://status", self.status().await);
        Ok(())
    }

    /// 立即执行一次全量扫描：只把变化写入队列，不处理上传/下载。
    pub async fn scan_now(&self, folder_id: i64) -> AppResult<()> {
        let info = self.fresh_info().await?;
        let mut folder = db::get_sync_folder(&self.inner.db, folder_id)
            .await?
            .ok_or_else(|| AppError::Api("目录配置不存在".to_string()))?;

        // 与调度循环抢同一把目录锁，避免两条流水线同时改日志和临时分片。
        let gate = self.gate(folder_id).await;
        let Ok(_guard) =
            tokio::time::timeout(Duration::from_secs(SCAN_WAIT_SECS), gate.lock_owned()).await
        else {
            return Err(AppError::Api(MANUAL_BUSY_MSG.to_string()));
        };

        logger::info(
            "扫描",
            format!("开始手动扫描：{}（{}）", folder.name, folder.local_path),
        );
        let root_nas =
            remote::resolve_root(&self.inner.db, &self.inner.http, &info, &mut folder).await?;
        let root = db::ensure_root_res(&self.inner.db, folder.id, &folder.name, root_nas).await?;
        // 相册的扫描、导出与上传是一体的：两个手动入口都走同一媒体流水线。
        if media::is_media_folder(&folder) {
            self.tick_media(&folder, &root, &info, db::now()).await?;
            let _ = self.inner.app.emit("sync://status", self.status().await);
            return Ok(());
        }
        let rules_text = db::rules_text(&self.inner.db, folder.id).await.unwrap_or_default();
        let filter = Filter::from_folder(&folder, &rules_text);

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

        logger::info("扫描", format!("手动扫描完成：{}", folder.name));
        // 本地快照由调度循环自己维护，手动扫描后要求它重新全量校准；
        // 人工频次没有增量扫描，快照不参与判定，也不该顺带触发队列处理。
        if folder.feq_type != feq_type::MANUAL {
            if let Some(controller) = self.inner.controllers.lock().await.get(&folder_id) {
                controller.force_full.store(true, Ordering::Relaxed);
            }
        }
        let _ = self.inner.app.emit("sync://status", self.status().await);

        Ok(())
    }

    /// 立即处理指定目录的待同步队列（只排水，不扫描）。
    ///
    /// 只处理触发时已存在的日志（按 id 截止）；队列排空、目录被停止或重试退避
    /// 迟迟无进展时结束，剩余任务留给下次触发。
    pub async fn run_now(&self, folder_id: i64) -> AppResult<()> {
        let info = self.fresh_info().await?;
        let mut folder = db::get_sync_folder(&self.inner.db, folder_id)
            .await?
            .ok_or_else(|| AppError::Api("目录配置不存在".to_string()))?;

        // 与调度循环、手动扫描共用目录锁，同一目录始终只有一条流水线。
        let gate = self.gate(folder_id).await;
        let Ok(_guard) =
            tokio::time::timeout(Duration::from_secs(SCAN_WAIT_SECS), gate.lock_owned()).await
        else {
            return Err(AppError::Api(MANUAL_BUSY_MSG.to_string()));
        };

        logger::info(
            "同步",
            format!("开始手动同步：{}（{}）", folder.name, folder.local_path),
        );
        let root_nas =
            remote::resolve_root(&self.inner.db, &self.inner.http, &info, &mut folder).await?;
        let root = db::ensure_root_res(&self.inner.db, folder.id, &folder.name, root_nas).await?;
        // 相册目录的上传队列由媒体流水线驱动，同步同样走一遍扫描-导出-上传。
        if media::is_media_folder(&folder) {
            self.tick_media(&folder, &root, &info, db::now()).await?;
            let _ = self.inner.app.emit("sync://status", self.status().await);
            return Ok(());
        }

        let Some(cutoff) = db::max_log_id(&self.inner.db, folder.id).await? else {
            logger::info("同步", format!("同步队列为空：{}", folder.name));
            let _ = self.inner.app.emit("sync://status", self.status().await);
            return Ok(());
        };
        let total = db::unfinished_logs(&self.inner.db, folder.id, cutoff).await?;
        let mut downloaded = false;
        let mut waited = false;
        loop {
            // 处理期间用户停止目录时尽快收尾，剩余任务保持原状态。
            let stopped = db::get_sync_folder(&self.inner.db, folder_id)
                .await?
                .map(|item| item.watch == watch::STOPPED || item.row_status != row_status::ENABLED)
                .unwrap_or(true);
            if stopped {
                break;
            }

            let before = db::unfinished_logs(&self.inner.db, folder.id, cutoff).await?;
            if before == 0 {
                break;
            }
            upload::process(
                &self.inner.db,
                &self.inner.http,
                &info,
                &folder,
                &root,
                &self.inner.transfer,
                BATCH,
                Some(cutoff),
            )
            .await?;
            let written = download::process(
                &self.inner.db,
                &self.inner.http,
                &info,
                &folder,
                &root,
                &self.inner.transfer,
                BATCH,
                Some(cutoff),
            )
            .await?;
            downloaded |= !written.is_empty();

            let after = db::unfinished_logs(&self.inner.db, folder.id, cutoff).await?;
            if after == 0 {
                break;
            }
            if after == before {
                // 一批下去毫无进展：多半都在失败退避中，给一次秒级退避机会后收尾。
                if waited {
                    break;
                }
                waited = true;
                tokio::time::sleep(Duration::from_secs(RUN_RETRY_WAIT_SECS)).await;
            } else {
                waited = false;
            }
        }

        // 下载写盘无法回写调度循环的内存快照，用强制校准兜底；
        // 人工频次没有事件侦听与增量扫描，不存在回传问题。
        if downloaded && folder.feq_type != feq_type::MANUAL {
            if let Some(controller) = self.inner.controllers.lock().await.get(&folder_id) {
                controller.force_full.store(true, Ordering::Relaxed);
            }
        }
        let leftover = db::unfinished_logs(&self.inner.db, folder.id, cutoff).await?;
        logger::info(
            "同步",
            format!(
                "手动同步完成：{}，处理 {} 条，遗留 {} 条待重试",
                folder.name,
                total.saturating_sub(leftover),
                leftover
            ),
        );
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
        let Some(info) = crate::session::load_cached(&self.inner.data_dir)
            .filter(|info| info.is_bound())
        else {
            return Vec::new();
        };
        let Ok(folders) = db::list_sync_folders(&self.inner.db, info.terminal_id).await else {
            return Vec::new();
        };
        // 全部目录的待处理数量一次 GROUP BY 取回，避免逐目录两次 COUNT。
        let counts = db::folder_pending_counts(&self.inner.db)
            .await
            .unwrap_or_default();
        let manual_tasks = self.inner.manual.lock().await.clone();

        let mut result = Vec::new();
        for folder in folders {
            if folder.row_status != row_status::ENABLED {
                continue;
            }

            let upload_count = counts
                .get(&(folder.id, direction::UPLOAD))
                .copied()
                .unwrap_or(0);
            let download_count = counts
                .get(&(folder.id, direction::DOWNLOAD))
                .copied()
                .unwrap_or(0);
            result.push(FolderStatus {
                folder_id: folder.id.to_string(),
                name: folder.name,
                local_path: folder.local_path,
                sync: folder.sync,
                watch: folder.watch,
                pending_upload: upload_count,
                pending_download: download_count,
                error: folder.error_message.unwrap_or_default(),
                last_time: folder.last_time,
                manual: manual_tasks.get(&folder.id).copied().unwrap_or(manual::NONE),
            });
        }

        result
    }

    async fn folder_loop(
        &self,
        folder_id: i64,
        cancel: Arc<AtomicBool>,
        force_full: Arc<AtomicBool>,
    ) {
        let mut state = FolderState::default();
        loop {
            if cancel.load(Ordering::Relaxed) {
                break;
            }

            // 闸门关闭（断网、仅 WiFi 下走计费网络、全局退避窗口）时整体挂起：
            // 不改目录状态、不写错误列，语义是「暂停」而不是「停止」。
            if !self.inner.gate.should_run() {
                self.inner.gate.wait_ready().await;
                continue;
            }

            // 手动扫描持锁期间等待，一个 tick 只允许一条流水线执行。
            let gate = self.gate(folder_id).await;
            let _guard = gate.lock_owned().await;

            match self.tick(folder_id, &mut state, &force_full).await {
                Ok(()) => {
                    // 网络恢复：把此前因断网判死的日志重新排队。
                    if self.inner.gate.record_success() {
                        logger::info("调度", "网络恢复，重新排队失败日志");
                        self.revive_failed_logs().await;
                    }
                    state.ticks = state.ticks.wrapping_add(1);
                    if state.ticks % STATUS_EMIT_TICKS == 0 {
                        let _ = self.inner.app.emit("sync://status", self.status().await);
                    }
                }
                Err(error) => {
                    let message = error.to_string();
                    if matches!(&error, AppError::Stopped) {
                        logger::info("调度", format!("目录同步结束：{folder_id}"));
                        break;
                    }
                    // 鉴权失败说明令牌被提前作废，换到新令牌后还要把判死的日志重新排队。
                    if matches!(&error, AppError::Unauthorized(_)) {
                        self.renew_forced(folder_id).await;
                    }
                    logger::error("调度", format!("目录 {folder_id} 同步失败：{message}"));
                    let _ = db::set_folder_error(&self.inner.db, folder_id, 1, Some(&message)).await;
                    let _ = self.inner.app.emit("sync://status", self.status().await);
                    // 网络不可达推进全局退避，其他错误保持固定间隔重试。
                    let delay = if error.is_network() || matches!(&error, AppError::Http(_)) {
                        self.inner.gate.record_failure()
                    } else {
                        Duration::from_secs(ERROR_RETRY_SECS)
                    };
                    tokio::time::sleep(delay).await;
                }
            }

            tokio::time::sleep(Duration::from_secs(TICK_SECS)).await;
        }

        // 循环自行结束时清理控制器，避免残留记录让目录无法重新启动。
        self.release(folder_id, &cancel).await;
        let _ = self.inner.app.emit("sync://status", self.status().await);
    }

    async fn tick(
        &self,
        folder_id: i64,
        state: &mut FolderState,
        force_full: &AtomicBool,
    ) -> AppResult<()> {
        let info = self.fresh_info().await?;
        let Some(mut folder) = db::get_sync_folder(&self.inner.db, folder_id).await? else {
            return Err(AppError::Stopped);
        };
        if folder.row_status != row_status::ENABLED || folder.watch == watch::STOPPED {
            return Err(AppError::Stopped);
        }

        let now = db::now();
        // 手动扫描后跳过调度时间限制，用一次全量扫描对齐本地快照。
        let forced = force_full.swap(false, Ordering::Relaxed);
        if !forced && !is_due(&folder, now) {
            return Ok(());
        }

        let root_nas =
            remote::resolve_root(&self.inner.db, &self.inner.http, &info, &mut folder).await?;
        let root = db::ensure_root_res(&self.inner.db, folder.id, &folder.name, root_nas).await?;

        // 相册数据源扫描 MediaStore 而不是文件树：只上传、不建目录监听、不跑下载流程。
        if media::is_media_folder(&folder) {
            if !crate::plugins::media_plugin::MediaBridge::new(&self.inner.app).supported() {
                let message = "相册备份仅支持 Android 客户端";
                db::set_folder_error(&self.inner.db, folder.id, 1, Some(message)).await?;
                logger::warn("相册", format!("{}：{message}", folder.name));
                // 不支持的平台直接结束目录循环，避免每秒重试刷错误。
                return Err(AppError::Stopped);
            }
            return self.tick_media(&folder, &root, &info, now).await;
        }

        let rules_text = db::rules_text(&self.inner.db, folder.id).await.unwrap_or_default();
        let filter = Filter::from_folder(&folder, &rules_text);
        let day = now / MILLIS_PER_DAY;
        let watch_root = paths::native_root(&folder.local_path);
        // 实时上传目录使用事件监听；其他频次和下载目录保持原有定时扫描。
        let watcher_ready = folder.feq_type == feq_type::REALTIME
            && allows_upload(folder.sync)
            && ensure_watcher(state, &watch_root, &folder.name).await;
        if folder.feq_type != feq_type::REALTIME || !allows_upload(folder.sync) {
            state.watcher = None;
            state.watcher_retry = None;
        }

        let full = forced || !state.initialized || state.day != day;
        if full {
            let clean_root = paths::native_root(&folder.local_path);
            // 回收副本清理与备份清理各自独立：独立开关、独立保留天数、独立记账，
            // 互不阻塞——回收副本读取台账失败不再连带跳过备份清理。
            // 两者都放在全量扫描之前，扫描失败当天仍重试，不会因扫描失败等一整天。
            if state.trash_clean_day != day {
                if self.inner.trash_auto_clean.load(Ordering::Relaxed) {
                    // 同一本地根可能被多个同步目录共用，副本目录也共用；一起参与台账判定与过期清理。
                    let folder_ids = match db::list_sync_folders(&self.inner.db, folder.terminal_id).await {
                        Ok(items) => items
                            .into_iter()
                            .filter(|item| paths::native_root(&item.local_path) == clean_root)
                            .map(|item| item.id)
                            .collect::<Vec<_>>(),
                        Err(error) => {
                            logger::warn("扫描", format!("读取同步目录列表失败，仅清理当前目录：{error}"));
                            vec![folder.id]
                        }
                    };
                    let retain = self.inner.trash_retain_days.load(Ordering::Relaxed);
                    if download::clean_trash(&clean_root, &self.inner.db, &folder_ids, retain).await {
                        state.trash_clean_day = day;
                    }
                } else {
                    state.trash_clean_day = day;
                }
            }
            if state.backup_clean_day != day {
                if self.inner.backup_auto_clean.load(Ordering::Relaxed) {
                    let retain = self.inner.backup_retain_days.load(Ordering::Relaxed);
                    download::clean_backup(&clean_root, retain).await;
                }
                state.backup_clean_day = day;
            }
            // 全量扫描前的变化会被本次扫描覆盖，扫描期间的新变化继续保留。
            if let Some(current) = &state.watcher {
                current.take_changes();
            }
            logger::info("扫描", format!("开始本地全量扫描：{}（{}）", folder.name, folder.local_path));
            state.snapshot = local::full_scan(&self.inner.db, &folder, &root, &filter).await?;
            // 本地原始文件清理放在全量扫描之后：先由扫描把本轮磁盘变更落实到台账
            // （scan 状态 / size / mtime），再只清理 scan=NORMAL 且磁盘版本与台账
            // 完全一致、并超过保留期的文件。扫描失败时当天不清理，下一轮重试。
            if folder.sync == sync_mode::UPLOAD
                && folder.inc == boolean::YES
                && folder.auto_clean == boolean::YES
                && folder.keep_days > 0
                && state.local_clean_day != day
            {
                if download::clean_local_files(
                    &clean_root,
                    &self.inner.db,
                    &folder,
                    folder.keep_days,
                    now,
                )
                .await
                {
                    state.local_clean_day = day;
                }
            }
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
            None,
        )
        .await?;
        let written = download::process(
            &self.inner.db,
            &self.inner.http,
            &info,
            &folder,
            &root,
            &self.inner.transfer,
            BATCH,
            None,
        )
        .await?;
        // 下载写盘被事件抑制，回写快照后下面几轮增量扫描才不会把它们当成新增再上传。
        local::remember_paths(&mut state.snapshot, &watch_root, &written);

        db::set_folder_ok(&self.inner.db, folder.id, now, next_time(&folder, now)).await?;

        Ok(())
    }

    /// 相册备份的一次调度：扫描 MediaStore、导出原图，再走通用上传队列。
    async fn tick_media(
        &self,
        folder: &nas_cfg_folder::Model,
        root: &db::nas_res_file::Model,
        info: &TerminalInfo,
        now: i64,
    ) -> AppResult<()> {
        let backend = crate::plugins::media_plugin::MediaBridge::new(&self.inner.app);
        backend.watch().await?;
        // 事件只是加速手段，generation 与水位线才是完整性保证。
        let _ = backend.take_dirty().await.unwrap_or(false);
        media::tick(&self.inner.db, folder, root, &backend).await?;

        let cache = media::cache_root(&self.inner.data_dir);
        media::materialize(&self.inner.db, folder, &backend, &cache, BATCH).await?;
        upload::process(
            &self.inner.db,
            &self.inner.http,
            info,
            folder,
            root,
            &self.inner.transfer,
            BATCH,
            None,
        )
        .await?;
        media::cleanup_cache(&cache, folder.id);

        db::set_folder_ok(&self.inner.db, folder.id, now, next_time(folder, now)).await?;

        Ok(())
    }
}

/// 读取已绑定的授权信息。令牌过期不算未绑定，刷新还要用到 `refresh_token`。
fn bound_info(data_dir: &Path) -> AppResult<TerminalInfo> {
    crate::session::load_cached(data_dir)
        .filter(|info| !info.access_token.is_empty())
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))
}

fn is_due(folder: &nas_cfg_folder::Model, now: i64) -> bool {
    is_due_kind(folder.feq_type, folder.next_time, now)
}

fn is_due_kind(freq: i32, scheduled: i64, now: i64) -> bool {
    match freq {
        feq_type::INTERVAL | feq_type::AT => scheduled <= now,
        feq_type::REALTIME => true,
        feq_type::MANUAL => false,
        // 未知频率不能当成「每次都到期」，否则 uncontrolled 数据会让调度每秒全扫。
        _ => false,
    }
}

fn next_time(folder: &nas_cfg_folder::Model, now: i64) -> i64 {
    match folder.feq_type {
        feq_type::INTERVAL | feq_type::AT => now.saturating_add(interval_millis(folder.feq_qty, folder.feq_unit)),
        _ => now,
    }
}

/// 周期数量与单位都设上界，并用饱和乘法兜底，避免超大配置溢出成负数后恒到期。
fn interval_millis(qty: i32, uom: i32) -> i64 {
    let qty = (qty.max(1) as i64).min(MAX_FEQ_QTY as i64);
    let seconds = feq_unit::seconds(uom).max(1);
    qty.saturating_mul(seconds).saturating_mul(1000)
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

    #[test]
    fn clamps_interval_quantity() {
        let now = 1_800_000_000_000_i64;
        let small = interval_millis(5, feq_unit::MINUTE);
        assert_eq!(small, 300_000);
        assert!(interval_millis(i32::MAX, feq_unit::YEAR) > 0);
        assert_eq!(
            interval_millis(i32::MAX, feq_unit::YEAR),
            interval_millis(MAX_FEQ_QTY, feq_unit::YEAR)
        );
        assert!(now.saturating_add(interval_millis(i32::MAX, feq_unit::YEAR)) > now);
    }

    #[test]
    fn unknown_frequency_is_not_always_due() {
        assert!(is_due_kind(feq_type::INTERVAL, 100, 101));
        assert!(!is_due_kind(feq_type::INTERVAL, 101, 100));
        assert!(is_due_kind(feq_type::REALTIME, 100, 0));
        assert!(!is_due_kind(feq_type::MANUAL, 100, 999));
        assert!(!is_due_kind(-1, 100, 999));
    }
}
