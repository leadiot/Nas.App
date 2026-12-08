//! 网络可用性桥。
//!
//! Android 上通过 Kotlin `NetworkPlugin` 读取 `ConnectivityManager` 的
//! 网络能力（是否计费 / 是否 WiFi / 是否有网），供同步闸门判定；
//! 其他平台始终视为不计费网络，让「仅 WiFi 同步」在桌面端自然成为空操作。

use crate::error::AppResult;
use crate::sync::gate::NetState;

#[cfg(target_os = "android")]
use crate::error::AppError;
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
pub struct NetworkState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

/// 注册移动端插件；其他平台保留同名插件以便共享初始化代码。
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-network")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                // 类名须与 Kotlin 包名 com.scm.nas 下的 NetworkPlugin 一致。
                match api.register_android_plugin("com.scm.nas", "NetworkPlugin") {
                    Ok(handle) => {
                        app.manage(NetworkState { handle });
                    }
                    Err(error) => {
                        eprintln!("NetworkPlugin 初始化失败，网络状态检测不可用: {error}");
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
#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginState {
    state: String,
}

/// 读取当前网络状态：Android 走系统能力，其他平台恒为不计费网络。
#[cfg(target_os = "android")]
pub async fn current(app: &tauri::AppHandle) -> AppResult<NetState> {
    let state = app
        .try_state::<NetworkState>()
        .ok_or_else(|| AppError::Api("网络插件初始化失败".to_string()))?;
    let response: PluginState = state
        .handle
        .run_mobile_plugin("current", serde_json::json!({}))
        .map_err(|error| AppError::Api(error.to_string()))?;
    Ok(match response.state.as_str() {
        "offline" => NetState::Offline,
        "metered" => NetState::Metered,
        _ => NetState::Unmetered,
    })
}

// 桌面端无原生网络状态轮询（start_network_watcher 仅 Android 编译），
// 保留接口形态以便后续跨平台复用，这里允许未使用。
#[cfg(not(target_os = "android"))]
#[allow(dead_code)]
pub async fn current(_app: &tauri::AppHandle) -> AppResult<NetState> {
    Ok(NetState::Unmetered)
}
