use crate::api::{self, FileMetaCapabilities, FileRemark, FileTagRef, ResTag, TaggedFile};
use crate::error::{AppError, AppResult};
use crate::state::AppState;

use super::{normalize_name, parse_ids, require_terminal};

/// 校验文件级标签名（1~32 字，不含路径分隔符）。
fn validate_tag_name(name: &str) -> AppResult<String> {
    let name = normalize_name(name)?;
    if name.chars().count() > 32 {
        return Err(AppError::Api("标签长度不能超过 32 字".to_string()));
    }
    Ok(name)
}

/// 校验文件编号。
fn validate_res_id(res_id: &str) -> AppResult<String> {
    let id = res_id.trim();
    if id.is_empty() {
        return Err(AppError::Api("文件编号不能为空".to_string()));
    }
    Ok(id.to_string())
}

/// 探测服务端文件元数据接口是否就绪。
#[tauri::command]
pub async fn file_meta_capabilities(
    state: tauri::State<'_, AppState>,
) -> AppResult<FileMetaCapabilities> {
    let info = match require_terminal(state.inner()) {
        Ok(info) => info,
        Err(_) => return Ok(FileMetaCapabilities::default()),
    };
    Ok(api::file_meta_capabilities(&state.http, &info).await)
}

/// 标签字典列表（搜索关键字可选）。
#[tauri::command]
pub async fn file_tag_dict(
    state: tauri::State<'_, AppState>,
    key: Option<String>,
) -> AppResult<Vec<ResTag>> {
    let info = require_terminal(state.inner())?;
    api::file_tag_dict(&state.http, &info, key.as_deref().unwrap_or_default()).await
}

/// 新建标签字典。
#[tauri::command]
pub async fn file_tag_create(state: tauri::State<'_, AppState>, namec: String) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let namec = validate_tag_name(&namec)?;
    api::file_tag_create(&state.http, &info, &namec).await
}

/// 标签字典更名。
#[tauri::command]
pub async fn file_tag_rename(
    state: tauri::State<'_, AppState>,
    id: String,
    namec: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    parse_ids(&[id.clone()])?;
    let namec = validate_tag_name(&namec)?;
    api::file_tag_rename(&state.http, &info, id.trim(), &namec).await
}

/// 删除标签字典（服务端同步清理关联行）。
#[tauri::command]
pub async fn file_tag_delete(state: tauri::State<'_, AppState>, ids: Vec<String>) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    parse_ids(&ids)?;
    api::file_tag_delete(&state.http, &info, &ids).await
}

/// 查询单个文件的标签关联。
#[tauri::command]
pub async fn file_tag_list(
    state: tauri::State<'_, AppState>,
    res_id: String,
) -> AppResult<Vec<FileTagRef>> {
    let info = require_terminal(state.inner())?;
    let res_id = validate_res_id(&res_id)?;
    api::file_tag_list(&state.http, &info, &res_id).await
}

/// 按标签查文件；照片库传 `kind = 41`。
#[tauri::command]
pub async fn file_tagged_files(
    state: tauri::State<'_, AppState>,
    tag_id: String,
    kind: Option<i64>,
    page: Option<u32>,
    limit: Option<u32>,
) -> AppResult<api::PageResult<TaggedFile>> {
    let info = require_terminal(state.inner())?;
    parse_ids(&[tag_id.clone()])?;
    api::file_tagged_files(
        &state.http,
        &info,
        tag_id.trim(),
        kind,
        page.unwrap_or(1).max(1),
        limit.unwrap_or(30).clamp(1, 100),
    )
    .await
}

/// 给文件打已有标签（按 tagId）。
#[tauri::command]
pub async fn file_tag_add(
    state: tauri::State<'_, AppState>,
    res_id: String,
    tag_id: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let res_id = validate_res_id(&res_id)?;
    parse_ids(&[tag_id.clone()])?;
    api::file_tag_add(&state.http, &info, &res_id, tag_id.trim()).await
}

/// 给文件打标签并按需新建字典（按 namec）。
#[tauri::command]
pub async fn file_tag_add_by_name(
    state: tauri::State<'_, AppState>,
    res_id: String,
    namec: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let res_id = validate_res_id(&res_id)?;
    let namec = validate_tag_name(&namec)?;
    api::file_tag_add_by_name(&state.http, &info, &res_id, &namec).await
}

/// 移除文件标签关联（只解除关联，不删原文件、不删字典标签）。
#[tauri::command]
pub async fn file_tag_remove(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    parse_ids(&ids)?;
    api::file_tag_remove(&state.http, &info, &ids).await
}

/// 查询文件备注。
#[tauri::command]
pub async fn file_remark_get(
    state: tauri::State<'_, AppState>,
    res_id: String,
) -> AppResult<FileRemark> {
    let info = require_terminal(state.inner())?;
    let res_id = validate_res_id(&res_id)?;
    api::file_remark_get(&state.http, &info, &res_id).await
}

/// 保存文件备注（空串表示清空，上限 1000 字）。
#[tauri::command]
pub async fn file_remark_set(
    state: tauri::State<'_, AppState>,
    res_id: String,
    remark: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let res_id = validate_res_id(&res_id)?;
    if remark.chars().count() > 1000 {
        return Err(AppError::Api("备注长度不能超过 1000 字".to_string()));
    }
    api::file_remark_set(&state.http, &info, &res_id, &remark).await
}
