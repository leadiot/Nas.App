//! 移动端应用内更新：从桌面更新源读取 android 段，下载 APK 后交给系统安装器。
//!
//! Tauri updater 插件不支持 Android，这里只复用同一份 latest.json 的版本信息，
//! 走自己的下载 / SHA256 校验 / 安装桥。桌面端仍使用插件，不调用这些命令。

use crate::error::{AppError, AppResult};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;
use tauri::{ipc::Channel, AppHandle, Manager};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileUpdateInfo {
    pub version: String,
    pub notes: String,
    pub url: String,
    pub sha256: String,
    pub file_name: String,
}

/// 更新源地址复用桌面 updater 配置，避免维护第二份 URL。
fn endpoints(app: &AppHandle) -> Vec<String> {
    app.config()
        .plugins
        .0
        .get("updater")
        .and_then(|value| value.get("endpoints"))
        .and_then(|value| value.as_array())
        .map(|items| {
            items
                .iter()
                .filter_map(|value| value.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// Rust 目标架构映射到 CI 产物名（与 gen-latest-json.mjs 保持一致）。
fn abi_key() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "arm" => "arm",
        "x86" => "x86",
        "x86_64" => "x86_64",
        _ => "universal",
    }
}

fn version_parts(text: &str) -> Vec<u64> {
    text.trim()
        .trim_start_matches('v')
        .split(|c: char| c == '.' || c == '-' || c == '+')
        .filter_map(|part| part.parse::<u64>().ok())
        .collect()
}

/// 简单 SemVer 比较：只比较数字段，缺位按 0 补齐，足够判断发布版本号。
fn version_gt(left: &str, right: &str) -> bool {
    let mut a = version_parts(left);
    let mut b = version_parts(right);
    let len = a.len().max(b.len());
    a.resize(len, 0);
    b.resize(len, 0);
    a > b
}

/// 检查是否有适用于当前 ABI 的 Android 更新。没有配置更新源或已是最新时返回 null。
#[tauri::command]
pub async fn mobile_update_check(app: AppHandle) -> AppResult<Option<MobileUpdateInfo>> {
    if cfg!(not(target_os = "android")) {
        return Ok(None);
    }

    let urls = endpoints(&app);
    if urls.is_empty() {
        return Ok(None);
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(AppError::from_reqwest)?;

    let mut manifest = None;
    for url in urls {
        let response = match client.get(&url).send().await {
            Ok(response) if response.status().is_success() => response,
            _ => continue,
        };
        if let Ok(value) = response.json::<Value>().await {
            manifest = Some(value);
            break;
        }
    }
    let manifest = match manifest {
        Some(value) => value,
        None => return Ok(None),
    };

    let android = match manifest.get("android") {
        Some(value) => value,
        None => return Ok(None),
    };
    let version = match android.get("version").and_then(Value::as_str) {
        Some(value) => value.to_string(),
        None => return Ok(None),
    };
    let current = app.package_info().version.to_string();
    if !version_gt(&version, &current) {
        return Ok(None);
    }

    let packages = match android.get("packages").and_then(Value::as_object) {
        Some(value) => value,
        None => return Ok(None),
    };
    let entry = packages
        .get(abi_key())
        .or_else(|| packages.get("universal"))
        .ok_or_else(|| AppError::Api("更新源没有当前架构的 APK".to_string()))?;
    let url = entry
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Api("更新源缺少 APK 地址".to_string()))?
        .to_string();
    let sha256 = entry
        .get("sha256")
        .and_then(Value::as_str)
        .ok_or_else(|| AppError::Api("更新源缺少 APK 校验值".to_string()))?
        .to_string();
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(AppError::Api("APK 地址不是 HTTP(S) 链接".to_string()));
    }

    let raw_name = url.rsplit('/').next().unwrap_or("update.apk");
    let file_name = Path::new(raw_name.split('?').next().unwrap_or("update.apk"))
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("update.apk")
        .to_string();
    let notes = android
        .get("notes")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    Ok(Some(MobileUpdateInfo {
        version,
        notes,
        url,
        sha256,
        file_name,
    }))
}

/// 下载 APK 到应用缓存目录并校验 SHA256，返回本地文件路径。
#[tauri::command]
pub async fn mobile_download_apk(
    app: AppHandle,
    url: String,
    sha256: String,
    file_name: String,
    on_event: Channel<Value>,
) -> AppResult<String> {
    if cfg!(not(target_os = "android")) {
        return Err(AppError::Api("当前平台不支持应用内更新".to_string()));
    }
    if !url.starts_with("http://") && !url.starts_with("https://") {
        return Err(AppError::Api("APK 地址不是 HTTP(S) 链接".to_string()));
    }
    let safe_name = Path::new(&file_name)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| AppError::Api("无效的 APK 文件名".to_string()))?;

    let dir = app
        .path()
        .cache_dir()
        .map_err(|error| AppError::Io(error.to_string()))?
        .join("updates");
    tokio::fs::create_dir_all(&dir).await?;
    let target = dir.join(safe_name);
    let partial = dir.join(format!("{safe_name}.part"));

    if target.exists() {
        let bytes = tokio::fs::read(&target).await?;
        let digest = hex::encode(Sha256::digest(&bytes));
        if digest.eq_ignore_ascii_case(&sha256) {
            on_event
                .send(json!({ "event": "Finished", "downloaded": bytes.len(), "total": bytes.len() }))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(target.to_string_lossy().to_string());
        }
        let _ = tokio::fs::remove_file(&target).await;
    }

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(180))
        .build()
        .map_err(AppError::from_reqwest)?;
    let mut response = client
        .get(&url)
        .send()
        .await
        .map_err(AppError::from_reqwest)?;
    if !response.status().is_success() {
        return Err(AppError::Http(format!(
            "下载 APK 失败：HTTP {}",
            response.status()
        )));
    }

    let total = response.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&partial).await?;
    let mut hasher = Sha256::new();
    let mut downloaded = 0u64;
    on_event
        .send(json!({ "event": "Started", "total": total }))
        .map_err(|error| AppError::Api(error.to_string()))?;

    while let Some(chunk) = response.chunk().await.map_err(AppError::from_reqwest)? {
        file.write_all(&chunk).await?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;
        on_event
            .send(json!({ "event": "Progress", "downloaded": downloaded, "total": total }))
            .map_err(|error| AppError::Api(error.to_string()))?;
    }
    file.flush().await?;
    drop(file);

    let digest = hex::encode(hasher.finalize());
    if !digest.eq_ignore_ascii_case(&sha256) {
        let _ = tokio::fs::remove_file(&partial).await;
        return Err(AppError::Api("APK 校验失败，请重新下载".to_string()));
    }
    tokio::fs::rename(&partial, &target).await?;
    on_event
        .send(json!({ "event": "Finished", "downloaded": downloaded, "total": total }))
        .map_err(|error| AppError::Api(error.to_string()))?;
    Ok(target.to_string_lossy().to_string())
}

