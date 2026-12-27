//! 用户可维护的文件后缀 → kind 映射（复用服务端 scm_res_ext）。
//!
//! 服务端是唯一权威规则源：在线全量拉取并覆盖本地快照，离线读同 host + server_id
//! 的快照并标记 stale；进程内缓存同时供同步引擎使用，保证本地分类过滤与服务端同源。

use super::{api_url, get_query};
use crate::error::AppResult;
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

const SNAPSHOT_PREFIX: &str = "res_ext_rules";

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResExtRule {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub kind: i64,
    pub codec: String,
    pub namec: String,
    pub mime: String,
    pub sign: String,
}

/// 规则查询结果：stale 为 true 表示本次来自离线快照而非实时服务端响应。
#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResExtRulesResult {
    pub rules: Vec<ResExtRule>,
    pub stale: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Snapshot {
    rules: Vec<ResExtRule>,
}

#[derive(Debug, Clone)]
struct RuleCache {
    key: String,
    rules: Vec<ResExtRule>,
}

static SNAPSHOT_DIR: LazyLock<Mutex<Option<PathBuf>>> = LazyLock::new(|| Mutex::new(None));
static CACHE: LazyLock<Mutex<Option<RuleCache>>> = LazyLock::new(|| Mutex::new(None));
static SAVE_LOCK: Mutex<()> = Mutex::new(());

/// 由 lib.rs setup 注入数据目录，快照与 info.json 同目录。
pub fn set_snapshot_dir(dir: PathBuf) {
    let mut guard = SNAPSHOT_DIR.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(dir);
}

