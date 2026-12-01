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

/// 删除指定的本机文件（仅文件，不递归删除目录）。
#[tauri::command]
pub fn local_delete(path: String) -> AppResult<()> {
    let target = local_fs::checked_path(&path, true)?;
    std::fs::remove_file(target)?;
    Ok(())
}

// =================== Text Editor ===================

/// 读取本机文本文件。
#[tauri::command]
pub fn text_read(path: String) -> AppResult<local_fs::TextFile> {
    let target = local_fs::checked_path(&path, true)?;
    let mut file = local_fs::read_text(&target.to_string_lossy())?;
    // 回传前端选中的原始写法，避免 Windows 规范化后的 \\?\ 前缀进入界面。
    file.path = path.trim().to_string();
    Ok(file)
}

/// 保存本机文本文件。
#[tauri::command]
pub fn text_write(path: String, content: String) -> AppResult<local_fs::TextFile> {
    let target = local_fs::checked_path(&path, false)?;
    let mut file = local_fs::write_text(&target.to_string_lossy(), &content)?;
    file.path = path.trim().to_string();
    Ok(file)
}
