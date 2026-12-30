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

/// 业务状态键（与 NasApiState.cs / 三语 i18n 一一对应），禁止直接返回中文文案。
mod state {
    pub const INVALID_PARAM: &str = "api.state.invalid_param";
    pub const DUPLICATE: &str = "api.state.duplicate";
    pub const SECRET_LOCKED: &str = "api.state.secret.locked";
    pub const TRASH_UNSUPPORTED: &str = "api.state.trash.unsupported";
    pub const UPLOAD_TOO_LARGE: &str = "api.state.upload.too_large";
    pub const UPLOAD_MODIFIED: &str = "api.state.upload.modified";
    pub const UPLOAD_FAILED: &str = "api.state.upload.failed";
}

const ROOT_DIR_ID: &str = "0";
const MAX_UPLOAD_SIZE: u64 = 2 * 1024 * 1024 * 1024;
const MAX_CHUNK_SIZE: u64 = 5 * 1024 * 1024;
const MIN_CHUNK_SIZE: u64 = 256 * 1024;
const DEFAULT_CHUNK_SIZE: u64 = 4 * 1024 * 1024;
const CHUNK_CONCURRENCY: usize = 4;
const CHUNK_RETRY_LIMIT: u32 = 3;
const CHUNK_RETRY_BASE_MS: u64 = 200;
const CHUNK_NAME_WIDTH: usize = 6;
const CHUNK_EXT: &str = ".chunk";
const DIR_TREE_PAGE_SIZE: u32 = 200;
const DIR_TREE_FIRST_PAGE: u32 = 1;
const DIR_TREE_MAX_SCAN_DIRS: usize = 5000;
const PROGRESS_EVENT_HASHING: &str = "Hashing";
const PROGRESS_EVENT_PROGRESS: &str = "Progress";
const PROGRESS_EVENT_DONE: &str = "Done";

/// 允许空值表示空间根目录；非空值仍严格校验为数字编号。
fn parse_dir_id(value: &str) -> AppResult<String> {
    let trimmed = value.trim();
    let id = if trimmed.is_empty() { ROOT_DIR_ID } else { trimmed };
    parse_i64(id, "目录编号")?;
    Ok(id.to_string())
}

/// 私密空间要求有效解锁令牌；非私密空间返回空令牌。
fn require_unlocked_secret(space: api::Space, secret: Option<&str>) -> AppResult<String> {
    let secret = secret.unwrap_or_default().trim().to_string();
    if space.is_secret() && secret.is_empty() {
        return Err(AppError::Api(state::SECRET_LOCKED.to_string()));
    }
    Ok(secret)
}

fn send_progress(
    channel: &Channel<serde_json::Value>,
    event: &str,
    name: &str,
    index: usize,
    extra: serde_json::Value,
) {
    let mut value = serde_json::json!({ "event": event, "file": name, "index": index });
    if let (Some(target), Some(source)) = (value.as_object_mut(), extra.as_object()) {
        target.extend(source.clone());
    }
    let _ = channel.send(value);
}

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

/// 新建远端文件夹；三空间统一走通用入口，dir_id 为空时定位对应空间根。
/// 设备根只读由服务端硬校验；公共与私密根允许新建。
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
    if space.is_trash() {
        return Err(AppError::Api(state::TRASH_UNSUPPORTED.to_string()));
    }

    let name = normalize_name(&name)?;
    let secret = require_unlocked_secret(space, secret.as_deref())?;
    let dir_id = parse_dir_id(&dir_id)?;
    api::create_folder(&state.http, &info, space, &dir_id, &secret, &name).await
}

/// 设备根层级路径（/Devices 或 /Devices/<终端>）：只读，不作为移动目标展示。
fn is_devices_root_layer(path: &str) -> bool {
    let trimmed = path.trim_end_matches('/');
    if trimmed.eq_ignore_ascii_case(api::Space::Devices.root_path()) {
        return true;
    }
    let prefix = format!("{}/", api::Space::Devices.root_path());
    if !trimmed.starts_with(&prefix) {
        return false;
    }
    !trimmed[prefix.len()..].contains('/')
}

/// 移动目标目录选择器分页结果。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveTargetPage {
    pub items: Vec<api::FileEntry>,
    pub total: usize,
    pub has_more: bool,
}

/// 设备 / 公共文件移入私密空间指定子目录（dir_id 为 "0" 表示私密根）。
#[tauri::command]
pub async fn remote_move_in_secret(
    state: tauri::State<'_, AppState>,
    secret: String,
    ids: Vec<String>,
    dir_id: String,
    overwrite: Option<bool>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let secret = require_unlocked_secret(api::Space::Secret, Some(&secret))?;
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api(state::INVALID_PARAM.to_string()));
    }
    let dir_id = parse_dir_id(&dir_id)?;
    api::secret_move_in(
        &state.http,
        &info,
        &secret,
        &ids,
        &dir_id,
        overwrite.unwrap_or(false),
    )
    .await
}

