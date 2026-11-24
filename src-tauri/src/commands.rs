use crate::api;
use crate::config::{self, AppConfig};
use crate::error::{AppError, AppResult};
use crate::local_fs::{self, LocalList};
use crate::session::TerminalInfo;
use crate::state::AppState;
use crate::sync::logger;
use crate::sync::model::{
    boolean, direction, dss, handle, kind, opt, remote_node, result, row_delete, row_status,
    sync_mode,
};
use serde::{Deserialize, Serialize};
use std::path::Path;
use tauri::AppHandle;
use tauri::Manager;
use tauri_plugin_autostart::ManagerExt;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppInfo {
    pub name: String,
    pub version: String,
    pub tauri_version: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub config_dir: String,
    pub db_path: String,
}

#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

#[tauri::command]
pub fn app_info(app: AppHandle, state: tauri::State<'_, AppState>) -> AppInfo {
    let package = app.package_info();

    AppInfo {
        name: package.name.clone(),
        version: package.version.to_string(),
        tauri_version: tauri::VERSION.to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: state.data_dir.to_string_lossy().to_string(),
        config_dir: state.config_dir.to_string_lossy().to_string(),
        db_path: state.db_path.to_string_lossy().to_string(),
    }
}

/// 打开程序目录或应用数据目录。
#[tauri::command]
pub fn open_app_dir(state: tauri::State<'_, AppState>, kind: String) -> AppResult<()> {
    let path = match kind.as_str() {
        "exe" => std::env::current_exe()
            .map_err(|e| AppError::Api(e.to_string()))?
            .parent()
            .map(std::path::Path::to_path_buf)
            .ok_or_else(|| AppError::Api("无法获取程序目录".to_string()))?,
        "data" => state.data_dir.clone(),
        _ => return Err(AppError::Api("无效的目录类型".to_string())),
    };

    tauri_plugin_opener::open_path(&path, None::<&str>)
        .map_err(|e| AppError::Api(e.to_string()))
}

#[tauri::command]
pub fn config_get(state: tauri::State<'_, AppState>) -> AppConfig {
    config::load(&state.config_dir)
}

#[tauri::command]
pub fn config_set(state: tauri::State<'_, AppState>, config: AppConfig) -> AppResult<()> {
    config::save(&state.config_dir, &config)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateConfigInfo {
    /// 发布配置中的更新源数量，为 0 表示当前构建未开启自动更新。
    pub endpoints: usize,
}

#[tauri::command]
pub fn update_config(app: AppHandle) -> UpdateConfigInfo {
    let endpoints = app
        .config()
        .plugins
        .0
        .get("updater")
        .and_then(|value| value.get("endpoints"))
        .and_then(|value| value.as_array())
        .map(|items| items.len())
        .unwrap_or(0);

    UpdateConfigInfo { endpoints }
}

#[tauri::command]
pub async fn setting_get(
    state: tauri::State<'_, AppState>,
    key: String,
) -> AppResult<Option<String>> {
    Ok(crate::db::get_setting(&state.db, &key).await?)
}

#[tauri::command]
pub async fn setting_set(
    state: tauri::State<'_, AppState>,
    key: String,
    value: String,
) -> AppResult<()> {
    crate::db::set_setting(&state.db, &key, &value).await?;
    Ok(())
}

/// 读取本地会话，未绑定时返回 null。
#[tauri::command]
pub fn terminal_status(state: tauri::State<'_, AppState>) -> Option<TerminalInfo> {
    TerminalInfo::load(&state.data_dir)
}

/// 设备绑定，成功后写入 info.json。
#[tauri::command]
pub async fn terminal_bind(
    state: tauri::State<'_, AppState>,
    host: String,
    codes: String,
    pass: String,
) -> AppResult<TerminalInfo> {
    let info = api::bind(&state.http, &host, &codes, &pass).await?;
    info.save(&state.data_dir)?;

    Ok(info)
}

/// 刷新访问令牌。
#[tauri::command]
pub async fn terminal_refresh(state: tauri::State<'_, AppState>) -> AppResult<TerminalInfo> {
    let current = TerminalInfo::load(&state.data_dir)
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))?;

    let next = api::refresh(&state.http, &current).await?;
    next.save(&state.data_dir)?;

    Ok(next)
}

/// 退出登录，保留主机地址。
#[tauri::command]
pub fn terminal_logout(state: tauri::State<'_, AppState>) -> AppResult<()> {
    if let Some(mut info) = TerminalInfo::load(&state.data_dir) {
        info.clear_token();
        info.save(&state.data_dir)?;
    }

    Ok(())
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
    let info = TerminalInfo::load(&state.data_dir)
        .filter(|info| info.is_bound())
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))?;

    let items = api::init_folders(&state.http, &info).await?;
    crate::db::replace_folders(&state.db, &items).await?;

    Ok(items
        .into_iter()
        .map(|(key, value)| FolderConfig { key, value })
        .collect())
}

/// 读取已绑定终端，未绑定或已过期时返回未授权错误。
fn require_terminal(state: &AppState) -> AppResult<TerminalInfo> {
    TerminalInfo::load(&state.data_dir)
        .filter(|info| info.is_bound())
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))
}

fn parse_id(id: &str) -> AppResult<i64> {
    id.trim()
        .parse::<i64>()
        .map_err(|_| AppError::Api(format!("无效的编号: {id}")))
}

fn parse_ids(ids: &[String]) -> AppResult<Vec<i64>> {
    ids.iter()
        .map(|id| {
            id.trim()
                .parse::<i64>()
                .map_err(|_| AppError::Api(format!("无效的编号: {id}")))
        })
        .collect()
}

fn parse_i64(text: &str, label: &str) -> AppResult<i64> {
    text.trim()
        .parse::<i64>()
        .map_err(|_| AppError::Api(format!("无效的{label}: {text}")))
}

