//! Android 系统通讯录能力桥。

use crate::error::{AppError, AppResult};

#[cfg(target_os = "android")]
use serde::Deserialize;
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
struct ContactsState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-contacts")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                match api.register_android_plugin("com.scm.nas", "ContactsPlugin") {
                    Ok(handle) => {
                        app.manage(ContactsState { handle });
                    }
                    Err(error) => {
                        eprintln!("ContactsPlugin 初始化失败，系统通讯录不可用: {error}");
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
struct ImportContactsResponse {
    items: Vec<serde_json::Value>,
}

#[cfg(target_os = "android")]
#[derive(Deserialize)]
struct ExportContactsResponse {
    count: u32,
}

#[cfg(target_os = "android")]
fn contacts_state(app: &tauri::AppHandle) -> AppResult<tauri::State<'_, ContactsState>> {
    app.try_state::<ContactsState>()
        .ok_or_else(|| AppError::Api("通讯录插件初始化失败，系统通讯录不可用".to_string()))
}

#[cfg_attr(target_os = "android", allow(dead_code))]
fn unsupported() -> AppError {
    AppError::Api("系统通讯录仅支持 Android 客户端".to_string())
}

pub async fn import_contacts(
    #[allow(unused_variables)] app: &tauri::AppHandle,
) -> AppResult<Vec<serde_json::Value>> {
    #[cfg(target_os = "android")]
    {
        let state = contacts_state(app)?;
        let response: ImportContactsResponse = state
            .handle
            .run_mobile_plugin("importContacts", serde_json::json!({}))
            .map_err(|error| AppError::Api(error.to_string()))?;
        return Ok(response.items);
    }

    #[cfg(not(target_os = "android"))]
    Err(unsupported())
}

pub async fn export_contacts(
    #[allow(unused_variables)] app: &tauri::AppHandle,
    #[allow(unused_variables)] contacts: &serde_json::Value,
) -> AppResult<u32> {
    #[cfg(target_os = "android")]
    {
        let state = contacts_state(app)?;
        let response: ExportContactsResponse = state
            .handle
            .run_mobile_plugin(
                "exportContacts",
                serde_json::json!({ "items": contacts.to_string() }),
            )
            .map_err(|error| AppError::Api(error.to_string()))?;
        return Ok(response.count);
    }

    #[cfg(not(target_os = "android"))]
    Err(unsupported())
}
