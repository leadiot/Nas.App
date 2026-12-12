use crate::error::AppResult;
use crate::sync::model::DEFAULT_CHUNK;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG_FILE: &str = "config.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub sync: SyncConfig,
    pub ui: UiConfig,
    pub backup: BackupConfig,
    pub trash: TrashConfig,
    pub debug: DebugConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncConfig {
    pub concurrency: u8,
    pub chunk_size_mb: u32,
    /// 是否仅在 WiFi（不计费网络）下同步；移动端默认开启，桌面端恒为可用网络故不生效。
    pub wifi_only: bool,
}

/// 备份文件自动清理：数据库迁移备份与同步覆盖前备份共用一套保留天数。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupConfig {
    /// 是否自动清理过期备份文件。
    pub auto_clean: bool,
    /// 备份保留天数，超过该天数的备份文件被删除。
    pub retain_days: u32,
}

/// 回收站（逻辑删除副本）自动清理：与覆盖备份独立配置保留天数与开关。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct TrashConfig {
    /// 是否自动清理过期的回收副本。
    pub auto_clean: bool,
    /// 回收副本保留天数，从删除发生时刻起算，超过即被删除。
    pub retain_days: u32,
}

/// 调试模式：全局统一开关，开启后日志最低输出级别降为 DEBUG，
/// 前端入口为「我的 → 版本号」连续点击 5 次，状态持久化在这里。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DebugConfig {
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    /// 明暗模式：system / light / dark。
    pub theme: String,
    /// 界面主题色板，如 china；取值与前端 palettes.js 一致。
    pub palette: String,
    pub remember_window: bool,
    /// 是否启用 WebView 默认右键菜单。
    pub context_menu: bool,
    /// 是否启用 WebView 默认快捷键（刷新、开发者工具等）。
    pub browser_shortcuts: bool,
    /// 是否启用 Ctrl+1 / Ctrl+2 目录快捷键。
    pub app_shortcuts: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            sync: SyncConfig::default(),
            ui: UiConfig::default(),
            backup: BackupConfig::default(),
            trash: TrashConfig::default(),
            debug: DebugConfig::default(),
        }
    }
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            concurrency: 4,
            chunk_size_mb: DEFAULT_CHUNK,
            wifi_only: true,
        }
    }
}

impl Default for BackupConfig {
    fn default() -> Self {
        Self {
            auto_clean: true,
            retain_days: 30,
        }
    }
}

impl Default for TrashConfig {
    fn default() -> Self {
        Self {
            auto_clean: true,
            retain_days: 30,
        }
    }
}

impl Default for DebugConfig {
    fn default() -> Self {
        Self { enabled: false }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
            palette: "china".to_string(),
            remember_window: true,
            context_menu: false,
            browser_shortcuts: false,
            app_shortcuts: true,
        }
    }
}

fn config_path(dir: &Path) -> PathBuf {
    dir.join(CONFIG_FILE)
}

/// 读取配置，文件不存在或格式错误时返回默认配置。
pub fn load(dir: &Path) -> AppConfig {
    fs::read_to_string(config_path(dir))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// 写入配置到应用配置目录。
pub fn save(dir: &Path, config: &AppConfig) -> AppResult<()> {
    fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(config)?;
    fs::write(config_path(dir), text)?;
    Ok(())
}
