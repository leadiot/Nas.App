use crate::error::AppResult;
use crate::local_fs::{self, LocalList};

/// 本机磁盘根目录。
#[tauri::command]
pub fn local_roots() -> Vec<String> {
    local_fs::roots()
}

/// 本机用户目录。
#[tauri::command]
pub fn local_home() -> String {
    local_fs::home()
}

/// 列出本地目录内容。
#[tauri::command]
pub fn local_list(path: String) -> AppResult<LocalList> {
    local_fs::list(&path)
}

// =================== Text Editor ===================

/// 读取本机文本文件。
#[tauri::command]
pub fn text_read(path: String) -> AppResult<local_fs::TextFile> {
    local_fs::read_text(&path)
}

/// 保存本机文本文件。
#[tauri::command]
pub fn text_write(path: String, content: String) -> AppResult<local_fs::TextFile> {
    local_fs::write_text(&path, &content)
}
