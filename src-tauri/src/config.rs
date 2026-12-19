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
    /// 桌面端关闭窗口行为：ask（每次询问）/ hide（隐藏到托盘）/ quit（退出）。
    /// 移动端无窗口概念，该字段不生效。
    pub close_action: String,
    /// 移动端图片查看器的滑动切换方向：vertical（默认，上下）/ horizontal（水平）。
    /// 只影响移动端查看器，桌面端不生效。
    pub image_swipe: String,
}

impl AppConfig {
    /// 收敛非法取值，避免手工编辑 config.json 或旧前端写入未知值导致行为异常。
    pub fn normalized(mut self) -> Self {
        if self.ui.image_swipe != "horizontal" {
            self.ui.image_swipe = "vertical".to_string();
        }
        self
    }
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
            close_action: "ask".to_string(),
            image_swipe: "vertical".to_string(),
        }
    }
}

fn config_path(dir: &Path) -> PathBuf {
    dir.join(CONFIG_FILE)
}

/// 读取配置，文件不存在或格式错误时返回默认配置；旧配置缺少新字段时由 serde 补默认值。
pub fn load(dir: &Path) -> AppConfig {
    fs::read_to_string(config_path(dir))
        .ok()
        .and_then(|text| serde_json::from_str::<AppConfig>(&text).ok())
        .unwrap_or_default()
        .normalized()
}

/// 写入配置到应用配置目录。
pub fn save(dir: &Path, config: &AppConfig) -> AppResult<()> {
    fs::create_dir_all(dir)?;
    let text = serde_json::to_string_pretty(&config.clone().normalized())?;
    fs::write(config_path(dir), text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn image_swipe_defaults_to_vertical() {
        assert_eq!(UiConfig::default().image_swipe, "vertical");
        // 旧 config.json 没有该字段时由 serde 补默认值。
        let config: AppConfig = serde_json::from_str(r#"{"ui":{"theme":"dark"}}"#).unwrap();
        assert_eq!(config.ui.image_swipe, "vertical");
        assert_eq!(config.ui.theme, "dark");
    }

    #[test]
    fn image_swipe_normalizes_unknown_values() {
        let mut config = AppConfig::default();
        config.ui.image_swipe = "horizontal".to_string();
        assert_eq!(config.clone().normalized().ui.image_swipe, "horizontal");
        config.ui.image_swipe = "diagonal".to_string();
        assert_eq!(config.normalized().ui.image_swipe, "vertical");
    }
}