/// 校验远端目录/文件名称。
fn normalize_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Api("名称不能为空".to_string()));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(AppError::Api("名称不能包含路径分隔符".to_string()));
    }

    Ok(name.to_string())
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

/// 返回远端文件的预览地址，前端直接交给图片/音视频控件播放，不落地缓存。
#[tauri::command]
pub fn remote_media_url(state: tauri::State<'_, AppState>, id: String) -> AppResult<String> {
    let info = require_terminal(state.inner())?;
    let id = id.trim();
    parse_i64(id, "文件编号")?;

    Ok(api::preview_url(&info, id))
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
        return Err(AppError::Http(format!("HTTP {status}: {text}")));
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
        return Err(AppError::Http(format!("HTTP {status}: {text}")));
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

    tauri_plugin_opener::open_path(&target, None::<&str>)
        .map_err(|e| AppError::Api(e.to_string()))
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
pub async fn trash_restore(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要恢复的记录".to_string()));
    }

    api::trash_restore(&state.http, &info, &ids).await
}

/// 清空回收站，未选择时表示清空全部。
#[tauri::command]
pub async fn trash_clear(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let ids = parse_ids(&ids)?;

    api::trash_clear(&state.http, &info, &ids).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFolder {
    /// 雪花编号按字符串返回，避免前端精度丢失。
    pub id: String,
    pub name: String,
    pub local_path: String,
    pub remote_node: i32,
    pub remote_path: String,
    pub sync: i32,
    pub inc: i32,
    pub css: i32,
    pub dss: i32,
    pub feq: i32,
    pub feq_qty: i32,
    pub feq_uom: i32,
    pub auto_clean: i32,
    pub keep_days: i32,
    pub include_all: i32,
    pub include_cats: Vec<i32>,
    pub include_exts: Vec<String>,
    pub include_docs: Vec<String>,
    pub include_dirs: Vec<String>,
    pub exclude_cats: Vec<i32>,
    pub exclude_exts: Vec<String>,
    pub exclude_docs: Vec<String>,
    pub exclude_dirs: Vec<String>,
    pub min_size: i64,
    pub max_size: i64,
    pub enabled: bool,
}

fn decode_json_list<T: serde::de::DeserializeOwned>(text: &Option<String>) -> Vec<T> {
    text.as_deref()
        .and_then(|value| serde_json::from_str::<Vec<T>>(value).ok())
        .unwrap_or_default()
}

fn encode_json_list<T: Serialize>(items: &[T]) -> Option<String> {
    if items.is_empty() {
        None
    } else {
        serde_json::to_string(items).ok()
    }
}

impl From<crate::db::folder_map::Model> for SyncFolder {
    fn from(model: crate::db::folder_map::Model) -> Self {
        SyncFolder {
            id: model.id.to_string(),
            name: model.name,
            local_path: model.local_path,
            remote_node: model.remote_node,
            remote_path: model.remote_path,
            sync: model.sync,
            inc: model.inc,
            css: model.css,
            dss: model.dss,
            feq: model.feq,
            feq_qty: model.feq_qty,
            feq_uom: model.feq_uom,
            auto_clean: model.auto_clean,
            keep_days: model.keep_days,
            include_all: model.include_all,
            include_cats: decode_json_list(&model.include_cats),
            include_exts: decode_json_list(&model.include_exts),
            include_docs: decode_json_list(&model.include_docs),
            include_dirs: decode_json_list(&model.include_dirs),
            exclude_cats: decode_json_list(&model.exclude_cats),
            exclude_exts: decode_json_list(&model.exclude_exts),
            exclude_docs: decode_json_list(&model.exclude_docs),
            exclude_dirs: decode_json_list(&model.exclude_dirs),
            min_size: model.min_size,
            max_size: model.max_size,
            // 与旧库一致：row_status 1 为启用，2 为禁用。
            enabled: model.row_status == row_status::ENABLED,
        }
    }
}

/// 前端提交的目录配置，字段与旧库 nas_cfg_folder 一一对应。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncFolderInput {
    pub id: Option<String>,
    pub name: String,
    pub local_path: String,
    pub remote_node: i32,
    pub remote_path: String,
    pub sync: i32,
    pub inc: i32,
    pub css: i32,
    pub dss: i32,
    pub feq: i32,
    pub feq_qty: i32,
    pub feq_uom: i32,
    pub auto_clean: i32,
    pub keep_days: i32,
    pub include_all: i32,
    pub include_cats: Vec<i32>,
    pub include_exts: Vec<String>,
    pub include_docs: Vec<String>,
    pub include_dirs: Vec<String>,
    pub exclude_cats: Vec<i32>,
    pub exclude_exts: Vec<String>,
    pub exclude_docs: Vec<String>,
    pub exclude_dirs: Vec<String>,
    pub min_size: i64,
    pub max_size: i64,
}

/// 允许同步的远端节点：设备 / 私密 / 公共。
const SYNC_NODES: [i32; 3] = [
    remote_node::DEVICE,
    remote_node::SECRET,
    remote_node::PUBLIC,
];

/// 允许包含的文件分类：图像 / 音频 / 视频 / 办公文档 / 归档文件。
const FILE_CATS: [i32; 5] = [
    kind::IMAGE,
    kind::AUDIO,
    kind::VIDEO,
    kind::OFFICE,
    kind::ARCHIVE,
];

fn normalize_remote_path(path: &str) -> String {
    let segments: Vec<&str> = path
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != "." && *part != "..")
        .collect();

    if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    }
}

/// 与旧客户端 ChangeNativePath 一致，按节点生成默认远端路径。
fn default_remote_path(node: i32, terminal_codes: &str, name: &str) -> String {
    let codes = terminal_codes.trim().trim_matches('/');
    match node {
        remote_node::SECRET => format!("/Secret/{name}"),
        remote_node::PUBLIC => format!("/Public/{name}"),
        _ => {
            if codes.is_empty() {
                format!("/Devices/{name}")
            } else {
                format!("/Devices/{codes}/{name}")
            }
        }
    }
}

