use crate::api::{self, PhotoGroupKind, PhotoSearchFilter};
use crate::error::AppResult;
use crate::state::AppState;

use super::{normalize_name, parse_ids, require_terminal};

/// 拉取照片分组卡片（月份 / 标签 / 自建相册 / 人像）。
#[tauri::command]
pub async fn photo_groups(
    state: tauri::State<'_, AppState>,
    group: PhotoGroupKind,
    page: Option<u32>,
    limit: Option<u32>,
    key: Option<String>,
) -> AppResult<api::PageResult<api::PhotoGroupItem>> {
    let info = require_terminal(state.inner())?;
    api::photo_groups(
        &state.http,
        &info,
        group,
        page.unwrap_or(1).max(1),
        limit.unwrap_or(50).clamp(1, 200),
        key.as_deref().unwrap_or_default(),
    )
    .await
}

/// 拉取分组内图片，后端兼容 id / date / name 两种服务端口径并自动排除私密空间。
#[tauri::command]
pub async fn photo_group_images(
    state: tauri::State<'_, AppState>,
    group: PhotoGroupKind,
    id: String,
    fallback_value: Option<String>,
    page: Option<u32>,
    limit: Option<u32>,
) -> AppResult<api::PageResult<api::PhotoItem>> {
    let info = require_terminal(state.inner())?;
    api::photo_group_images(
        &state.http,
        &info,
        group,
        id.trim(),
        fallback_value.as_deref().unwrap_or_default(),
        page.unwrap_or(1).max(1),
        limit.unwrap_or(30).clamp(1, 100),
    )
    .await
}

/// 全部（公开空间，kind=41）。
#[tauri::command]
pub async fn photo_all_images(
    state: tauri::State<'_, AppState>,
    page: Option<u32>,
    limit: Option<u32>,
    key: Option<String>,
) -> AppResult<api::PageResult<api::PhotoItem>> {
    let info = require_terminal(state.inner())?;
    api::photo_all_images(
        &state.http,
        &info,
        page.unwrap_or(1).max(1),
        limit.unwrap_or(30).clamp(1, 100),
        key.as_deref().unwrap_or_default(),
    )
    .await
}

/// 智能筛选：直接映射 /NasDocImage/Pages 参数。
#[tauri::command]
pub async fn photo_search(
    state: tauri::State<'_, AppState>,
    filter: PhotoSearchFilter,
) -> AppResult<api::PageResult<api::PhotoItem>> {
    let info = require_terminal(state.inner())?;
    api::photo_search(&state.http, &info, &filter).await
}

/// 新建自建相册。
#[tauri::command]
pub async fn photo_album_create(
    state: tauri::State<'_, AppState>,
    namec: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let namec = api::validate_name(&namec)?;
    api::photo_album_create(&state.http, &info, &namec).await
}

/// 自建相册更名。
#[tauri::command]
pub async fn photo_album_rename(
    state: tauri::State<'_, AppState>,
    id: String,
    namec: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let namec = api::validate_name(&namec)?;
    api::photo_album_rename(&state.http, &info, id.trim(), &namec).await
}

/// 删除自建相册（不动原文件）。
#[tauri::command]
pub async fn photo_album_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    parse_ids(&ids)?;
    api::photo_album_delete(&state.http, &info, &ids).await
}

/// 加入相册；namec 为服务端必填字段。
#[tauri::command]
pub async fn photo_album_add(
    state: tauri::State<'_, AppState>,
    header_id: String,
    res_id: String,
    namec: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    parse_ids(&[header_id.clone(), res_id.clone()])?;
    let namec = normalize_name(&namec)?;
    api::photo_album_add(&state.http, &info, header_id.trim(), res_id.trim(), &namec).await
}

/// 移出相册（只删关联，不删原文件），ids 为 detail.id。
#[tauri::command]
pub async fn photo_album_remove(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    parse_ids(&ids)?;
    api::photo_album_remove(&state.http, &info, &ids).await
}

/// 按 res_id 移出相册（只删关联，不删原文件）。
#[tauri::command]
pub async fn photo_album_remove_res(
    state: tauri::State<'_, AppState>,
    header_id: String,
    res_ids: Vec<String>,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    parse_ids(&[header_id.clone()])?;
    parse_ids(&res_ids)?;
    api::photo_album_remove_res(&state.http, &info, header_id.trim(), &res_ids).await
}

/// 查询指定相册的关联明细（用于加入前跳过已存在照片）。
#[tauri::command]
pub async fn photo_album_details(
    state: tauri::State<'_, AppState>,
    header_id: String,
) -> AppResult<Vec<api::PhotoAlbumDetail>> {
    let info = require_terminal(state.inner())?;
    parse_ids(&[header_id.clone()])?;
    api::photo_album_details(&state.http, &info, header_id.trim()).await
}

/// 人像分组重命名。
#[tauri::command]
pub async fn photo_face_group_rename(
    state: tauri::State<'_, AppState>,
    id: String,
    namec: String,
) -> AppResult<()> {
    let info = require_terminal(state.inner())?;
    let namec = api::validate_name(&namec)?;
    api::photo_face_group_rename(&state.http, &info, id.trim(), &namec).await
}

/// 读取文件级 TAG 中来源为自动（source=2）的只读标签，接口不可用时返回空数组。
#[tauri::command]
pub async fn photo_auto_tags(
    state: tauri::State<'_, AppState>,
    res_id: String,
) -> AppResult<Vec<String>> {
    let info = require_terminal(state.inner())?;
    api::photo_auto_tags(&state.http, &info, res_id.trim()).await
}
