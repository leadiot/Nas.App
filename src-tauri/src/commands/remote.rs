use crate::api;
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::state::AppState;
use serde::Serialize;
#[cfg(desktop)]
use tokio::io::AsyncWriteExt;

use super::{normalize_name, parse_i64, parse_ids, require_terminal};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderConfig {
    pub key: String,
    pub value: String,
}

/// 本地目录映射（来自 /NasFolder/Init）。
#[tauri::command]
pub async fn folder_config_list(state: tauri::State<'_, AppState>) -> AppResult<Vec<FolderConfig>> {
    let rows = crate::db::list_folders(&state.db).await?;

    Ok(rows
        .into_iter()
        .map(|model| FolderConfig {
            key: model.key,
            value: model.value,
        })
        .collect())
}

/// 拉取服务端初始化目录并重建本地映射。
#[tauri::command]
pub async fn folder_config_sync(state: tauri::State<'_, AppState>) -> AppResult<Vec<FolderConfig>> {
    let info = require_terminal(state.inner())?;

    let items = api::init_folders(&state.http, &info).await?;
    crate::db::replace_folders(&state.db, &items).await?;

    Ok(items
        .into_iter()
        .map(|(key, value)| FolderConfig { key, value })
        .collect())
}

/// 分页浏览远端目录。
#[tauri::command]
pub async fn remote_list(
    state: tauri::State<'_, AppState>,
    space: String,
    dir_id: String,
    page: u32,
    limit: u32,
    secret: Option<String>,
    key: Option<String>,
) -> AppResult<api::PageResult<api::FileEntry>> {
    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;

    api::list_files(
        &state.http,
        &info,
        space,
        dir_id.trim(),
        page.max(1),
        limit.clamp(1, 200),
        secret.as_deref().unwrap_or_default(),
        key.as_deref().unwrap_or_default(),
    )
    .await
}

/// 按文件类型分页浏览文档库（文本/图片/音频/视频/办公/归档）。
#[tauri::command]
pub async fn doc_list(
    state: tauri::State<'_, AppState>,
    kind: i64,
    dir_id: String,
    page: u32,
    limit: u32,
    key: Option<String>,
) -> AppResult<api::PageResult<api::FileEntry>> {
    let info = require_terminal(state.inner())?;

    api::list_doc_files(
        &state.http,
        &info,
        kind,
        dir_id.trim(),
        page.max(1),
        limit.clamp(1, 200),
        key.as_deref().unwrap_or_default(),
    )
    .await
}

/// 新建远端文件夹。
#[tauri::command]
pub async fn remote_create_folder(
    state: tauri::State<'_, AppState>,
    space: String,
    dir_id: String,
    name: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;
    if matches!(space, api::Space::Trash) {
        return Err(AppError::Api("回收站不支持新建文件夹".to_string()));
    }

    let dir_id = parse_i64(&dir_id, "目录编号")?;
    let name = normalize_name(&name)?;

    api::create_folder(&state.http, &info, space, dir_id, &name).await
}

/// 重命名远端文件或文件夹。
#[tauri::command]
pub async fn remote_rename(
    state: tauri::State<'_, AppState>,
    space: String,
    id: String,
    name: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;
    if matches!(space, api::Space::Trash) {
        return Err(AppError::Api("回收站不支持重命名".to_string()));
    }

    let id = id.trim();
    parse_i64(id, "文件编号")?;
    let name = normalize_name(&name)?;

    api::rename_item(&state.http, &info, space, id, &name).await
}

/// 批量删除远端文件或文件夹。
#[tauri::command]
pub async fn remote_delete(
    state: tauri::State<'_, AppState>,
    space: String,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;
    if matches!(space, api::Space::Trash) {
        return Err(AppError::Api("回收站不支持该操作".to_string()));
    }

    let mut ids: Vec<String> = ids
        .iter()
        .map(|id| id.trim().to_string())
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();

    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的内容".to_string()));
    }
    for id in &ids {
        parse_i64(id, "文件编号")?;
    }

    api::delete_items(&state.http, &info, space, &ids).await
}

/// 返回远端文件的预览地址（Vf），用于图片显示，不落地缓存。
#[tauri::command]
pub fn remote_media_url(state: tauri::State<'_, AppState>, id: String) -> AppResult<String> {
    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    Ok(api::preview_url(&info, id))
}

/// 返回远端文件的下载地址（Df）。原生音视频播放器使用 Df 地址，
/// WebView 媒体标签同样应加载此地址，Vf 仅用于图片预览。
#[tauri::command]
pub fn remote_download_url(state: tauri::State<'_, AppState>, id: String) -> AppResult<String> {
    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    Ok(api::download_url(&info, id))
}

/// 读取远端文本文件内容，超过 5 MB 或非 UTF-8 时返回错误。
#[tauri::command]
pub async fn remote_text(state: tauri::State<'_, AppState>, id: String) -> AppResult<String> {
    const MAX_TEXT_SIZE: u64 = 5 * 1024 * 1024;

    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    let response = state
        .http
        .get(api::preview_url(&info, id))
        .header(api::TOKEN_NAME, api::build_authorization(&info))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(AppError::Http(format!(
            "HTTP {status}: {}",
            api::safe_external_text(&text)
        )));
    }
    // 先按 Content-Length 拒绝超标文件，避免整文件下载进内存后才发现太大。
    if response
        .content_length()
        .map(|len| len > MAX_TEXT_SIZE)
        .unwrap_or(false)
    {
        return Err(AppError::Api("文件超过 5 MB，无法预览文本".to_string()));
    }

    let bytes = response
        .bytes()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;
    if bytes.len() as u64 > MAX_TEXT_SIZE {
        return Err(AppError::Api("文件超过 5 MB，无法预览文本".to_string()));
    }

    String::from_utf8(bytes.to_vec())
        .map_err(|_| AppError::Api("文件不是 UTF-8 编码的文本".to_string()))
}

