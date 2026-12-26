//! 屏幕方向切换命令：移动端视频播放器在横竖屏之间切换。

use crate::error::AppResult;
use tauri::AppHandle;

/// landscape=true 请求横屏，false 恢复系统默认方向；返回是否由原生层处理。
#[tauri::command]
pub async fn set_screen_orientation(app: AppHandle, landscape: bool) -> AppResult<bool> {
    crate::plugins::display_plugin::DisplayBridge::new(&app)
        .set_orientation(landscape)
        .await
}
