use crate::api;
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::state::AppState;
use serde::Serialize;
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::Manager;
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Semaphore;
use tokio::task::JoinSet;
use tokio::time::Duration;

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

/// 新建远端文件夹；私密空间走专用入口，dir_id 为 "0" 时定位私密根。
#[tauri::command]
pub async fn remote_create_folder(
    state: tauri::State<'_, AppState>,
    space: String,
    dir_id: String,
    name: String,
    secret: Option<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;
    if matches!(space, api::Space::Trash) {
        return Err(AppError::Api("回收站不支持新建文件夹".to_string()));
    }

    let name = normalize_name(&name)?;
    if matches!(space, api::Space::Secret) {
        let secret = secret.unwrap_or_default();
        if secret.trim().is_empty() {
            return Err(AppError::Api("私密空间未解锁".to_string()));
        }
        let dir_id = dir_id.trim();
        let dir_id = if dir_id.is_empty() {
            parse_i64("0", "目录编号")?;
            "0"
        } else {
            parse_i64(dir_id, "目录编号")?;
            dir_id
        };
        api::secret_create_folder(&state.http, &info, secret.trim(), dir_id, &name).await?;
        return Ok(());
    }

    let dir_id = parse_i64(&dir_id, "目录编号")?;
    api::create_folder(&state.http, &info, dir_id, &name).await
}

/// 设备 / 公共文件移入私密空间。
#[tauri::command]
pub async fn remote_move_in_secret(
    state: tauri::State<'_, AppState>,
    secret: String,
    ids: Vec<String>,
    dir_id: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let secret = secret.trim().to_string();
    if secret.is_empty() {
        return Err(AppError::Api("私密空间未解锁".to_string()));
    }
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要移动的内容".to_string()));
    }
    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    let dir_id = dir_id.trim();
    let dir_id = if dir_id.is_empty() {
        parse_i64("0", "目录编号")?;
        "0"
    } else {
        parse_i64(dir_id, "目录编号")?;
        dir_id
    };
    api::secret_move_in(&state.http, &info, &secret, &ids, dir_id).await
}

/// 通用目录间移动；目标或源涉及私密路径时需传有效 secret。
#[tauri::command]
pub async fn remote_move(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
    dir_id: String,
    secret: Option<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要移动的内容".to_string()));
    }
    let ids: Vec<String> = ids.iter().map(|id| id.to_string()).collect();
    parse_i64(&dir_id, "目标目录编号")?;
    api::move_items(
        &state.http,
        &info,
        &ids,
        &dir_id,
        secret.unwrap_or_default().trim(),
        false,
    )
    .await
}

/// 列出指定空间的目录树（扁平列表，含根目录项），供「移动到…」目标选择使用。
#[tauri::command]
pub async fn remote_dir_tree(
    state: tauri::State<'_, AppState>,
    space: String,
    secret: Option<String>,
) -> AppResult<Vec<api::FileEntry>> {
    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;
    if matches!(space, api::Space::Trash) {
        return Err(AppError::Api("回收站不支持移动".to_string()));
    }
    let secret = secret.unwrap_or_default();
    let mut result = Vec::new();
    let mut queue = vec!["0".to_string()];
    let mut seen = std::collections::HashSet::new();

    while let Some(dir_id) = queue.pop() {
        if !seen.insert(dir_id.clone()) || result.len() >= 500 {
            continue;
        }
        let page = api::list_files(
            &state.http, &info, space, &dir_id, 1, 200, secret.trim(), "",
        )
        .await?;
        let mut root_id = String::new();
        let mut children = Vec::new();
        for item in page.items {
            if root_id.is_empty() {
                root_id = item.dir_id.clone();
            }
            if item.file_type == 10 {
                children.push(item);
            }
        }
        if dir_id == "0" && !root_id.is_empty() && !children.is_empty() {
            result.push(api::FileEntry {
                id: root_id,
                name: String::new(),
                label: String::new(),
                dir_id: "0".to_string(),
                file_type: 10,
                path: "/".to_string(),
                ..Default::default()
            });
        }
        for item in children {
            queue.push(item.id.clone());
            result.push(item);
        }
    }
    Ok(result)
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

    api::rename_item(&state.http, &info, id, &name).await
}

/// 批量删除远端文件或文件夹。
#[tauri::command]
pub async fn remote_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;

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

    api::delete_items(&state.http, &info, &ids).await
}

/// 按票据是否存在选择私密或公共读取地址。
fn file_download_url(info: &TerminalInfo, id: &str, ticket: Option<&str>, view: bool) -> String {
    match ticket.map(str::trim).filter(|t| !t.is_empty()) {
        Some(ticket) => api::secret_file_url(info, id, ticket, view),
        None => api::download_url(info, id),
    }
}

