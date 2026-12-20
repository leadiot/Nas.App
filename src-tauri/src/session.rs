use crate::api::BindResult;
use crate::error::AppResult;
use crate::logger;
use crate::secret;
use base64::Engine as _;
use serde::{Deserialize, Serialize};
use std::fs;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

pub const INFO_FILE: &str = "info.json";

/// 离线宽限期：刷新因断网/服务不可达失败时，距上次联网验证在该时长内仍允许进入主界面。
/// 超过宽限期仍未验证成功，则要求联网重新验证（回绑定页），避免失效凭证被无限期放行。
pub const OFFLINE_GRACE_SECS: i64 = 7 * 24 * 3600;

/// 授权文件写入串行化，避免并发刷新时互相覆盖临时文件。
static SAVE_LOCK: Mutex<()> = Mutex::new(());

/// 进程内授权信息缓存。info.json 只由本进程写入，而调度每秒、几乎每个命令都要读取，
/// 每次都读盘并做平台解密没有意义；所有写入都经过 `save`，缓存随之更新。
static CACHE: LazyLock<Mutex<Option<(PathBuf, Option<TerminalInfo>)>>> =
    LazyLock::new(|| Mutex::new(None));

/// 读取授权信息，优先使用进程内缓存。
pub fn load_cached(dir: &Path) -> Option<TerminalInfo> {
    let mut cache = CACHE.lock().unwrap_or_else(|error| error.into_inner());
    if let Some((cached_dir, info)) = cache.as_ref() {
        if cached_dir == dir {
            return info.clone();
        }
    }

    let info = TerminalInfo::load(dir);
    *cache = Some((dir.to_path_buf(), info.clone()));
    info
}

fn cache_store(dir: &Path, info: Option<TerminalInfo>) {
    let mut cache = CACHE.lock().unwrap_or_else(|error| error.into_inner());
    *cache = Some((dir.to_path_buf(), info));
}

/// 令牌刷新的全局串行锁：调度器与手动刷新命令共用，避免并发刷新互相覆盖令牌。
static REFRESH_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub async fn refresh_lock() -> tokio::sync::MutexGuard<'static, ()> {
    REFRESH_LOCK.lock().await
}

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
    /// 最近一次联网验证（绑定/刷新成功）的 Unix 秒。0 表示尚未验证过（旧文件升级而来）。
    pub last_verified: i64,
    /// 服务端稳定标识，用于地址切换时判定是否同一台服务端。空串表示存量客户端尚未获取。
    pub server_id: String,
}

/// 返回给前端的终端信息视图。
///
/// 访问令牌与刷新令牌只留在 Rust 侧的 `info.json`，不跨 WebView 边界传给 JS；
/// 前端用 `bound` 判断登录态，用其余字段做展示与目录归属判断。
/// 用户编码仅用于「我的」页展示，随视图下发但不含任何令牌。
/// 字段名保持 snake_case，与旧版 `TerminalInfo` 序列化结果一致，前端无需改动读取路径。
#[derive(Debug, Clone, Default, Serialize)]
pub struct TerminalStatusView {
    pub id: i64,
    pub host: String,
    pub user_id: i64,
    pub user_codes: String,
    pub user_names: String,
    pub avatar: String,
    pub terminal_id: i64,
    pub terminal_codes: String,
    pub terminal_names: String,
    pub expires_time: i64,
    pub expired_time: i64,
    pub bound: bool,
    /// 是否持有 refresh_token：启动判定的真正依据（access_token 过期不等于要重新绑定）。
    pub can_refresh: bool,
    /// 刷新失败时是否仍允许离线进入主界面（宽限期内）。
    pub offline_ok: bool,
}

impl From<&TerminalInfo> for TerminalStatusView {
    fn from(info: &TerminalInfo) -> Self {
        Self {
            id: info.id,
            host: info.host.clone(),
            user_id: info.user_id,
            user_codes: info.user_codes.clone(),
            user_names: info.user_names.clone(),
            avatar: info.avatar.clone(),
            terminal_id: info.terminal_id,
            terminal_codes: info.terminal_codes.clone(),
            terminal_names: info.terminal_names.clone(),
            expires_time: info.expires_time,
            expired_time: info.expired_time,
            bound: info.is_bound(),
            can_refresh: info.has_refresh_token(),
            offline_ok: info.offline_allowed(),
        }
    }
}