/// 去掉名称中的路径与非法字符，用于临时目录中的文件名。
#[cfg(desktop)]
fn temp_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let name: String = name
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();

    if name.is_empty() {
        "file".to_string()
    } else {
        name
    }
}

/// 将远端文件流式写入本地路径。
#[cfg(desktop)]
async fn save_remote_file(
    state: &AppState,
    info: &TerminalInfo,
    id: &str,
    target: &std::path::Path,
) -> AppResult<()> {
    let mut response = state
        .http
        .get(api::download_url(info, id))
        .header(api::TOKEN_NAME, api::build_authorization(info))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(AppError::Http(format!(
            "HTTP {status}: {}",
            api::safe_external_text(&text)
        )));
    }

    let mut file = tokio::fs::File::create(target)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", target.display())))?;

    loop {
        match response.chunk().await {
            Ok(Some(chunk)) => {
                if let Err(e) = file.write_all(&chunk).await {
                    drop(file);
                    let _ = tokio::fs::remove_file(target).await;
                    return Err(AppError::Io(format!("{}: {e}", target.display())));
                }
            }
            Ok(None) => break,
            Err(e) => {
                drop(file);
                let _ = tokio::fs::remove_file(target).await;
                return Err(AppError::Http(e.to_string()));
            }
        }
    }

    file.flush()
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", target.display())))?;

    Ok(())
}

/// 下载远端文件到临时目录，并使用系统默认应用打开。
#[cfg(desktop)]
#[tauri::command]
pub async fn remote_open(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    let dir = std::env::temp_dir().join("nas-open");
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", dir.display())))?;
    let target = dir.join(format!("{id}-{}", temp_name(&name)));

    let cached = tokio::fs::metadata(&target)
        .await
        .map(|meta| meta.len() > 0)
        .unwrap_or(false);
    if !cached {
        save_remote_file(state.inner(), &info, id, &target).await?;
    }

    tauri_plugin_opener::open_path(&target, None::<&str>).map_err(|e| AppError::Api(e.to_string()))
}

/// 设为桌面壁纸：path 非空时直接使用本地文件，否则按 id 下载远端文件到临时目录后设置。
#[cfg(desktop)]
#[tauri::command]
pub async fn set_wallpaper(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    path: String,
) -> AppResult<()> {
    let target = if !path.trim().is_empty() {
        let target = std::path::PathBuf::from(path.trim());
        if !target.exists() {
            return Err(AppError::Api("文件不存在".to_string()));
        }
        target
    } else {
        let info = require_terminal(state.inner())?;
        let id = id.trim();
        parse_i64(id, "文件编号")?;

        let dir = std::env::temp_dir().join("nas-wallpaper");
        tokio::fs::create_dir_all(&dir)
            .await
            .map_err(|e| AppError::Io(format!("{}: {e}", dir.display())))?;
        let target = dir.join(format!("{id}-{}", temp_name(&name)));

        let cached = tokio::fs::metadata(&target)
            .await
            .map(|meta| meta.len() > 0)
            .unwrap_or(false);
        if !cached {
            save_remote_file(state.inner(), &info, id, &target).await?;
        }
        target
    };

    set_system_wallpaper(&target)
}

#[cfg(target_os = "windows")]
fn set_system_wallpaper(path: &std::path::Path) -> AppResult<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::Win32::UI::WindowsAndMessaging::{
        SystemParametersInfoW, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SPI_SETDESKWALLPAPER,
    };

    let wide: Vec<u16> = std::ffi::OsStr::new(path)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_ptr() as *mut _),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
    .map_err(|e| AppError::Api(format!("设置壁纸失败：{e}")))
}

#[cfg(all(desktop, not(target_os = "windows")))]
fn set_system_wallpaper(_path: &std::path::Path) -> AppResult<()> {
    Err(AppError::Api("当前系统暂不支持设置壁纸".to_string()))
}

/// 查询私密空间口令状态。
#[tauri::command]
pub async fn secret_status(state: tauri::State<'_, AppState>) -> AppResult<api::SecretStatus> {
    let info = require_terminal(state.inner())?;
    api::secret_status(&state.http, &info).await
}

/// 设置或校验私密空间口令，返回访问令牌。
#[tauri::command]
pub async fn secret_unlock(
    state: tauri::State<'_, AppState>,
    passcode: String,
    setup: bool,
) -> AppResult<api::SecretAuth> {
    let info = require_terminal(state.inner())?;
    api::secret_unlock(&state.http, &info, &passcode, setup).await
}

/// 从回收站恢复选中记录。
#[tauri::command]
pub async fn trash_restore(state: tauri::State<'_, AppState>, ids: Vec<String>) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要恢复的记录".to_string()));
    }

    api::trash_restore(&state.http, &info, &ids).await
}

/// 清空回收站，未选择时表示清空全部。
#[tauri::command]
pub async fn trash_clear(state: tauri::State<'_, AppState>, ids: Vec<String>) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;

    api::trash_clear(&state.http, &info, &ids).await
}