/// 返回远端文件的图片预览地址（Df），用于图片显示，不落地缓存。
#[tauri::command]
pub fn remote_media_url(
    state: tauri::State<'_, AppState>,
    id: String,
    ticket: Option<String>,
) -> AppResult<String> {
    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    Ok(file_download_url(&info, id, ticket.as_deref(), true))
}

/// 返回远端文件的下载地址（Df）。图片预览、音视频播放与原生播放器统一使用该地址，
/// 服务端流式返回并支持 Range，避免超大图片在 Vf 下查看失败。
#[tauri::command]
pub fn remote_download_url(
    state: tauri::State<'_, AppState>,
    id: String,
    ticket: Option<String>,
) -> AppResult<String> {
    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    Ok(file_download_url(&info, id, ticket.as_deref(), false))
}

/// 读取远端文本文件内容，超过 5 MB 或非 UTF-8 时返回错误。
#[tauri::command]
pub async fn remote_text(
    state: tauri::State<'_, AppState>,
    id: String,
    ticket: Option<String>,
) -> AppResult<String> {
    const MAX_TEXT_SIZE: u64 = 5 * 1024 * 1024;

    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    let response = state
        .http
        .get(file_download_url(&info, id, ticket.as_deref(), false))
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
    ticket: Option<&str>,
) -> AppResult<()> {
    let mut response = state
        .http
        .get(file_download_url(info, id, ticket, false))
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

/// 下载远端文件到指定名称的临时子目录并缓存，同名非空文件直接复用。
#[cfg(desktop)]
async fn fetch_cached_file(
    state: &AppState,
    info: &TerminalInfo,
    subdir: &str,
    id: &str,
    name: &str,
    ticket: Option<&str>,
) -> AppResult<std::path::PathBuf> {
    let dir = std::env::temp_dir().join(subdir);
    tokio::fs::create_dir_all(&dir)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", dir.display())))?;
    let secret = ticket.map(str::trim).filter(|t| !t.is_empty());
    let target = match secret {
        // 私密文件按票据隔离缓存键，禁止复用公共/旧票据留下的明文副本
        Some(ticket) => {
            let prefix: String = ticket
                .chars()
                .filter(|c| c.is_ascii_alphanumeric())
                .take(16)
                .collect();
            dir.join(format!("{id}-sec-{prefix}-{}", temp_name(name)))
        }
        None => dir.join(format!("{id}-{}", temp_name(name))),
    };

    let cached = secret.is_none()
        && tokio::fs::metadata(&target)
            .await
            .map(|meta| meta.len() > 0)
            .unwrap_or(false);
    if !cached {
        save_remote_file(state, info, id, &target, secret).await?;
    }

    Ok(target)
}

/// 下载远端文件到临时目录，并使用系统默认应用打开。
#[cfg(desktop)]
#[tauri::command]
pub async fn remote_open(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    ticket: Option<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    let target =
        fetch_cached_file(state.inner(), &info, "nas-open", id, &name, ticket.as_deref()).await?;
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

        fetch_cached_file(state.inner(), &info, "nas-wallpaper", id, &name, None).await?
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

/// 为当前页私密文件批量签发短票。
#[tauri::command]
pub async fn secret_ticket(
    state: tauri::State<'_, AppState>,
    secret: String,
    ids: Vec<String>,
) -> AppResult<api::SecretTicketReply> {
    let info = require_terminal(state.inner())?;
    let ids: Vec<String> = ids.iter().map(|id| id.trim().to_string()).collect();
    api::secret_ticket(&state.http, &info, &secret, &ids).await
}

/// 锁屏时清理「系统打开」留下的私密临时明文文件（仅桌面端）。
#[cfg(desktop)]
#[tauri::command]
pub async fn secret_clear_open_cache() -> AppResult<()> {
    let dir = std::env::temp_dir().join("nas-open");
    let mut entries = match tokio::fs::read_dir(&dir).await {
        Ok(entries) => entries,
        Err(_) => return Ok(()),
    };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.contains("-sec-") {
            let _ = tokio::fs::remove_file(entry.path()).await;
        }
    }
    Ok(())
}

/// 非桌面端保留同名命令占位，避免前端调用报错。
#[cfg(not(desktop))]
#[tauri::command]
pub async fn secret_clear_open_cache() -> AppResult<()> {
    Ok(())
}

/// 全空间手动上传：单文件上限 2 GB，走 Prepare → 分片并发 → Merge → Commit，
/// 客户端不落任何本地临时副本，仅把选中的原文件内容按区间读入内存后上传。
#[tauri::command]
pub async fn remote_upload_files(
    state: tauri::State<'_, AppState>,
    space: String,
    secret: Option<String>,
    dir_id: String,
    paths: Vec<String>,
    overwrite: bool,
    on_progress: Channel<serde_json::Value>,
) -> AppResult<Vec<api::SecretUploadCommitReply>> {
    const MAX_SIZE: u64 = 2 * 1024 * 1024 * 1024;
    const MAX_CHUNK: u64 = 5 * 1024 * 1024;
    const MIN_CHUNK: u64 = 256 * 1024;
    const CONCURRENCY: usize = 4;

    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;
    if matches!(space, api::Space::Trash) {
        return Err(AppError::Api("回收站不支持上传".to_string()));
    }
    let secret = secret.unwrap_or_default();
    if matches!(space, api::Space::Secret) && secret.trim().is_empty() {
        return Err(AppError::Api("私密空间未解锁".to_string()));
    }
    let dir_id = dir_id.trim();
    if dir_id.is_empty() || parse_i64(dir_id, "目录编号").is_err() {
        return Err(AppError::Api("请选择目标目录".to_string()));
    }
    if paths.is_empty() {
        return Err(AppError::Api("请选择要上传的文件".to_string()));
    }

    let mut results = Vec::new();
    for (file_index, raw_path) in paths.iter().enumerate() {
        let path = std::path::Path::new(raw_path.trim());
        let meta = tokio::fs::metadata(path)
            .await
            .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
        let size = meta.len();
        if size > MAX_SIZE {
            return Err(AppError::Api(format!(
                "文件「{}」超过 2 GB 上限",
                path.file_name().unwrap_or_default().to_string_lossy()
            )));
        }
        let name = normalize_name(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref(),
        )?;
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());

        let _ = on_progress.send(serde_json::json!({
            "event": "Hashing", "file": name, "index": file_index, "total": paths.len(),
        }));
        let hash = crate::sync::transfer::sha256_file(path).await?;
        let chunk_size = (4 * 1024 * 1024u64).clamp(MIN_CHUNK, MAX_CHUNK);
        let prepare = api::manual_upload_prepare(
            &state.http, &info, space, &secret, dir_id, &name, size, &hash, chunk_size,
        )
        .await?;
        if prepare.exists && !overwrite {
            return Err(AppError::Api(format!("目标文件「{name}」已存在")));
        }

        let chunk_size = (prepare.chunk_size as u64).clamp(MIN_CHUNK, MAX_CHUNK);
        let total = if size == 0 { 1 } else { size.div_ceil(chunk_size) };
        let mut done = 0usize;

        if !prepare.merged {
            let uploaded: std::collections::HashSet<String> =
                prepare.uploaded.into_iter().collect();
            let slots = Arc::new(Semaphore::new(CONCURRENCY));
            let mut set = JoinSet::new();
            for index in 0..total {
                let chunk_name = format!("{index:06}.chunk");
                if uploaded.contains(&chunk_name) {
                    done += 1;
                    let _ = on_progress.send(serde_json::json!({
                        "event": "Progress", "file": name, "index": file_index,
                        "uploaded": done, "total": total,
                    }));
                    continue;
                }

                let permit = slots
                    .clone()
                    .acquire_owned()
                    .await
                    .map_err(|e| AppError::Api(e.to_string()))?;
                let http = state.http.clone();
                let info = info.clone();
                let secret = secret.clone();
                let hash = hash.clone();
                let path = path.to_path_buf();
                let offset = index * chunk_size;
                let length = chunk_size.min(size.saturating_sub(offset));

                set.spawn(async move {
                    let _permit = permit;
                    let bytes = read_segment(&path, offset, length).await?;
                    let mut last_error = None;
                    for attempt in 0..3 {
                        match api::manual_upload_chunk(&http, &info, space, &secret, &hash, index, bytes.clone()).await {
                            Ok(()) => return Ok(()),
                            Err(e) => {
                                last_error = Some(e);
                                if attempt < 2 {
                                    tokio::time::sleep(Duration::from_millis(200 * (1 << attempt))).await;
                                }
                            }
                        }
                    }
                    Err(last_error.unwrap_or_else(|| AppError::Api("分片上传失败".to_string())))
                });
            }

            while let Some(joined) = set.join_next().await {
                match joined {
                    Ok(Ok(())) => {
                        done += 1;
                        let _ = on_progress.send(serde_json::json!({
                            "event": "Progress", "file": name, "index": file_index,
                            "uploaded": done, "total": total,
                        }));
                    }
                    Ok(Err(e)) => {
                        set.abort_all();
                        return Err(e);
                    }
                    Err(e) => {
                        set.abort_all();
                        return Err(AppError::Api(format!("分片任务失败: {e}")));
                    }
                }
            }

            api::manual_upload_merge(&state.http, &info, space, &secret, &hash, size).await?;
        }

        // 复核本地文件未被编辑，避免 hash 与实际内容不符
        let after = tokio::fs::metadata(path)
            .await
            .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
        let after_mtime = after.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());
        if after.len() != size || after_mtime != mtime {
            return Err(AppError::Api(format!("文件「{name}」在上传期间被修改，请重试")));
        }

        let reply = api::manual_upload_commit(
            &state.http, &info, space, &secret, dir_id, &name, &hash, size, overwrite,
        )
        .await?;
        let _ = on_progress.send(serde_json::json!({
            "event": "Done", "file": name, "index": file_index, "id": reply.id,
        }));
        results.push(reply);
    }

    Ok(results)
}

