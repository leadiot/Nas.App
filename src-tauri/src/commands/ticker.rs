use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::state::AppState;

/// 原生客户端首页信息条数据源；明文 HTTP，需在 Rust 侧代理以避开 WebView 的混合内容与 CORS 限制。
const TICKER_URL: &str = "http://www.c-nas.net/download/ticker.json";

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

/// 拉取信息条 JSON 并缓存图片；网络失败时回退本地缓存，均无数据时返回空列表。
#[tauri::command]
pub async fn home_ticker(state: tauri::State<'_, AppState>) -> AppResult<Vec<TickerItem>> {
    let dir = state.data_dir.join("ticker");
    let images_dir = dir.join("images");
    let json_path = dir.join("ticker.json");

    let json = match state.http.get(TICKER_URL).send().await {
        Ok(response) if response.status().is_success() => match response.text().await {
            Ok(text) if !text.trim().is_empty() => {
                let _ = std::fs::create_dir_all(&dir);
                let _ = std::fs::write(&json_path, &text);
                Some(text)
            }
            _ => None,
        },
        _ => None,
    }
    .or_else(|| std::fs::read_to_string(&json_path).ok());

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
            if !path.exists() {
                if let Ok(response) = state.http.get(entry.image.trim()).send().await {
                    if response.status().is_success() {
                        if let Ok(bytes) = response.bytes().await {
                            let _ = std::fs::create_dir_all(&images_dir);
                            let _ = std::fs::write(&path, bytes.as_ref());
                        }
                    }
                }
            }
            path.to_string_lossy().to_string()
        };
        items.push(TickerItem {
            label: entry.label,
            value: entry.value,
            image,
        });
    }

    Ok(items)
}