/// 通用跨空间移动；目标或源涉及私密路径时需传有效 secret。
#[tauri::command]
pub async fn remote_move(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
    dir_id: String,
    secret: Option<String>,
    overwrite: Option<bool>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api(state::INVALID_PARAM.to_string()));
    }
    parse_i64(&dir_id, "目标目录编号")?;
    api::move_items(
        &state.http,
        &info,
        &ids,
        &dir_id,
        secret.unwrap_or_default().trim(),
        overwrite.unwrap_or(false),
    )
    .await
}

/// 移动前同名冲突预检，供前端弹出覆盖确认。
#[tauri::command]
pub async fn remote_move_check(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
    dir_id: String,
    secret: Option<String>,
) -> AppResult<Vec<String>> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api(state::INVALID_PARAM.to_string()));
    }
    let dir_id = parse_dir_id(&dir_id)?;
    api::move_conflicts(
        &state.http,
        &info,
        &ids,
        &dir_id,
        secret.unwrap_or_default().trim(),
    )
    .await
}

/// 遍历单个空间的全部目录（每层按 200 分页，无静默截断），返回可选目标列表。
async fn collect_space_targets(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: api::Space,
    root_id: &str,
    secret: &str,
) -> AppResult<Vec<api::FileEntry>> {
    let mut result = Vec::new();
    if !space.is_devices() {
        result.push(api::FileEntry {
            id: root_id.to_string(),
            name: String::new(),
            label: String::new(),
            dir_id: ROOT_DIR_ID.to_string(),
            file_type: api::FILE_TYPE_DIR,
            path: space.root_path().to_string(),
            ..Default::default()
        });
    }

    let mut queue = vec![root_id.to_string()];
    let mut seen = std::collections::HashSet::new();
    while let Some(dir_id) = queue.pop() {
        if result.len() >= DIR_TREE_MAX_SCAN_DIRS || !seen.insert(dir_id.clone()) {
            continue;
        }
        let mut page_no = DIR_TREE_FIRST_PAGE;
        loop {
            let page = api::list_files(
                http, info, space, &dir_id,
                page_no, DIR_TREE_PAGE_SIZE, secret, "",
            )
            .await?;
            let count = page.items.len() as i64;
            for item in page.items {
                if item.file_type != api::FILE_TYPE_DIR {
                    continue;
                }
                queue.push(item.id.clone());
                if !(space.is_devices() && is_devices_root_layer(&item.path)) {
                    result.push(item);
                }
            }
            if count == 0 || page_no as i64 * DIR_TREE_PAGE_SIZE as i64 >= page.total_items {
                break;
            }
            page_no += 1;
        }
    }
    Ok(result)
}

