//! 系统分享命令：拉起 Android / HarmonyOS 系统分享面板。

use crate::error::AppResult;
use tauri::AppHandle;

/// 分享文本链接；返回是否由原生层处理，false 时前端降级 Web Share API。
#[tauri::command]
pub async fn system_share_text(
    app: AppHandle,
    title: String,
    text: String,
) -> AppResult<bool> {
    crate::plugins::share_plugin::ShareBridge::new(&app)
        .share_text(&title, &text)
        .await
}

/// 分享已缓存的本地文件；返回是否由原生层处理。
#[tauri::command]
pub async fn system_share_file(
    app: AppHandle,
    title: String,
    path: String,
) -> AppResult<bool> {
    crate::plugins::share_plugin::ShareBridge::new(&app)
        .share_file(&title, &path)
        .await
}