fn snapshot_dir() -> Option<PathBuf> {
    SNAPSHOT_DIR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

fn normalize_codec(codec: &str) -> String {
    codec
        .trim()
        .trim_start_matches('.')
        .trim()
        .to_ascii_lowercase()
}

fn normalize_rules(list: Vec<ResExtRule>) -> Vec<ResExtRule> {
    let mut seen = HashSet::new();
    let mut rules = Vec::new();
    for mut rule in list {
        rule.codec = normalize_codec(&rule.codec);
        if rule.codec.is_empty() || rule.kind <= 0 || !seen.insert(rule.codec.clone()) {
            continue;
        }
        rules.push(rule);
    }
    rules
}

/// 按 host + server_id 隔离快照，避免切换服务器后串用旧规则。
fn cache_key(info: &TerminalInfo) -> String {
    let host = info.host.trim().trim_end_matches('/').to_ascii_lowercase();
    format!("{}|{}", host, info.server_id.trim())
}

fn snapshot_path(dir: &Path, key: &str) -> PathBuf {
    let hash = md5::compute(key.as_bytes());
    dir.join(format!("{SNAPSHOT_PREFIX}-{hash:x}.json"))
}

fn read_snapshot(dir: &Path, key: &str) -> Option<Vec<ResExtRule>> {
    let text = fs::read_to_string(snapshot_path(dir, key)).ok()?;
    let snapshot: Snapshot = serde_json::from_str(&text).ok()?;
    Some(normalize_rules(snapshot.rules))
}

fn write_snapshot(dir: &Path, key: &str, rules: &[ResExtRule]) {
    let _guard = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    if fs::create_dir_all(dir).is_err() {
        return;
    }
    let target = snapshot_path(dir, key);
    let temp = dir.join(format!(
        "{SNAPSHOT_PREFIX}-{}.tmp",
        std::process::id()
    ));
    let body = serde_json::to_string(&Snapshot {
        rules: rules.to_vec(),
    });
    if let Ok(body) = body {
        if fs::write(&temp, body).is_ok() {
            let _ = fs::rename(&temp, &target);
        }
    }
}

fn set_cache(key: &str, rules: Vec<ResExtRule>) {
    let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = Some(RuleCache {
        key: key.to_string(),
        rules,
    });
}

fn cached_rules(key: &str) -> Option<Vec<ResExtRule>> {
    let guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    match guard.as_ref() {
        Some(cache) if cache.key == key => Some(cache.rules.clone()),
        _ => None,
    }
}

/// 当前会话的规则快照（供同步引擎在前端尚未拉取时使用）。
fn current_rules() -> Option<Vec<ResExtRule>> {
    let dir = snapshot_dir()?;
    let info = crate::session::load_cached(&dir)?;
    let key = cache_key(&info);
    if let Some(rules) = cached_rules(&key) {
        return Some(rules);
    }
    let rules = read_snapshot(&dir, &key)?;
    set_cache(&key, rules.clone());
    Some(rules)
}

/// 按扩展名查当前生效规则的 kind；未命中返回 None。
pub fn kind_of_ext(ext: &str) -> Option<i32> {
    let key = normalize_codec(ext);
    if key.is_empty() {
        return None;
    }
    let rules = current_rules()?;
    rules
        .iter()
        .find(|rule| rule.codec == key)
        .map(|rule| rule.kind as i32)
}

/// 登出时清除进程内缓存与当前会话的离线快照。
pub fn clear_cache() {
    let dir = snapshot_dir();
    let key = dir
        .as_deref()
        .and_then(crate::session::load_cached)
        .map(|info| cache_key(&info));
    {
        let mut guard = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        *guard = None;
    }
    if let (Some(dir), Some(key)) = (dir, key) {
        let _guard = SAVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let _ = fs::remove_file(snapshot_path(&dir, &key));
    }
}

/// 拉取服务端当前生效规则并落盘快照；失败时降级到同 host + server_id 的快照，不抛错。
pub async fn res_ext_rules(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<ResExtRulesResult> {
    let key = cache_key(info);
    let url = api_url(&info.host, "/ScmResExt/List");
    match get_query::<Vec<ResExtRule>>(http, &url, &[], info).await {
        Ok(list) => {
            let rules = normalize_rules(list);
            set_cache(&key, rules.clone());
            if let Some(dir) = snapshot_dir() {
                write_snapshot(&dir, &key, &rules);
            }
            Ok(ResExtRulesResult {
                rules,
                stale: false,
            })
        }
        Err(_) => {
            // 离线启动时绝不因为规则请求失败而阻塞进入主界面。
            let rules = cached_rules(&key)
                .or_else(|| snapshot_dir().and_then(|dir| read_snapshot(&dir, &key)))
                .unwrap_or_default();
            set_cache(&key, rules.clone());
            let stale = !rules.is_empty();
            Ok(ResExtRulesResult { rules, stale })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rule_list() {
        let rules: Vec<ResExtRule> = serde_json::from_str(
            r#"[{"id":"1","kind":41,"codec":"heic","namec":"HEIC 图片","mime":"image/heic","sign":""}]"#,
        )
        .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].kind, 41);
        assert_eq!(rules[0].codec, "heic");
    }

    #[test]
    fn normalizes_codecs_and_removes_duplicates() {
        let raw = vec![
            ResExtRule {
                codec: ".TXT".into(),
                kind: 30,
                ..Default::default()
            },
            ResExtRule {
                codec: " txt ".into(),
                kind: 50,
                ..Default::default()
            },
            ResExtRule {
                codec: "heic".into(),
                kind: 41,
                ..Default::default()
            },
            ResExtRule {
                codec: "bad".into(),
                kind: 0,
                ..Default::default()
            },
        ];
        let rules = normalize_rules(raw);
        assert_eq!(rules.len(), 2);
        assert_eq!(rules[0].codec, "txt");
        assert_eq!(rules[0].kind, 30);
        assert_eq!(rules[1].codec, "heic");
    }

    #[test]
    fn snapshot_keys_are_isolated_by_host_and_server_id() {
        let mut a = TerminalInfo::default();
        a.host = "http://192.168.1.10:5000/".into();
        a.server_id = "srv-1".into();
        let mut b = TerminalInfo::default();
        b.host = "http://192.168.1.10:5000".into();
        b.server_id = "srv-2".into();
        assert_eq!(cache_key(&a), "http://192.168.1.10:5000|srv-1");
        assert_ne!(cache_key(&a), cache_key(&b));
    }

    #[test]
    fn snapshot_roundtrip() {
        let base = std::env::temp_dir().join(format!("nas-res-ext-{}-{}", std::process::id(), 1));
        let _ = fs::create_dir_all(&base);
        let rules = vec![ResExtRule {
            codec: "heic".into(),
            kind: 41,
            ..Default::default()
        }];
        write_snapshot(&base, "host|srv", &rules);
        let loaded = read_snapshot(&base, "host|srv").unwrap();
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].codec, "heic");
        assert!(read_snapshot(&base, "host|other").is_none());
        let _ = fs::remove_dir_all(&base);
    }
}
