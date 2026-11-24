use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const CONFIG_FILE: &str = "config.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub server: ServerConfig,
    pub sync: SyncConfig,
    pub ui: UiConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
    pub use_https: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncConfig {
    pub concurrency: u8,
    pub chunk_size_mb: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: String,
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
            server: ServerConfig::default(),
            sync: SyncConfig::default(),
            ui: UiConfig::default(),
        }
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: String::new(),
            port: 8080,
            use_https: false,
        }
    }
}

impl Default for SyncConfig {
    fn default() -> Self {
        Self {
            concurrency: 4,
            chunk_size_mb: 4,
        }
    }
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: "system".to_string(),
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