async fn read_segment(path: &std::path::Path, offset: u64, length: u64) -> AppResult<Vec<u8>> {
    let mut file = tokio::fs::File::open(path)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
    file.seek(std::io::SeekFrom::Start(offset))
        .await
        .map_err(|e| AppError::Io(e.to_string()))?;
    let mut buffer = vec![0u8; length as usize];
    file.read_exact(&mut buffer)
        .await
        .map_err(|e| AppError::Io(format!("读取分片失败 {}: {e}", path.display())))?;
    Ok(buffer)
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

/// 创建文件分享（仅单个远端文件，私密空间不支持）。
#[tauri::command]
pub async fn remote_share_create(
    state: tauri::State<'_, AppState>,
    res_id: String,
    max_uses: i64,
    expire_time: i64,
    note: Option<String>,
) -> AppResult<api::ShareCreateResult> {
    let info = require_terminal(state.inner())?;
    let res_id = parse_i64(&res_id, "文件编号")?;
    if !(0..=999999).contains(&max_uses) {
        return Err(AppError::Api("可访问次数不合法".to_string()));
    }
    if expire_time < 0 {
        return Err(AppError::Api("有效期限不合法".to_string()));
    }
    let note = note.unwrap_or_default().trim().to_string();
    if note.chars().count() > 200 {
        return Err(AppError::Api("分享说明不能超过 200 字".to_string()));
    }

    api::share_create(&state.http, &info, res_id, max_uses, expire_time, note).await
}

/// 查询我的分享列表。
#[tauri::command]
pub async fn remote_share_list(
    state: tauri::State<'_, AppState>,
    page: u32,
    limit: u32,
) -> AppResult<api::PageResult<api::ShareEntry>> {
    let info = require_terminal(state.inner())?;
    api::share_list(&state.http, &info, page.max(1), limit.clamp(1, 100)).await
}

/// 撤销分享。
#[tauri::command]
pub async fn remote_share_revoke(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要撤销的分享".to_string()));
    }

    api::share_revoke(&state.http, &info, ids).await
}

