use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::state::AppState;

/// 原生客户端首页信息条数据源。优先 HTTPS，官方站点尚未开启 TLS 时回退 HTTP，
/// 在 Rust 侧代理以避开 WebView 的混合内容与 CORS 限制。
const TICKER_URLS: [&str; 2] = [
    "https://www.c-nas.net/download/ticker.json",
    "http://www.c-nas.net/download/ticker.json",
];
const TICKER_HOST: &str = "www.c-nas.net";

#[derive(Debug, Deserialize)]
struct TickerRaw {
    #[serde(default)]
    label: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    image: String,
}

/// 首页信息条条目；image 为已缓存的本地绝对路径，前端用 convertFileSrc 显示。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TickerItem {
    pub label: String,
    pub value: String,
    pub image: String,
}

fn image_name(url: &str) -> String {
    let ext = url
        .split('?')
        .next()
        .unwrap_or(url)
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .rsplit_once('.')
        .map(|(_, ext)| ext.to_ascii_lowercase())
        .filter(|ext| ext.len() <= 5 && !ext.is_empty())
        .unwrap_or_else(|| "jpg".to_string());

    format!("{:x}.{}", md5::compute(url.as_bytes()), ext)
}

/// 信息条图片只允许官方域名，并且优先使用 HTTPS；不信任服务端返回的任意 URL，
/// 避免被当作服务端请求伪造（SSRF）的跳板。
fn ticker_image_urls(url: &str) -> Vec<String> {
    let url = url.trim();
    if let Some(rest) = url.strip_prefix("http://www.c-nas.net/") {
        return vec![
            format!("https://{TICKER_HOST}/{rest}"),
            url.to_string(),
        ];
    }
    if url.starts_with("https://www.c-nas.net/") {
        return vec![url.to_string()];
    }
    Vec::new()
}

async fn fetch_ticker(http: &reqwest::Client) -> Option<String> {
    for url in TICKER_URLS {
        let Ok(response) = http.get(url).send().await else {
            continue;
        };
        if !response.status().is_success() {
            continue;
        }
        if let Ok(text) = response.text().await {
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
    }
    None
}

/// 拉取信息条 JSON 并缓存图片；网络失败时回退本地缓存，均无数据时返回空列表。
#[tauri::command]
pub async fn home_ticker(state: tauri::State<'_, AppState>) -> AppResult<Vec<TickerItem>> {
    let dir = state.data_dir.join("ticker");
    let images_dir = dir.join("images");
    let json_path = dir.join("ticker.json");

    let json = match fetch_ticker(&state.http).await {
        Some(text) => {
            let _ = tokio::fs::create_dir_all(&dir).await;
            let _ = tokio::fs::write(&json_path, &text).await;
            Some(text)
        }
        None => tokio::fs::read_to_string(&json_path).await.ok(),
    };

    let Some(json) = json else {
        return Ok(Vec::new());
    };
    let raw: Vec<TickerRaw> = match serde_json::from_str(&json) {
        Ok(items) => items,
        Err(_) => return Ok(Vec::new()),
    };

    let mut items = Vec::with_capacity(raw.len());
    for entry in raw {
        let image = if entry.image.trim().is_empty() {
            String::new()
        } else {
            let name = image_name(entry.image.trim());
            let path = images_dir.join(&name);
            if tokio::fs::metadata(&path).await.is_err() {
                for url in ticker_image_urls(entry.image.trim()) {
                    let Ok(response) = state.http.get(&url).send().await else {
                        continue;
                    };
                    if !response.status().is_success() {
                        continue;
                    }
                    let Ok(bytes) = response.bytes().await else {
                        continue;
                    };
                    let _ = tokio::fs::create_dir_all(&images_dir).await;
                    let _ = tokio::fs::write(&path, bytes.as_ref()).await;
                    break;
                }
            }
            // 没有成功缓存时不要返回不存在的路径，前端就不会显示破碎图片。
            if tokio::fs::metadata(&path).await.is_ok() {
                path.to_string_lossy().to_string()
            } else {
                String::new()
            }
        };
        items.push(TickerItem {
            label: entry.label,
            value: entry.value,
            image,
        });
    }

    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::ticker_image_urls;

    #[test]
    fn upgrades_official_image_urls_to_https() {
        assert_eq!(
            ticker_image_urls("http://www.c-nas.net/download/a.jpg"),
            vec![
                "https://www.c-nas.net/download/a.jpg".to_string(),
                "http://www.c-nas.net/download/a.jpg".to_string(),
            ]
        );
        assert_eq!(
            ticker_image_urls("https://www.c-nas.net/download/a.jpg"),
            vec!["https://www.c-nas.net/download/a.jpg".to_string()]
        );
    }

    #[test]
    fn rejects_untrusted_image_hosts() {
        assert!(ticker_image_urls("http://evil.example/a.jpg").is_empty());
        assert!(ticker_image_urls("javascript:alert(1)").is_empty());
    }
}
