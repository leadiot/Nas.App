use crate::startup::AppEnvironment;
use sea_orm::DatabaseConnection;
use std::path::PathBuf;

/// 应用全局状态，由 Tauri 托管，可在命令中通过 `tauri::State` 获取。
pub struct AppState {
    pub environment: AppEnvironment,
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub db_path: PathBuf,
    pub db: DatabaseConnection,
    pub http: reqwest::Client,
}
