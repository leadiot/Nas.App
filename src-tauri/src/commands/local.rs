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
    // 空路径回落到用户主目录（桌面端为 USERPROFILE/HOME，Android 为 /storage/emulated/0），
    // 与 local_fs::list 的语义保持一致；NUL 始终拒绝。
    let effective = if path.trim().is_empty() {
        local_fs::home()
    } else {
        path.trim().to_string()
    };

    #[cfg(not(target_os = "android"))]
    {
        // 与删除/读取/写入保持一致：桌面端必须先过 checked_path，禁止越界与相对跳转。
        // 但 checked_path 的 canonicalize 结果带 \\?\ 前缀且会改大小写，只用于访问；
        // 列表回显沿用用户输入，避免选择器把 \\?\D:\Nas\Temp 当成选中的路径。
        let target = local_fs::checked_path(&effective, true)?;
        local_fs::list_with_display(&target, &effective)
    }
    #[cfg(target_os = "android")]
    {
        // Android 的共享存储不在 roots() 白名单里，保留原路径访问，但仍拒绝 NUL。
        if effective.contains('\0') {
            return Err(crate::error::AppError::Api("文件路径无效".to_string()));
        }
        local_fs::list(&effective)
    }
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
