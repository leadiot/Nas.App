//! 屏幕方向桥。
//!
//! Android 上通过 Kotlin `DisplayPlugin` 调用 Activity.setRequestedOrientation 切换横竖屏；
//! 其他平台保留同样的接口，返回 false 让前端降级到 Web 能力或提示不支持。

use crate::error::AppResult;
#[cfg(target_os = "android")]
use crate::error::AppError;
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
pub struct DisplayState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

/// 注册移动端插件；桌面端保留同名插件以便共享初始化代码。
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-display")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            match api.register_android_plugin("com.scm.nas", "DisplayPlugin") {
                Ok(handle) => {
                    app.manage(DisplayState { handle });
                }
                Err(error) => {
                    eprintln!("DisplayPlugin 初始化失败，横竖屏切换不可用: {error}");
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);

            Ok(())
        })
        .build()
}

#[derive(Clone)]
pub struct DisplayBridge {
    #[cfg(target_os = "android")]
    app: tauri::AppHandle,
}

impl DisplayBridge {
    pub fn new(#[allow(unused_variables)] app: &tauri::AppHandle) -> Self {
        Self {
            #[cfg(target_os = "android")]
            app: app.clone(),
        }
    }

    /// 切换横竖屏；返回 true 表示已由原生层处理，false 表示当前平台不支持。
    pub async fn set_orientation(&self, landscape: bool) -> AppResult<bool> {
        #[cfg(target_os = "android")]
        {
            let state = self.app.try_state::<DisplayState>().ok_or_else(|| {
                AppError::Api("DisplayPlugin 未初始化".to_string())
            })?;
            let _: serde_json::Value = state
                .handle
                .run_mobile_plugin("setOrientation", serde_json::json!({ "landscape": landscape }))
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(true);
        }

        #[cfg(not(target_os = "android"))]
        {
            let _ = landscape;
            Ok(false)
        }
    }
}
