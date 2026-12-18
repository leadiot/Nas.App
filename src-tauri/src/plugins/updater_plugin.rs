//! Android 安装器桥。
//!
//! 桌面端的自动更新由 tauri-plugin-updater 完成；Android 不受该插件支持，
//! 这里只负责把已下载并校验过的 APK 交给系统安装器。普通应用无法静默安装，
//! 最终确认步骤必须由用户在系统界面完成。

use crate::error::{AppError, AppResult};
#[cfg(target_os = "android")]
use serde::Deserialize;
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
pub struct UpdaterState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

/// 注册移动端插件；其他平台保留同名插件以便共享初始化代码。
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-updater")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                // 类名须与 Kotlin 包名 com.scm.nas 下的 UpdaterPlugin 一致。
                match api.register_android_plugin("com.scm.nas", "UpdaterPlugin") {
                    Ok(handle) => {
                        app.manage(UpdaterState { handle });
                    }
                    Err(error) => {
                        eprintln!("UpdaterPlugin 初始化失败，应用内更新不可用: {error}");
                    }
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);

            Ok(())
        })
        .build()
}

#[cfg(target_os = "android")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PermissionResult {
    allowed: bool,
}

#[cfg(target_os = "android")]
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignatureResult {
    matches: bool,
    #[allow(dead_code)]
    reason: Option<String>,
}

/// 是否允许当前应用发起 APK 安装（Android 8+ 需用户授予「安装未知应用」）。
#[cfg(target_os = "android")]
pub async fn can_install(app: &tauri::AppHandle) -> AppResult<bool> {
    let state = app
        .try_state::<UpdaterState>()
        .ok_or_else(|| AppError::Api("安装器插件初始化失败".to_string()))?;
    let response: PermissionResult = state
        .handle
        .run_mobile_plugin("canInstall", serde_json::json!({}))
        .map_err(|error| AppError::Api(error.to_string()))?;
    Ok(response.allowed)
}

/// 打开系统「安装未知应用」设置页，用户授权后再重试安装。
#[cfg(target_os = "android")]
pub async fn open_install_settings(app: &tauri::AppHandle) -> AppResult<()> {
    let state = app
        .try_state::<UpdaterState>()
        .ok_or_else(|| AppError::Api("安装器插件初始化失败".to_string()))?;
    let _: Option<()> = state
        .handle
        .run_mobile_plugin("openInstallSettings", serde_json::json!({}))
        .map_err(|error| AppError::Api(error.to_string()))?;
    Ok(())
}

/// 校验待装 APK 与已安装应用是否同签名，避免系统安装器只报「未安装应用」。
#[cfg(target_os = "android")]
pub async fn verify_signature(app: &tauri::AppHandle, path: &str) -> AppResult<bool> {
    let state = app
        .try_state::<UpdaterState>()
        .ok_or_else(|| AppError::Api("安装器插件初始化失败".to_string()))?;
    let response: SignatureResult = state
        .handle
        .run_mobile_plugin("verifySignature", serde_json::json!({ "path": path }))
        .map_err(|error| AppError::Api(error.to_string()))?;
    Ok(response.matches)
}

/// 调起系统安装器；返回后只表示 Intent 已发出，用户仍需在系统界面确认。
#[cfg(target_os = "android")]
pub async fn install(app: &tauri::AppHandle, path: &str) -> AppResult<()> {
    let state = app
        .try_state::<UpdaterState>()
        .ok_or_else(|| AppError::Api("安装器插件初始化失败".to_string()))?;
    let _: Option<()> = state
        .handle
        .run_mobile_plugin("install", serde_json::json!({ "path": path }))
        .map_err(|error| AppError::Api(error.to_string()))?;
    Ok(())
}

#[cfg(not(target_os = "android"))]
pub async fn can_install(_app: &tauri::AppHandle) -> AppResult<bool> {
    Ok(false)
}

#[cfg(not(target_os = "android"))]
pub async fn open_install_settings(_app: &tauri::AppHandle) -> AppResult<()> {
    Err(AppError::Api("当前平台不支持应用内更新".to_string()))
}

#[cfg(not(target_os = "android"))]
pub async fn verify_signature(_app: &tauri::AppHandle, _path: &str) -> AppResult<bool> {
    Err(AppError::Api("当前平台不支持应用内更新".to_string()))
}

#[cfg(not(target_os = "android"))]
pub async fn install(_app: &tauri::AppHandle, _path: &str) -> AppResult<()> {
    Err(AppError::Api("当前平台不支持应用内更新".to_string()))
}