/// 列出目标目录树（扁平列表，支持跨空间与分页），供「移动到…」「移入私密」共用。
#[tauri::command]
pub async fn remote_dir_tree(
    state: tauri::State<'_, AppState>,
    spaces: Option<Vec<String>>,
    secret: Option<String>,
    page: Option<u32>,
    limit: Option<u32>,
) -> AppResult<MoveTargetPage> {
    let info = require_terminal(state.inner())?;
    let default_spaces = vec![
        api::Space::Public.key().to_string(),
        api::Space::Devices.key().to_string(),
        api::Space::Secret.key().to_string(),
    ];
    let keys = spaces.unwrap_or(default_spaces);
    let mut parsed = Vec::new();
    for key in keys {
        let space = api::Space::from_key(&key)?;
        if space.is_trash() {
            return Err(AppError::Api(state::TRASH_UNSUPPORTED.to_string()));
        }
        if !parsed.contains(&space) {
            parsed.push(space);
        }
    }
    let secret = if parsed.contains(&api::Space::Secret) {
        require_unlocked_secret(api::Space::Secret, secret.as_deref())?
    } else {
        String::new()
    };
    let roots = api::root_dirs(&state.http, &info).await?;
    let mut all = Vec::new();
    for space in parsed {
        if let Some(root_id) = roots.get(space.key()) {
            all.extend(
                collect_space_targets(&state.http, &info, space, &root_id.to_string(), &secret)
                    .await?,
            );
        }
    }

    let total = all.len();
    let page = page.unwrap_or(DIR_TREE_FIRST_PAGE).max(DIR_TREE_FIRST_PAGE);
    let limit = limit.unwrap_or(DIR_TREE_PAGE_SIZE as u32).max(1) as usize;
    let start = (page as usize - 1).saturating_mul(limit).min(total);
    let end = start.saturating_add(limit).min(total);
    Ok(MoveTargetPage {
        items: all[start..end].to_vec(),
        total,
        has_more: end < total,
    })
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
    if space.is_trash() {
        return Err(AppError::Api(state::TRASH_UNSUPPORTED.to_string()));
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
    let info = require_terminal(state.inner())?;
    let space = api::Space::from_key(&space)?;
    if space.is_trash() {
        return Err(AppError::Api(state::TRASH_UNSUPPORTED.to_string()));
    }
    let secret = require_unlocked_secret(space, secret.as_deref())?;
    let dir_id = dir_id.trim();
    if dir_id.is_empty() || parse_i64(dir_id, "目录编号").is_err() {
        return Err(AppError::Api(state::INVALID_PARAM.to_string()));
    }
    if paths.is_empty() {
        return Err(AppError::Api(state::INVALID_PARAM.to_string()));
    }

    let mut results = Vec::new();
    for (file_index, raw_path) in paths.iter().enumerate() {
        let path = std::path::Path::new(raw_path.trim());
        let meta = tokio::fs::metadata(path)
            .await
            .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;
        let size = meta.len();
        if size > MAX_UPLOAD_SIZE {
            return Err(AppError::Api(state::UPLOAD_TOO_LARGE.to_string()));
        }
        let name = normalize_name(
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .as_ref(),
        )?;
        let mtime = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs());

        send_progress(&on_progress, PROGRESS_EVENT_HASHING, &name, file_index,
            serde_json::json!({ "total": paths.len() }));
        let hash = crate::sync::transfer::sha256_file(path).await?;
        let chunk_size = DEFAULT_CHUNK_SIZE.clamp(MIN_CHUNK_SIZE, MAX_CHUNK_SIZE);
        let prepare = api::manual_upload_prepare(
            &state.http, &info, space, &secret, dir_id, &name, size, &hash, chunk_size,
        )
        .await?;
        if prepare.exists && !overwrite {
            return Err(AppError::Api(state::DUPLICATE.to_string()));
        }

        let chunk_size = (prepare.chunk_size as u64).clamp(MIN_CHUNK_SIZE, MAX_CHUNK_SIZE);
        let total = if size == 0 { 1 } else { size.div_ceil(chunk_size) };
        let mut done = 0usize;

        if !prepare.merged {
            let uploaded: std::collections::HashSet<String> =
                prepare.uploaded.into_iter().collect();
            let slots = Arc::new(Semaphore::new(CHUNK_CONCURRENCY));
            let mut set = JoinSet::new();
            for index in 0..total {
                let chunk_name = format!("{index:0width$}{ext}", width = CHUNK_NAME_WIDTH, ext = CHUNK_EXT);
                if uploaded.contains(&chunk_name) {
                    done += 1;
                    send_progress(&on_progress, PROGRESS_EVENT_PROGRESS, &name, file_index,
                        serde_json::json!({ "uploaded": done, "total": total }));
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
                    for attempt in 0..CHUNK_RETRY_LIMIT {
                        match api::manual_upload_chunk(&http, &info, space, &secret, &hash, index, bytes.clone()).await {
                            Ok(()) => return Ok(()),
                            Err(e) => {
                                last_error = Some(e);
                                if attempt + 1 < CHUNK_RETRY_LIMIT {
                                    tokio::time::sleep(Duration::from_millis(
                                        CHUNK_RETRY_BASE_MS * (1 << attempt))).await;
                                }
                            }
                        }
                    }
                    Err(last_error.unwrap_or_else(|| AppError::Api(state::UPLOAD_FAILED.to_string())))
                });
            }

            while let Some(joined) = set.join_next().await {
                match joined {
                    Ok(Ok(())) => {
                        done += 1;
                        send_progress(&on_progress, PROGRESS_EVENT_PROGRESS, &name, file_index,
                            serde_json::json!({ "uploaded": done, "total": total }));
                    }
                    Ok(Err(e)) => {
                        set.abort_all();
                        return Err(e);
                    }
                    Err(e) => {
                        set.abort_all();
                        return Err(AppError::Api(state::UPLOAD_FAILED.to_string()));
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
            return Err(AppError::Api(state::UPLOAD_MODIFIED.to_string()));
        }

        let reply = api::manual_upload_commit(
            &state.http, &info, space, &secret, dir_id, &name, &hash, size, overwrite,
        )
        .await?;
        send_progress(&on_progress, PROGRESS_EVENT_DONE, &name, file_index,
            serde_json::json!({ "id": reply.id }));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn devices_root_layer_is_readonly_but_children_are_selectable() {
        assert!(is_devices_root_layer("/Devices"));
        assert!(is_devices_root_layer("/Devices/PC-01"));
        assert!(is_devices_root_layer("/Devices/PC-01/"));
        assert!(!is_devices_root_layer("/Devices/PC-01/Backup"));
        assert!(!is_devices_root_layer("/Public/Documents"));
        assert!(!is_devices_root_layer("/Secret/Notes"));
    }
}