fn normalize_exts(items: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let ext = if item.starts_with('.') {
            item.to_string()
        } else {
            format!(".{item}")
        };
        if !result.contains(&ext) {
            result.push(ext);
        }
    }

    result
}

fn normalize_docs(items: &[String], exclude: bool) -> Vec<String> {
    let mut result = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        // 与旧客户端一致：排除规则忽略 * 和 /，包含规则忽略 * 和 ?。
        if item == "*" || (exclude && item == "/") || (!exclude && item == "?") {
            continue;
        }
        if !result.contains(&item.to_string()) {
            result.push(item.to_string());
        }
    }

    result
}

fn normalize_dirs(items: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }

        let mut dir = item.to_string();
        if !dir.starts_with('\\') {
            dir.insert(0, '\\');
        }
        if !dir.ends_with('\\') {
            dir.push('\\');
        }
        if dir == "\\*\\" || dir == "\\?\\" {
            continue;
        }
        if !result.contains(&dir) {
            result.push(dir);
        }
    }

    result
}

fn normalize_bool(value: i32) -> i32 {
    if value == boolean::YES {
        boolean::YES
    } else {
        boolean::NO
    }
}

/// 分页后的目录映射。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFolderPage {
    pub items: Vec<SyncFolder>,
    pub total: i64,
}

/// 分页后的同步任务状态。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatusPage {
    pub items: Vec<crate::sync::FolderStatus>,
    pub total: i64,
}

/// limit 为 0 时返回全部，便于下拉选项等场景复用同一命令。
fn page_slice<T>(rows: Vec<T>, page: Option<u32>, limit: Option<u32>) -> Vec<T> {
    let limit = limit.unwrap_or(0) as usize;
    if limit == 0 {
        return rows;
    }

    let page = page.unwrap_or(1).max(1) as usize;
    rows.into_iter().skip((page - 1) * limit).take(limit).collect()
}

/// 列出本地目录映射。
#[tauri::command]
pub async fn sync_folder_list(
    state: tauri::State<'_, AppState>,
    page: Option<u32>,
    limit: Option<u32>,
) -> AppResult<SyncFolderPage> {
    let info = require_terminal(state.inner())?;
    let rows = crate::db::list_sync_folders(&state.db, info.terminal_id).await?;
    let total = rows.len() as i64;
    let items = page_slice(rows, page, limit)
        .into_iter()
        .map(SyncFolder::from)
        .collect();

    Ok(SyncFolderPage { items, total })
}