/// 将远端文件流式下载到应用缓存目录，供 Android / HarmonyOS 系统分享面板以
/// FileProvider content:// URI 发送文件本体；鉴权令牌只在应用内部使用，不外泄给第三方应用。
#[tauri::command]
pub async fn remote_download_to_cache(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
    name: String,
    ticket: Option<String>,
) -> AppResult<String> {
    let info = require_terminal(state.inner())?;
    let id = parse_i64(&id, "文件编号")?.to_string();
    let safe_name: String = name
        .trim()
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'))
        .take(120)
        .collect();
    let safe_name = if safe_name.is_empty() {
        format!("file_{id}")
    } else {
        safe_name
    };

    let dir = app
        .path()
        .cache_dir()
        .map_err(|error| AppError::Io(error.to_string()))?
        .join("share");
    tokio::fs::create_dir_all(&dir).await?;
    let target = dir.join(format!("{id}_{safe_name}"));
    let partial = dir.join(format!("{id}_{safe_name}.part"));
    let _ = tokio::fs::remove_file(&target).await;

    let url = file_download_url(&info, &id, ticket.as_deref(), false);
    let response = state
        .http
        .get(&url)
        .header(api::TOKEN_NAME, api::build_authorization(&info))
        .send()
        .await
        .map_err(AppError::from_reqwest)?;
    if !response.status().is_success() {
        return Err(AppError::Http(format!(
            "下载文件失败：HTTP {}",
            response.status()
        )));
    }

    let mut file = tokio::fs::File::create(&partial).await?;
    let mut stream = response;
    while let Some(chunk) = stream.chunk().await.map_err(AppError::from_reqwest)? {
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    drop(file);
    tokio::fs::rename(&partial, &target).await?;
    Ok(target.to_string_lossy().to_string())
}