impl TerminalInfo {
    pub fn load(dir: &Path) -> Option<Self> {
        let text = fs::read_to_string(dir.join(INFO_FILE)).ok()?;
        let json = match text.strip_prefix(secret::PREFIX) {
            Some(body) => {
                let cipher = base64::engine::general_purpose::STANDARD
                    .decode(body.trim())
                    .ok()?;
                String::from_utf8(secret::unprotect(&cipher).ok()?).ok()?
            }
            // 旧版本与旧客户端留下的明文文件继续可读，下次保存时升级为密文。
            None => text,
        };

        serde_json::from_str(&json).ok()
    }

    pub fn save(&self, dir: &Path) -> AppResult<()> {
        fs::create_dir_all(dir)?;
        let text = serde_json::to_string_pretty(self)?;
        let body = match secret::protect(text.as_bytes()) {
            Ok(Some(cipher)) => format!(
                "{}{}\n",
                secret::PREFIX,
                base64::engine::general_purpose::STANDARD.encode(cipher)
            ),
            // 加密不可用时回到明文：宁可降级也不能让用户登录不上。
            Ok(None) => text,
            Err(error) => {
                logger::warn("授权", format!("令牌本地加密失败，按明文保存：{error}"));
                text
            }
        };
        // 直接覆盖会让并发读取看到半截内容，先写临时文件再原子替换。
        let target = dir.join(INFO_FILE);
        let temp = dir.join(format!("{INFO_FILE}.tmp"));
        let _lock = SAVE_LOCK.lock().unwrap_or_else(|error| error.into_inner());
        fs::write(&temp, &body)?;
        // 不支持加密的平台仍是明文，至少限制为当前用户可读写。
        #[cfg(unix)]
        fs::set_permissions(&temp, fs::Permissions::from_mode(0o600))?;
        fs::rename(&temp, target)?;
        cache_store(dir, Some(self.clone()));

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
            server_id: result.server_id,
            ..Default::default()
        };
        info.apply_expires(result.expires);
        info.mark_verified();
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

    /// 是否持有 refresh_token。access_token 过期后仍可靠它续期，不应据此要求重新绑定。
    pub fn has_refresh_token(&self) -> bool {
        !self.refresh_token.is_empty()
    }

    /// 记录一次成功的联网验证（绑定/刷新）。
    pub fn mark_verified(&mut self) {
        self.last_verified = chrono::Utc::now().timestamp();
    }