/// 是否允许发起安装（Android 8+ 需用户在系统设置中授权）。
#[tauri::command]
pub async fn mobile_can_install(app: AppHandle) -> AppResult<bool> {
    crate::plugins::updater_plugin::can_install(&app).await
}

/// 打开系统的「安装未知应用」授权页。
#[tauri::command]
pub async fn mobile_open_install_settings(app: AppHandle) -> AppResult<()> {
    crate::plugins::updater_plugin::open_install_settings(&app).await
}

/// 校验待装 APK 与当前应用签名是否一致。
#[tauri::command]
pub async fn mobile_verify_apk(app: AppHandle, path: String) -> AppResult<bool> {
    crate::plugins::updater_plugin::verify_signature(&app, &path).await
}

/// 调起系统安装器，用户在系统界面确认安装。
#[tauri::command]
pub async fn mobile_install_apk(app: AppHandle, path: String) -> AppResult<()> {
    crate::plugins::updater_plugin::install(&app, &path).await
}

#[cfg(test)]
mod tests {
    use super::version_gt;

    #[test]
    fn compares_release_versions() {
        assert!(version_gt("2.0.20", "2.0.19"));
        assert!(version_gt("v2.1.0", "2.0.99"));
        assert!(!version_gt("2.0.19", "2.0.19"));
        assert!(!version_gt("2.0.9", "2.0.20"));
    }
}