/// 新增或更新目录映射，返回记录编号。
#[tauri::command]
pub async fn sync_folder_save(
    state: tauri::State<'_, AppState>,
    input: SyncFolderInput,
) -> AppResult<String> {
    let info = require_terminal(state.inner())?;

    let local_path = input
        .local_path
        .trim()
        .trim_end_matches('\\')
        .to_string();
    if local_path.is_empty() {
        return Err(AppError::Api("请选择本地目录".to_string()));
    }
    if !Path::new(&local_path).is_dir() {
        return Err(AppError::Api(format!("本地目录不存在: {local_path}")));
    }

    if !SYNC_NODES.contains(&input.remote_node) {
        return Err(AppError::Api(format!("不支持的远端节点: {}", input.remote_node)));
    }
    if !(sync_mode::UPLOAD..=sync_mode::BOTH).contains(&input.sync) {
        return Err(AppError::Api("请选择同步方向".to_string()));
    }
    if !(boolean::NO..=boolean::YES).contains(&input.inc) {
        return Err(AppError::Api("请选择同步策略".to_string()));
    }
    if matches!(input.sync, sync_mode::DOWNLOAD | sync_mode::BOTH)
        && !(dss::SKIP..=dss::PHYSICAL).contains(&input.dss)
    {
        return Err(AppError::Api("请选择删除策略".to_string()));
    }

    let mut name = input.name.trim().to_string();
    if name.is_empty() {
        name = Path::new(&local_path)
            .file_name()
            .map(|item| item.to_string_lossy().to_string())
            .filter(|item| !item.is_empty())
            .unwrap_or_else(|| local_path.clone());
    }

    let id = input.id.as_deref().map(parse_id).transpose()?;
    let rows = crate::db::list_sync_folders(&state.db, info.terminal_id).await?;

    // 本地目录不能相互包含，避免同一批文件被重复同步。
    let current = format!("{}\\", local_path.to_lowercase().trim_end_matches('\\'));
    for row in &rows {
        if Some(row.id) == id {
            continue;
        }
        let other = format!("{}\\", row.local_path.to_lowercase().trim_end_matches('\\'));
        if current.starts_with(&other) || other.starts_with(&current) {
            return Err(AppError::Api("已存在相同的本地路径".to_string()));
        }
    }

    // 名称重复时追加序号，与旧客户端行为一致。
    let base_name = name.clone();
    let mut index = 1;
    while rows
        .iter()
        .any(|row| Some(row.id) != id && row.name == name)
    {
        name = format!("{base_name}({index})");
        index += 1;
    }

    let mut remote_path = normalize_remote_path(&input.remote_path);
    if remote_path == "/" {
        remote_path = default_remote_path(input.remote_node, &info.terminal_codes, &name);
    }

    let include_all = normalize_bool(input.include_all);
    let include_cats: Vec<i32> = {
        let mut cats = Vec::new();
        for cat in &input.include_cats {
            if FILE_CATS.contains(cat) && !cats.contains(cat) {
                cats.push(*cat);
            }
        }
        cats
    };
    let include_exts = normalize_exts(&input.include_exts);
    if include_all != boolean::YES && include_cats.is_empty() && include_exts.is_empty() {
        return Err(AppError::Api("请选择包含文件类型".to_string()));
    }

    let include_docs = normalize_docs(&input.include_docs, false);
    let include_dirs = normalize_dirs(&input.include_dirs);
    let exclude_cats: Vec<i32> = {
        let mut cats = Vec::new();
        for cat in &input.exclude_cats {
            if FILE_CATS.contains(cat) && !cats.contains(cat) {
                cats.push(*cat);
            }
        }
        cats
    };
    let exclude_exts = normalize_exts(&input.exclude_exts);
    let exclude_docs = normalize_docs(&input.exclude_docs, true);
    let exclude_dirs = normalize_dirs(&input.exclude_dirs);

    // 目录以服务端登记为准：保存时登记配置，并取回服务端编号与远端根目录。
    let configs = api::list_sync_folder_configs(&state.http, &info).await?;
    let existing = id
        .and_then(|local| configs.iter().find(|item| item.id == local))
        .or_else(|| {
            configs.iter().find(|item| {
                item.remote_path.trim_end_matches('/') == remote_path.trim_end_matches('/')
            })
        });

    let mut payload = serde_json::json!({
        "name": name,
        "local_path": local_path,
        "remote_node": input.remote_node,
        "remote_path": remote_path,
        "sync": input.sync,
        "inc": input.inc,
        "css": input.css,
        "dss": input.dss,
        "feq_type": input.feq,
        "feq_qty": input.feq_qty.max(0),
        "feqUnit": input.feq_uom,
        "include_all": include_all,
        "include_cats": include_cats,
        "include_exts": include_exts,
        "include_docs": include_docs,
        "include_dirs": include_dirs,
        "exclude_cats": exclude_cats,
        "exclude_exts": exclude_exts,
        "exclude_docs": exclude_docs,
        "exclude_dirs": exclude_dirs,
        "min_size": input.min_size.max(0),
        "max_size": input.max_size.max(0),
        "res_id": existing.map(|item| item.res_id).unwrap_or(0),
        "row_status": row_status::ENABLED,
    });
    if let Some(item) = existing {
        payload["id"] = serde_json::json!(item.id);
    }

    let saved_config = api::save_sync_folder_config(&state.http, &info, &payload).await?;
    if saved_config.id <= 0 {
        return Err(AppError::Api("服务端未返回目录编号".to_string()));
    }
    if let Some(local) = id {
        if local != saved_config.id {
            crate::db::adopt_sync_folder_ids(
                &state.db,
                local,
                saved_config.id,
                saved_config.res_id,
            )
            .await?;
        }
    }

    let saved = crate::db::save_sync_folder(
        &state.db,
        info.terminal_id,
        crate::db::SyncFolderInput {
            id: Some(saved_config.id),
            res_id: saved_config.res_id,
            name,
            local_path,
            remote_node: input.remote_node,
            remote_path,
            sync: input.sync,
            inc: input.inc,
            css: input.css,
            dss: input.dss,
            feq: input.feq,
            feq_qty: input.feq_qty.max(0),
            feq_uom: input.feq_uom,
            auto_clean: normalize_bool(input.auto_clean),
            keep_days: input.keep_days.clamp(0, 365),
            include_all,
            include_cats: encode_json_list(&include_cats),
            include_exts: encode_json_list(&include_exts),
            include_docs: encode_json_list(&include_docs),
            include_dirs: encode_json_list(&include_dirs),
            exclude_cats: encode_json_list(&exclude_cats),
            exclude_exts: encode_json_list(&exclude_exts),
            exclude_docs: encode_json_list(&exclude_docs),
            exclude_dirs: encode_json_list(&exclude_dirs),
            min_size: input.min_size.max(0),
            max_size: input.max_size.max(0),
        },
    )
    .await?;

    Ok(saved.to_string())
}

/// 启用或停用目录映射，并同步调整调度状态。
#[tauri::command]
pub async fn sync_folder_set_enabled(
    state: tauri::State<'_, AppState>,
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    id: String,
    enabled: bool,
) -> AppResult<()> {
    let folder_id = parse_id(&id)?;
    crate::db::set_sync_folder_enabled(&state.db, folder_id, enabled).await?;
    if enabled {
        // 重新启用后立即恢复调度与文件侦听。
        engine.start(folder_id).await?;
    } else {
        engine.stop(folder_id).await?;
    }

    Ok(())
}

/// 删除目录映射。
#[tauri::command]
pub async fn sync_folder_delete(
    state: tauri::State<'_, AppState>,
    id: String,
) -> AppResult<()> {
    crate::db::delete_sync_folder(&state.db, parse_id(&id)?).await?;

    Ok(())
}

/// 同步日志列表项，编号类字段按字符串返回，避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLog {
    pub id: String,
    pub folder_id: String,
    pub folder_name: String,
    pub name: String,
    pub path: String,
    pub size: i64,
    pub hash: String,
    pub r#type: i32,
    pub kind: i32,
    pub opt: i32,
    pub dir: i32,
    pub src: String,
    pub handle: i32,
    pub result: i32,
    pub retry_qty: i32,
    pub message: String,
    pub row_status: i32,
    pub modify_time: i64,
    pub update_time: i64,
    pub create_time: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLogPage {
    pub total: u64,
    pub page: u32,
    pub limit: u32,
    pub items: Vec<SyncLog>,
}

/// 过滤无效的枚举条件，0 与未知值均视为“所有”。
fn normalize_filter(value: Option<i32>, allowed: &[i32]) -> Option<i32> {
    value.filter(|item| allowed.contains(item))
}

