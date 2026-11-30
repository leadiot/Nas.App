//! Android 系统短信能力桥。

use crate::error::{AppError, AppResult};

#[cfg(target_os = "android")]
use serde::Deserialize;
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
struct SmsState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-sms")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                match api.register_android_plugin("com.nas.app", "SmsPlugin") {
                    Ok(handle) => {
                        app.manage(SmsState { handle });
                    }
                    Err(error) => {
                        eprintln!("SmsPlugin 初始化失败，系统短信不可用: {error}");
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
#[derive(Deserialize)]
struct ImportSmsResponse {
    items: Vec<serde_json::Value>,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
struct ExportSmsResponse {
    count: u32,
}

#[cfg(target_os = "android")]
fn sms_state(app: &tauri::AppHandle) -> AppResult<tauri::State<'_, SmsState>> {
    app.try_state::<SmsState>()
        .ok_or_else(|| AppError::Api("短信插件初始化失败，系统短信不可用".to_string()))
}

#[cfg_attr(target_os = "android", allow(dead_code))]
fn unsupported() -> AppError {
    AppError::Api("系统短信仅支持 Android 客户端".to_string())
}

pub async fn import_messages(
    #[allow(unused_variables)] app: &tauri::AppHandle,
) -> AppResult<Vec<serde_json::Value>> {
    #[cfg(target_os = "android")]
    {
        let state = sms_state(app)?;
        let response: ImportSmsResponse = state
            .handle
            .run_mobile_plugin("importMessages", serde_json::json!({}))
            .map_err(|error| AppError::Api(error.to_string()))?;
        return Ok(response.items);
    }

    #[cfg(not(target_os = "android"))]
    Err(unsupported())
}

pub async fn export_messages(
    #[allow(unused_variables)] app: &tauri::AppHandle,
    #[allow(unused_variables)] messages: &serde_json::Value,
) -> AppResult<u32> {
    #[cfg(target_os = "android")]
    {
        let state = sms_state(app)?;
        let response: ExportSmsResponse = state
            .handle
            .run_mobile_plugin(
                "exportMessages",
                serde_json::json!({ "items": messages.to_string() }),
            )
            .map_err(|error| AppError::Api(error.to_string()))?;
        return Ok(response.count);
    }

    #[cfg(not(target_os = "android"))]
    Err(unsupported())
}
