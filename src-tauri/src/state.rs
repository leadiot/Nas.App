use crate::startup::AppEnvironment;
use sea_orm::DatabaseConnection;
use std::path::PathBuf;
#[cfg(desktop)]
use std::sync::atomic::AtomicBool;
#[cfg(desktop)]
use std::sync::Arc;

/// 应用全局状态，由 Tauri 托管，可在命令中通过 `tauri::State` 获取。
pub struct AppState {
    pub environment: AppEnvironment,
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub db_path: PathBuf,
    pub db: DatabaseConnection,
    pub http: reqwest::Client,
    /// 关闭确认的闸门：ask 模式下由前端决策或超时兜底置位，防止重复动作。
    #[cfg(desktop)]
    pub close_decided: Arc<AtomicBool>,
}