/// 分页查询同步日志。
#[tauri::command]
pub async fn sync_log_list(
    state: tauri::State<'_, AppState>,
    folder_id: Option<String>,
    dir: Option<i32>,
    opt: Option<i32>,
    handle: Option<i32>,
    result: Option<i32>,
    keyword: Option<String>,
    page: u32,
    limit: u32,
) -> AppResult<SyncLogPage> {
    let folder_id = match folder_id.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() && text != "0" => Some(parse_id(text)?),
        _ => None,
    };

    let filter = crate::db::LogFilter {
        folder_id,
        dir: normalize_filter(dir, &[direction::UPLOAD, direction::DOWNLOAD]),
        opt: normalize_filter(
            opt,
            &[
                opt::DELETE,
                opt::RESTORE,
                opt::CREATE,
                opt::CHANGE,
                opt::RENAME,
                opt::MOVE,
                opt::COPY,
                opt::COMPRESS,
                opt::EXTRACT,
                opt::SHARE,
                opt::UNSHARE,
                opt::PRIVATE,
                opt::UNPRIVATE,
            ],
        ),
        handle: normalize_filter(
            handle,
            &[
                handle::PENDING,
                handle::PAUSED,
                handle::RUNNING,
                handle::DONE,
            ],
        ),
        result: normalize_filter(result, &[result::FAILURE, result::SUCCESS]),
        keyword,
    };

    let page = page.max(1);
    let limit = limit.clamp(1, 200);
    let (rows, total) = crate::db::list_sync_logs(&state.db, &filter, page, limit).await?;

    // 目录名称用于列表展示，未绑定终端时保持为空。
    let mut names = std::collections::HashMap::new();
    if let Some(info) = TerminalInfo::load(&state.data_dir).filter(|info| info.is_bound()) {
        if let Ok(items) = crate::db::list_sync_folders(&state.db, info.terminal_id).await {
            for item in items {
                names.insert(item.id, item.name);
            }
        }
    }

    let items = rows
        .into_iter()
        .map(|model| SyncLog {
            id: model.id.to_string(),
            folder_id: model.folder_id.to_string(),
            folder_name: names.get(&model.folder_id).cloned().unwrap_or_default(),
            name: model.name,
            path: model.path,
            size: model.size,
            hash: model.hash.unwrap_or_default(),
            r#type: model.file_type,
            kind: model.kind,
            opt: model.opt,
            dir: model.dir,
            src: model.src.unwrap_or_default(),
            handle: model.handle,
            result: model.result,
            retry_qty: model.retry_qty,
            message: model.message.unwrap_or_default(),
            row_status: model.row_status,
            modify_time: model.modify_time,
            update_time: model.update_time,
            create_time: model.create_time,
        })
        .collect();

    Ok(SyncLogPage {
        total,
        page,
        limit,
        items,
    })
}

/// 删除选中的同步日志。
#[tauri::command]
pub async fn sync_log_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的日志".to_string()));
    }

    Ok(crate::db::delete_sync_logs(&state.db, &ids).await? as u32)
}

/// 清理同步日志：keep_days 为空时清空全部。
#[tauri::command]
pub async fn sync_log_clear(
    state: tauri::State<'_, AppState>,
    keep_days: Option<i32>,
) -> AppResult<u32> {
    Ok(crate::db::clear_sync_logs(&state.db, keep_days).await? as u32)
}

/// 将选中日志重置为待处理。
#[tauri::command]
pub async fn sync_log_retry(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要重新同步的日志".to_string()));
    }

    Ok(crate::db::retry_sync_logs(&state.db, &ids).await? as u32)
}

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

/// 分页返回同步目录的运行状态，limit 为 0 时返回全部。
#[tauri::command]
pub async fn sync_status(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    page: Option<u32>,
    limit: Option<u32>,
) -> AppResult<SyncStatusPage> {
    let (items, total) = engine
        .status_page(page.unwrap_or(1), limit.unwrap_or(0))
        .await;

    Ok(SyncStatusPage { items, total })
}

/// 启动指定同步目录。
#[tauri::command]
pub async fn sync_start(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
) -> AppResult<()> {
    engine.start(parse_id(&folder_id)?).await
}

/// 停止指定同步目录。
#[tauri::command]
pub async fn sync_stop(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
) -> AppResult<()> {
    engine.stop(parse_id(&folder_id)?).await
}

/// 立即对指定目录执行一次全量扫描。
#[tauri::command]
pub async fn sync_scan(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
) -> AppResult<()> {
    engine.scan_now(parse_id(&folder_id)?).await
}

// =================== Notes ===================

/// 便签视图对象，id / nasId 以字符串返回，避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteItem {
    pub id: String,
    pub nas_id: String,
    pub res_id: String,
    pub client: i32,
    pub types: i32,
    pub title: String,
    pub content: String,
    pub preview: String,
    pub folder: String,
    pub source: String,
    pub color: i32,
    pub date_created: i64,
    pub date_modified: i64,
    pub reminder_time: i64,
    pub pinned: bool,
    pub archived: bool,
    pub priority: i32,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_handle: i32,
    pub sync_result: i32,
    pub sync_message: String,
    pub row_status: i32,
    pub update_time: i64,
    pub create_time: i64,
}

