use crate::api::BindResult;
use crate::error::AppResult;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::sync::Mutex;

pub const INFO_FILE: &str = "info.json";

/// 授权文件写入串行化，避免并发刷新时互相覆盖临时文件。
static SAVE_LOCK: Mutex<()> = Mutex::new(());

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
        // 直接覆盖会让并发读取看到半截 JSON，先写临时文件再原子替换。
        let target = dir.join(INFO_FILE);
        let temp = dir.join(format!("{INFO_FILE}.tmp"));
        let _lock = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        fs::write(&temp, text)?;
        fs::rename(&temp, target)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reloads_token_atomically() {
        let dir = std::env::temp_dir().join(format!("nas-session-{}", std::process::id()));
        let mut info = TerminalInfo {
            host: "127.0.0.1:5000".to_string(),
            access_token: "old".to_string(),
            refresh_token: "refresh".to_string(),
            ..Default::default()
        };

        info.save(&dir).expect("first save");
        info.access_token = "new".to_string();
        info.save(&dir).expect("overwrite save");

        let loaded = TerminalInfo::load(&dir).expect("load info");
        assert_eq!(loaded.access_token, "new");
        assert_eq!(loaded.refresh_token, "refresh");
        assert!(
            !dir.join(format!("{INFO_FILE}.tmp")).exists(),
            "临时文件应已改名"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn renews_inside_final_five_minutes() {
        let mut info = TerminalInfo {
            access_token: "access".to_string(),
            refresh_token: "refresh".to_string(),
            ..Default::default()
        };
        // 有效期不足 5 分钟时已进入提前刷新窗口，但令牌本身还没失效。
        info.apply_expires(260);
        assert!(info.is_expires(), "临近过期应触发刷新");
        assert!(!info.is_expired());
        assert!(info.is_bound());

        info.apply_expires(7 * 24 * 3600);
        assert!(!info.is_expires(), "长效令牌无需刷新");

        // 彻底过期后 is_bound 失效，但仍要靠 refresh_token 续期。
        info.expired_time = chrono::Utc::now().timestamp() - 1;
        assert!(info.is_expired(), "有效期耗尽后不再算已绑定");
        assert!(!info.is_bound());
    }
}
