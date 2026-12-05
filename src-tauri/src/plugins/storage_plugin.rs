//! 文件访问权限桥。
//!
//! Android 上通过 Kotlin `StoragePlugin` 检查/引导“所有文件访问权限”；
//! 其他平台始终视为已授权，让前端的门控逻辑在桌面端自然成为空操作。

use crate::error::AppResult;
#[cfg(target_os = "android")]
use crate::error::AppError;
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
pub struct StorageState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

/// 注册移动端插件；其他平台保留同名插件以便共享初始化代码。
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-storage")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            {
                // Tauri 按 identifier + 类名拼全限定类名，必须与 Kotlin 的包名 com.scm.nas 一致。
                match api.register_android_plugin("com.scm.nas", "StoragePlugin") {
                    Ok(handle) => {
                        app.manage(StorageState { handle });
                    }
                    Err(error) => {
                        eprintln!("StoragePlugin 初始化失败，文件权限检查不可用: {error}");
                    }
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);

            Ok(())
        })
        .build()
}

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoragePermission {
    pub granted: bool,
}

// 只能通过 new(AppHandle) 构造：Android 上持有 AppHandle，无法实现 Default。
#[derive(Clone)]
pub struct StorageBridge {
    #[cfg(target_os = "android")]
    app: tauri::AppHandle,
}

impl StorageBridge {
    pub fn new(#[allow(unused_variables)] app: &tauri::AppHandle) -> Self {
        Self {
            #[cfg(target_os = "android")]
            app: app.clone(),
        }
    }

    /// 插件初始化失败时 state 不存在，这里返回错误而不是让 state() 直接 panic。
    #[cfg(target_os = "android")]
    fn plugin(&self) -> AppResult<tauri::State<'_, StorageState>> {
        self.app.try_state::<StorageState>().ok_or_else(|| {
            AppError::Api("存储插件初始化失败，文件权限检查不可用".to_string())
        })
    }

    /// 检查文件访问权限；非 Android 平台直接视为已授权。
    pub async fn check(&self) -> AppResult<StoragePermission> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            let response: StoragePermission = state
                .handle
                .run_mobile_plugin("check", serde_json::json!({}))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(response);
        }

        #[cfg(not(target_os = "android"))]
        Ok(StoragePermission { granted: true })
    }

    /// 引导用户开启文件访问权限，返回当前授权状态（设置页无回调，需前端再次点击触发重试）。
    pub async fn request(&self) -> AppResult<StoragePermission> {
        #[cfg(target_os = "android")]
        {
            let state = self.plugin()?;
            let response: StoragePermission = state
                .handle
                .run_mobile_plugin("request", serde_json::json!({}))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(response);
        }

        #[cfg(not(target_os = "android"))]
        Ok(StoragePermission { granted: true })
    }
}