impl From<crate::db::note::Model> for NoteItem {
    fn from(model: crate::db::note::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            res_id: model.res_id,
            client: model.client,
            types: model.types,
            title: model.title,
            content: model.content.unwrap_or_default(),
            preview: model.preview,
            folder: model.folder,
            source: model.source.unwrap_or_default(),
            color: model.color,
            date_created: model.date_created,
            date_modified: model.date_modified,
            reminder_time: model.reminder_time,
            pinned: model.pinned,
            archived: model.archived,
            priority: model.priority,
            row_delete: model.row_delete,
            modify_time: model.modify_time,
            sync_time: model.sync_time,
            sync_handle: model.sync_handle,
            sync_result: model.sync_result,
            sync_message: model.sync_message,
            row_status: model.row_status,
            update_time: model.update_time,
            create_time: model.create_time,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    pub id: Option<String>,
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub folder: Option<String>,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub color: i32,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub priority: i32,
    #[serde(default)]
    pub reminder_time: i64,
    #[serde(default)]
    pub res_id: Option<String>,
}

/// 笔记列表，keyword 为空时返回全部。
#[tauri::command]
pub async fn note_list(
    state: tauri::State<'_, AppState>,
    keyword: Option<String>,
) -> AppResult<Vec<NoteItem>> {
    let rows = crate::db::list_notes(&state.db, keyword.as_deref()).await?;
    Ok(rows.into_iter().map(NoteItem::from).collect())
}

#[tauri::command]
pub async fn note_get(
    state: tauri::State<'_, AppState>,
    id: String,
) -> AppResult<Option<NoteItem>> {
    Ok(crate::db::get_note(&state.db, parse_id(&id)?)
        .await?
        .map(NoteItem::from))
}

/// 新增或更新笔记，返回保存后的完整记录。
#[tauri::command]
pub async fn note_save(
    state: tauri::State<'_, AppState>,
    input: NoteInput,
) -> AppResult<NoteItem> {
    let id = match input.id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_id(value)?),
        _ => None,
    };

    let model = crate::db::save_note(
        &state.db,
        crate::db::NoteInput {
            id,
            title: input.title,
            content: input.content,
            folder: input.folder,
            source: input.source,
            color: input.color,
            pinned: input.pinned,
            archived: input.archived,
            priority: input.priority,
            reminder_time: input.reminder_time,
            res_id: input.res_id,
        },
    )
    .await?;

    Ok(model.into())
}

#[tauri::command]
pub async fn note_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的笔记".to_string()));
    }

    Ok(crate::db::delete_notes(&state.db, &ids).await? as u32)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteSyncResult {
    pub uploaded: u32,
    pub downloaded: u32,
    pub failed: u32,
}

/// 远端拉取基线时间在 settings 表中的键。
const NOTES_REMOTE_TIME_KEY: &str = "notes.remote_time";
/// 每次拉取的条数，与服务端约定一致。
const NOTES_PULL_LIMIT: u32 = 50;