    /// 离线是否仍在宽限期内：持有 refresh_token 且距上次验证未超期。
    /// 旧文件 `last_verified = 0` 视为从未验证，需先联网一次，避免失效凭证被无限期放行。
    pub fn offline_allowed(&self) -> bool {
        self.has_refresh_token()
            && chrono::Utc::now().timestamp() - self.last_verified <= OFFLINE_GRACE_SECS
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

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("nas-session-{tag}-{}", std::process::id()))
    }

    #[test]
    fn upgrades_plaintext_info_from_older_versions() {
        let dir = temp_dir("plain");
        fs::create_dir_all(&dir).expect("create dir");
        fs::write(
            dir.join(INFO_FILE),
            r#"{"host":"127.0.0.1:5000","access_token":"plain","refresh_token":"refresh"}"#,
        )
        .expect("write plain");

        let info = TerminalInfo::load(&dir).expect("历史明文应可读取");
        assert_eq!(info.access_token, "plain");
        assert_eq!(info.host, "127.0.0.1:5000");

        info.save(&dir).expect("升级保存");
        let raw = fs::read_to_string(dir.join(INFO_FILE)).expect("read raw");
        let encrypted = secret::protect(b"probe".as_slice()).expect("探测平台能力").is_some();
        if encrypted {
            assert!(raw.starts_with(secret::PREFIX), "应升级为密文");
            assert!(!raw.contains("plain"), "明文令牌不应留在盘上");
        } else {
            assert!(raw.contains("plain"), "不支持加密的平台保持明文");
        }
        assert_eq!(
            TerminalInfo::load(&dir).expect("升级后仍可读").access_token,
            "plain"
        );

        fs::remove_dir_all(&dir).ok();
    }

    #[cfg(windows)]
    #[test]
    fn keeps_tokens_encrypted_on_disk() {
        let dir = temp_dir("cipher");
        let info = TerminalInfo {
            host: "nas.example.com".to_string(),
            access_token: "secret-access".to_string(),
            refresh_token: "secret-refresh".to_string(),
            ..Default::default()
        };

        info.save(&dir).expect("save");
        let raw = fs::read_to_string(dir.join(INFO_FILE)).expect("read raw");
        assert!(raw.starts_with(secret::PREFIX));
        assert!(!raw.contains("secret-access"));
        assert!(!raw.contains("secret-refresh"));

        let loaded = TerminalInfo::load(&dir).expect("load");
        assert_eq!(loaded.access_token, "secret-access");
        assert_eq!(loaded.refresh_token, "secret-refresh");
        assert_eq!(loaded.host, "nas.example.com");

        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn ignores_corrupted_secret_file() {
        let dir = temp_dir("broken");
        fs::create_dir_all(&dir).expect("create dir");
        fs::write(
            dir.join(INFO_FILE),
            format!("{}not-base64!!", secret::PREFIX),
        )
        .expect("write broken");

        assert!(TerminalInfo::load(&dir).is_none(), "坏文件应视为未绑定");

        fs::remove_dir_all(&dir).ok();
    }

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
    fn offline_grace_window() {
        let mut info = TerminalInfo {
            refresh_token: "refresh".to_string(),
            ..Default::default()
        };
        // 旧文件升级而来：从未验证，不允许离线放行，需先联网一次。
        assert!(info.has_refresh_token());
        assert!(!info.offline_allowed());

        // 刚验证过：宽限期内允许离线进入。
        info.mark_verified();
        assert!(info.offline_allowed());

        // 超出宽限期：不再放行。
        info.last_verified = chrono::Utc::now().timestamp() - (OFFLINE_GRACE_SECS + 10);
        assert!(!info.offline_allowed());

        // 没有 refresh_token：一律不放行。
        let no_refresh = TerminalInfo::default();
        assert!(!no_refresh.has_refresh_token());
        assert!(!no_refresh.offline_allowed());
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

    #[test]
    fn status_view_never_exposes_tokens() {
        let info = TerminalInfo {
            host: "nas.example.com:5000".to_string(),
            user_codes: "secret-user-code".to_string(),
            user_names: "张三".to_string(),
            terminal_codes: "T10000000010".to_string(),
            terminal_names: "我的手机".to_string(),
            access_token: "access-secret".to_string(),
            refresh_token: "refresh-secret".to_string(),
            expired_time: chrono::Utc::now().timestamp() + 3600,
            ..Default::default()
        };

        let json = serde_json::to_string(&TerminalStatusView::from(&info))
            .expect("序列化终端视图失败");
        assert!(!json.contains("access-secret"), "不应包含访问令牌");
        assert!(!json.contains("refresh-secret"), "不应包含刷新令牌");
        assert!(
            json.contains("\"user_codes\":\"secret-user-code\""),
            "用户编码用于「我的」页展示"
        );
        assert!(!json.contains("access_token"), "不应出现令牌字段名");
        assert!(!json.contains("refresh_token"), "不应出现刷新令牌字段名");
        assert!(json.contains("\"bound\":true"), "应给出已绑定标志");
        assert!(json.contains("\"user_names\":\"张三\""), "保留展示字段");
        assert!(
            json.contains("\"terminal_codes\":\"T10000000010\""),
            "保留终端编码供目录归属判断"
        );
        assert!(json.contains("\"host\":\"nas.example.com:5000\""));
    }

    #[test]
    fn status_view_reports_unbound_after_logout() {
        let mut info = TerminalInfo {
            access_token: "access".to_string(),
            refresh_token: "refresh".to_string(),
            ..Default::default()
        };
        info.apply_expires(3600);
        assert!(TerminalStatusView::from(&info).bound);

        info.clear_token();
        assert!(!TerminalStatusView::from(&info).bound);
    }
}
