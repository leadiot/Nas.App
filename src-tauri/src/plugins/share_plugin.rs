//! 系统分享桥。
//!
//! Android 上通过 Kotlin `SharePlugin` 拉起系统分享面板（链接文本或 FileProvider 文件流）；
//! 其他平台保留同样的接口，返回 false 让前端降级到 Web Share API。

use crate::error::AppResult;
#[cfg(target_os = "android")]
use crate::error::AppError;
#[cfg(target_os = "android")]
use tauri::Manager;

#[cfg(target_os = "android")]
pub struct ShareState {
    handle: tauri::plugin::PluginHandle<tauri::Wry>,
}

/// 注册移动端插件；桌面端保留同名插件以便共享初始化代码。
pub fn init() -> tauri::plugin::TauriPlugin<tauri::Wry> {
    tauri::plugin::Builder::new("nas-share")
        .setup(|app, api| {
            #[cfg(target_os = "android")]
            match api.register_android_plugin("com.scm.nas", "SharePlugin") {
                Ok(handle) => {
                    app.manage(ShareState { handle });
                }
                Err(error) => {
                    eprintln!("SharePlugin 初始化失败，系统分享不可用: {error}");
                }
            }
            #[cfg(not(target_os = "android"))]
            let _ = (app, api);

            Ok(())
        })
        .build()
}

#[derive(Clone)]
pub struct ShareBridge {
    #[cfg(target_os = "android")]
    app: tauri::AppHandle,
}

impl ShareBridge {
    pub fn new(#[allow(unused_variables)] app: &tauri::AppHandle) -> Self {
        Self {
            #[cfg(target_os = "android")]
            app: app.clone(),
        }
    }

    /// 拉起系统分享面板发送文本链接；返回是否由原生层处理。
    pub async fn share_text(&self, title: &str, text: &str) -> AppResult<bool> {
        #[cfg(target_os = "android")]
        {
            let state = self.app.try_state::<ShareState>().ok_or_else(|| {
                AppError::Api("SharePlugin 未初始化".to_string())
            })?;
            let _: serde_json::Value = state
                .handle
                .run_mobile_plugin(
                    "shareText",
                    serde_json::json!({ "title": title, "text": text }),
                )
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(true);
        }

        #[cfg(not(target_os = "android"))]
        {
            let _ = (title, text);
            Ok(false)
        }
    }

    /// 拉起系统分享面板发送本地缓存文件；返回是否由原生层处理。
    pub async fn share_file(&self, title: &str, path: &str) -> AppResult<bool> {
        #[cfg(target_os = "android")]
        {
            let state = self.app.try_state::<ShareState>().ok_or_else(|| {
                AppError::Api("SharePlugin 未初始化".to_string())
            })?;
            let _: serde_json::Value = state
                .handle
                .run_mobile_plugin(
                    "shareFile",
                    serde_json::json!({ "title": title, "path": path }),
                )
                .map_err(|error| AppError::Api(error.to_string()))?;
            return Ok(true);
        }

        #[cfg(not(target_os = "android"))]
        {
            let _ = (title, path);
            Ok(false)
        }
    }
}
