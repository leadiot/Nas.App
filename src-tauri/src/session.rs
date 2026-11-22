use crate::api::BindResult;
use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

pub const INFO_FILE: &str = "info.json";

/// 终端授权信息，与原客户端 `info.json` 字段保持一致。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TerminalInfo {
    pub id: i64,
    pub host: String,
    pub user_id: i64,
    pub user_codes: String,
    pub user_names: String,
    pub avatar: String,
    pub terminal_id: i64,
    pub terminal_codes: String,
    pub terminal_names: String,
    pub access_token: String,
    pub refresh_token: String,
    /// 临近过期时间（提前 5 分钟）
    pub expires_time: i64,
    /// 最终过期时间
    pub expired_time: i64,
}

impl TerminalInfo {
    pub fn load(dir: &Path) -> Option<Self> {
        let text = fs::read_to_string(dir.join(INFO_FILE)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self, dir: &Path) -> AppResult<()> {
        fs::create_dir_all(dir)?;
        let text = serde_json::to_string_pretty(self)?;
        fs::write(dir.join(INFO_FILE), text)?;
        Ok(())
    }

    pub fn from_bind(host: &str, result: BindResult) -> Self {
        let mut info = TerminalInfo {
            id: result.id,
            host: host.trim().to_string(),
            user_id: result.user_id,
            user_codes: result.user_codes,
            user_names: result.user_names,
            avatar: result.avatar,
            terminal_id: result.terminal_id,
            terminal_codes: result.terminal_codes,
            terminal_names: result.terminal_names,
            access_token: result.access_token,
            refresh_token: result.refresh_token,
            ..Default::default()
        };
        info.apply_expires(result.expires);
        info
    }

    pub fn apply_expires(&mut self, expires: i64) {
        let now = chrono::Utc::now().timestamp();
        self.expired_time = now + expires.max(0);
        self.expires_time = self.expired_time - 5 * 60;
    }

    /// 是否需要刷新令牌
    pub fn is_expires(&self) -> bool {
        chrono::Utc::now().timestamp() > self.expires_time
    }

    /// 是否已经过期
    pub fn is_expired(&self) -> bool {
        chrono::Utc::now().timestamp() > self.expired_time
    }

    pub fn is_bound(&self) -> bool {
        !self.access_token.is_empty() && !self.is_expired()
    }

    /// 登出后保留主机信息，清空令牌与有效期。
    pub fn clear_token(&mut self) {
        self.access_token.clear();
        self.refresh_token.clear();
        self.expires_time = 0;
        self.expired_time = 0;
    }
}