/// 把服务端记录转换为本地落库结构。
fn remote_note(dto: &api::SyncNoteDto) -> crate::db::RemoteNote {
    crate::db::RemoteNote {
        nas_id: dto.nas_id,
        client: if dto.client > 0 {
            dto.client as i32
        } else {
            crate::platform::client_type()
        },
        types: if dto.types > 0 { dto.types as i32 } else { 1 },
        title: dto.title.clone(),
        content: dto.content.clone().unwrap_or_default(),
        folder: dto.folder.clone().unwrap_or_default(),
        source: dto.source.clone().unwrap_or_default(),
        color: dto.color as i32,
        date_created: dto.date_created,
        date_modified: dto.date_modified,
        reminder_time: dto.reminder_time,
        pinned: dto.pinned,
        archived: dto.archived,
        priority: dto.priority as i32,
        res_id: dto.res_id.clone().unwrap_or_default(),
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

/// 手动同步便签：先上传待同步记录，再按基线时间增量拉取。
#[tauri::command]
pub async fn note_sync(state: tauri::State<'_, AppState>) -> AppResult<NoteSyncResult> {
    let info = require_terminal(state.inner())?;

    let mut uploaded = 0u32;
    let mut downloaded = 0u32;
    let mut failed = 0u32;

    for note in crate::db::list_notes_todo(&state.db).await? {
        let payload = api::NotePushDto {
            nas_id: note.nas_id,
            row_delete: note.row_delete,
            modify_time: note.modify_time,
            sync_time: note.sync_time,
            sync_result: note.sync_result,
            row_status: note.row_status,
            create_time: note.create_time,
            update_time: note.update_time,
            client: note.client,
            types: note.types,
            title: note.title.clone(),
            content: note.content.clone().unwrap_or_default(),
            folder: note.folder.clone(),
            source: note.source.clone().unwrap_or_default(),
            color: note.color,
            date_created: note.date_created,
            date_modified: note.date_modified,
            reminder_time: note.reminder_time,
            pinned: note.pinned,
            archived: note.archived,
            priority: note.priority,
            res_id: note.res_id.clone(),
        };

        match api::note_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::note_result::NOT_FOUND {
                    crate::db::mark_note_sync_failure(
                        &state.db,
                        note.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::note_result::REJECTED {
                    crate::db::apply_remote_note(&state.db, &remote_note(&result), true).await?;
                    crate::db::mark_note_sync_done(
                        &state.db,
                        note.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                } else {
                    crate::db::mark_note_sync_done(
                        &state.db,
                        note.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                }

                uploaded += 1;
            }
            Err(e) => {
                crate::db::mark_note_sync_failure(&state.db, note.id, &e.to_string()).await?;
                logger::warn("便签", format!("上传便签 {} 失败：{e}", note.id));
                failed += 1;
            }
        }
    }

    let mut remote_time = crate::db::get_setting(&state.db, NOTES_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    loop {
        let page = api::note_pull(&state.http, &info, remote_time, 1, NOTES_PULL_LIMIT).await?;
        let count = page.items.len();
        if count == 0 {
            break;
        }

        for item in &page.items {
            if item.sync_time > remote_time {
                remote_time = item.sync_time;
            }
            if crate::db::apply_remote_note(&state.db, &remote_note(item), false).await? {
                downloaded += 1;
            }
        }

        crate::db::set_setting(&state.db, NOTES_REMOTE_TIME_KEY, &remote_time.to_string()).await?;

        if count < NOTES_PULL_LIMIT as usize {
            break;
        }
    }

    Ok(NoteSyncResult {
        uploaded,
        downloaded,
        failed,
    })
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

// =================== GTD ===================

fn default_gtd_handle() -> i32 {
    1
}

fn default_gtd_priority() -> i32 {
    3
}

fn default_gtd_remind() -> i32 {
    1
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GtdTaskItem {
    pub id: String,
    pub nas_id: String,
    pub cat_id: String,
    pub title: String,
    pub remark: Option<String>,
    pub priority: i32,
    pub remind: i32,
    pub cron: Option<String>,
    pub notice: i32,
    pub last_time: i64,
    pub next_time: i64,
    pub handle: i32,
    pub source: Option<String>,
    pub sync_handle: i32,
    pub sync_result: i32,
    pub sync_message: String,
    pub row_delete: i32,
    pub row_status: i32,
    pub update_time: i64,
    pub create_time: i64,
}

impl From<crate::db::gtd_header::Model> for GtdTaskItem {
    fn from(model: crate::db::gtd_header::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            cat_id: model.cat_id.to_string(),
            title: model.title,
            remark: model.remark,
            priority: model.priority,
            remind: model.remind,
            cron: model.cron,
            notice: model.notice,
            last_time: model.last_time,
            next_time: model.next_time,
            handle: model.handle,
            source: model.source,
            sync_handle: model.sync_handle,
            sync_result: model.sync_result,
            sync_message: model.sync_message,
            row_delete: model.row_delete,
            row_status: model.row_status,
            update_time: model.update_time,
            create_time: model.create_time,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GtdTaskInput {
    pub id: Option<String>,
    pub title: String,
    #[serde(default)]
    pub remark: Option<String>,
    #[serde(default = "default_gtd_priority")]
    pub priority: i32,
    #[serde(default = "default_gtd_remind")]
    pub remind: i32,
    #[serde(default)]
    pub notice: i32,
    #[serde(default)]
    pub cron: Option<String>,
    #[serde(default)]
    pub last_time: i64,
    #[serde(default)]
    pub next_time: i64,
    #[serde(default = "default_gtd_handle")]
    pub handle: i32,
}

/// 待办任务列表，handle 为空时返回全部。
#[tauri::command]
pub async fn gtd_task_list(
    state: tauri::State<'_, AppState>,
    handle: Option<i32>,
) -> AppResult<Vec<GtdTaskItem>> {
    let rows = crate::db::list_gtd_headers(&state.db, handle).await?;
    Ok(rows.into_iter().map(GtdTaskItem::from).collect())
}

/// 新增或更新待办任务，返回保存后的完整记录。
#[tauri::command]
pub async fn gtd_task_save(
    state: tauri::State<'_, AppState>,
    input: GtdTaskInput,
) -> AppResult<GtdTaskItem> {
    let id = match input.id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_id(value)?),
        _ => None,
    };

    let model = crate::db::save_gtd_header(
        &state.db,
        crate::db::GtdHeaderInput {
            id,
            title: input.title,
            remark: input.remark,
            priority: input.priority,
            remind: input.remind,
            notice: input.notice,
            cron: input.cron,
            last_time: input.last_time,
            next_time: input.next_time,
            handle: input.handle,
        },
    )
    .await?;

    Ok(model.into())
}

#[tauri::command]
pub async fn gtd_task_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的任务".to_string()));
    }

    Ok(crate::db::delete_gtd_headers(&state.db, &ids).await? as u32)
}

/// 切换任务状态，返回更新后的记录。
#[tauri::command]
pub async fn gtd_task_toggle(
    state: tauri::State<'_, AppState>,
    id: String,
) -> AppResult<GtdTaskItem> {
    Ok(crate::db::toggle_gtd_handle(&state.db, parse_id(&id)?)
        .await?
        .into())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GtdTaskSyncResult {
    pub uploaded: u32,
    pub downloaded: u32,
    pub failed: u32,
}

/// 待办远端拉取基线时间在 settings 表中的键。
const GTD_REMOTE_TIME_KEY: &str = "gtd.remote_time";
/// 每次拉取的条数，与服务端约定一致。
const GTD_PULL_LIMIT: u32 = 50;

/// 把服务端记录转换为本地落库结构。
fn remote_gtd(dto: &api::SyncGtdDto) -> crate::db::RemoteGtd {
    crate::db::RemoteGtd {
        nas_id: dto.nas_id,
        cat_id: dto.cat_id,
        title: dto.title.clone(),
        remark: dto.remark.clone(),
        priority: dto.priority as i32,
        remind: dto.remind as i32,
        cron: dto.cron.clone(),
        notice: dto.notice as i32,
        last_time: dto.last_time,
        next_time: dto.next_time,
        handle: dto.handle as i32,
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

/// 手动同步待办：先上传待同步记录，再按基线时间增量拉取。
#[tauri::command]
pub async fn gtd_task_sync(state: tauri::State<'_, AppState>) -> AppResult<GtdTaskSyncResult> {
    let info = require_terminal(state.inner())?;

    let mut uploaded = 0u32;
    let mut downloaded = 0u32;
    let mut failed = 0u32;

    for item in crate::db::list_gtd_todo(&state.db).await? {
        let payload = api::GtdPushDto {
            id: item.nas_id,
            nas_id: item.nas_id,
            row_delete: item.row_delete,
            modify_time: item.modify_time,
            sync_time: item.sync_time,
            sync_result: item.sync_result,
            row_status: item.row_status,
            create_time: item.create_time,
            update_time: item.update_time,
            cat_id: item.cat_id,
            title: item.title.clone(),
            remark: item.remark.clone(),
            priority: item.priority,
            remind: item.remind,
            cron: item.cron.clone(),
            notice: item.notice,
            last_time: item.last_time,
            next_time: item.next_time,
            handle: item.handle,
            source: item.source.clone(),
        };

        match api::gtd_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::gtd_result::NOT_FOUND {
                    crate::db::mark_gtd_sync_failure(
                        &state.db,
                        item.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::gtd_result::REJECTED {
                    crate::db::apply_remote_gtd(&state.db, &remote_gtd(&result), true).await?;
                    crate::db::mark_gtd_sync_done(
                        &state.db,
                        item.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                } else {
                    crate::db::mark_gtd_sync_done(
                        &state.db,
                        item.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                }

                uploaded += 1;
            }
            Err(e) => {
                crate::db::mark_gtd_sync_failure(&state.db, item.id, &e.to_string()).await?;
                logger::warn("待办", format!("上传待办 {} 失败：{e}", item.id));
                failed += 1;
            }
        }
    }

    let mut remote_time = crate::db::get_setting(&state.db, GTD_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    loop {
        let page = api::gtd_pull(&state.http, &info, remote_time, 1, GTD_PULL_LIMIT).await?;
        let count = page.items.len();
        if count == 0 {
            break;
        }

        for item in &page.items {
            if item.sync_time > remote_time {
                remote_time = item.sync_time;
            }
            if crate::db::apply_remote_gtd(&state.db, &remote_gtd(item), false).await? {
                downloaded += 1;
            }
        }

        crate::db::set_setting(&state.db, GTD_REMOTE_TIME_KEY, &remote_time.to_string()).await?;

        if count < GTD_PULL_LIMIT as usize {
            break;
        }
    }

    Ok(GtdTaskSyncResult {
        uploaded,
        downloaded,
        failed,
    })
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GtdDetailItem {
    pub id: String,
    pub header_id: String,
    pub time: i64,
    pub title: Option<String>,
    pub remark: Option<String>,
    pub priority: i32,
    pub remind: i32,
    pub notice: i32,
    pub handle: i32,
    pub update_time: i64,
    pub create_time: i64,
}

impl From<crate::db::gtd_detail::Model> for GtdDetailItem {
    fn from(model: crate::db::gtd_detail::Model) -> Self {
        Self {
            id: model.id.to_string(),
            header_id: model.header_id.to_string(),
            time: model.time,
            title: model.title,
            remark: model.remark,
            priority: model.priority,
            remind: model.remind,
            notice: model.notice,
            handle: model.handle,
            update_time: model.update_time,
            create_time: model.create_time,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GtdDetailInput {
    pub id: Option<String>,
    pub header_id: String,
    #[serde(default)]
    pub time: i64,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub remark: Option<String>,
    #[serde(default = "default_gtd_priority")]
    pub priority: i32,
    #[serde(default = "default_gtd_remind")]
    pub remind: i32,
    #[serde(default)]
    pub notice: i32,
    #[serde(default = "default_gtd_handle")]
    pub handle: i32,
}

#[tauri::command]
pub async fn gtd_detail_list(
    state: tauri::State<'_, AppState>,
    header_id: String,
) -> AppResult<Vec<GtdDetailItem>> {
    let rows = crate::db::list_gtd_details(&state.db, parse_id(&header_id)?).await?;
    Ok(rows.into_iter().map(GtdDetailItem::from).collect())
}

#[tauri::command]
pub async fn gtd_detail_save(
    state: tauri::State<'_, AppState>,
    input: GtdDetailInput,
) -> AppResult<GtdDetailItem> {
    let id = match input.id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_id(value)?),
        _ => None,
    };

    let model = crate::db::save_gtd_detail(
        &state.db,
        crate::db::GtdDetailInput {
            id,
            header_id: parse_id(&input.header_id)?,
            time: input.time,
            title: input.title,
            remark: input.remark,
            priority: input.priority,
            remind: input.remind,
            notice: input.notice,
            handle: input.handle,
        },
    )
    .await?;

    Ok(model.into())
}

#[tauri::command]
pub async fn gtd_detail_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的子任务".to_string()));
    }

    Ok(crate::db::delete_gtd_details(&state.db, &ids).await? as u32)
}

/// 读取开机自启状态。
#[tauri::command]
pub fn autostart_get(app: AppHandle) -> AppResult<bool> {
    app.autolaunch()
        .is_enabled()
        .map_err(|e| AppError::Api(e.to_string()))
}

/// 设置开机自启。
#[tauri::command]
pub fn autostart_set(app: AppHandle, enabled: bool) -> AppResult<()> {
    let manager = app.autolaunch();
    let result = if enabled {
        manager.enable()
    } else {
        manager.disable()
    };

    result.map_err(|e| AppError::Api(e.to_string()))
}

/// 校验浏览器地址，仅允许 http/https，缺少协议时补 https。
fn browser_url(input: &str) -> AppResult<tauri::Url> {
    let text = input.trim();
    if text.is_empty() {
        return Err(AppError::Api("请输入网址".to_string()));
    }

    let text = if text.contains("://") {
        text.to_string()
    } else {
        format!("https://{text}")
    };

    let url = tauri::Url::parse(&text).map_err(|e| AppError::Api(format!("无效的网址: {e}")))?;
    match url.scheme() {
        "http" | "https" => Ok(url),
        _ => Err(AppError::Api("仅支持 http/https 网址".to_string())),
    }
}

/// 在内嵌浏览窗口中打开网址，已有窗口时复用。
#[tauri::command]
pub fn browser_open(app: AppHandle, url: String) -> AppResult<()> {
    let url = browser_url(&url)?;

    if let Some(window) = app.get_webview_window("browser") {
        window
            .navigate(url)
            .map_err(|e| AppError::Api(e.to_string()))?;
        let _ = window.show();
        let _ = window.set_focus();

        return Ok(());
    }

    tauri::WebviewWindowBuilder::new(&app, "browser", tauri::WebviewUrl::External(url))
        .title("浏览器")
        .inner_size(1100.0, 760.0)
        .build()
        .map_err(|e| AppError::Api(e.to_string()))?;

    Ok(())
}

#[cfg(test)]
mod browser_tests {
    use super::browser_url;

    #[test]
    fn normalizes_browser_urls() {
        assert_eq!(
            browser_url("example.com").unwrap().as_str(),
            "https://example.com/"
        );
        assert_eq!(
            browser_url(" http://a.cn/x ").unwrap().as_str(),
            "http://a.cn/x"
        );
        assert!(browser_url("").is_err());
        assert!(browser_url("   ").is_err());
        assert!(browser_url("ftp://a.cn").is_err());
        assert!(browser_url("file:///C:/a.txt").is_err());
    }
}
