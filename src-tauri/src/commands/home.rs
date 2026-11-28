use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder, QuerySelect};
use serde::{Deserialize, Serialize};

use crate::error::AppResult;
use crate::state::AppState;

// =================== Local Search ===================

/// 首页搜索页的本地结果项。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalSearchItem {
    pub id: String,
    pub folder_id: String,
    pub dir_id: String,
    pub name: String,
    pub path: String,
    pub kind: i32,
    pub file_type: i32,
    pub size: i64,
    pub modify_time: i64,
}

/// 按文件名模糊查询本地同步资源库，对齐旧客户端的 nas_res_file LIKE 搜索。
#[tauri::command]
pub async fn local_search(
    state: tauri::State<'_, AppState>,
    keyword: String,
    limit: Option<u64>,
    kind: Option<i32>,
) -> AppResult<Vec<LocalSearchItem>> {
    let keyword = keyword.trim();
    if keyword.is_empty() {
        return Ok(Vec::new());
    }
    let pattern = format!("%{keyword}%");
    let mut query = crate::db::nas_res_file::Entity::find()
        .filter(crate::db::nas_res_file::Column::Name.like(&pattern))
        .filter(crate::db::nas_res_file::Column::RowStatus.ne(-1));
    if let Some(kind) = kind.filter(|value| *value > 0) {
        query = query.filter(crate::db::nas_res_file::Column::Kind.eq(kind));
    }
    let rows = query
        .order_by_desc(crate::db::nas_res_file::Column::ModifyTime)
        .limit(limit.unwrap_or(50).clamp(1, 200))
        .all(&state.db)
        .await?;

    Ok(rows
        .into_iter()
        .map(|row| LocalSearchItem {
            id: row.id.to_string(),
            folder_id: row.folder_id.to_string(),
            dir_id: row.dir_id.to_string(),
            name: row.name,
            path: row.path,
            kind: row.kind,
            file_type: row.file_type,
            size: row.size,
            modify_time: row.modify_time,
        })
        .collect())
}

// =================== Access History ===================

/// 首页「最近看过」条目，编号以字符串返回避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessHistoryItem {
    pub id: String,
    pub res_type: i32,
    pub res_id: String,
    pub kind: i32,
    pub name: String,
    pub path: String,
    pub real_path: String,
    pub create_time: i64,
}

impl From<crate::db::nas_access_history::Model> for AccessHistoryItem {
    fn from(model: crate::db::nas_access_history::Model) -> Self {
        Self {
            id: model.id.to_string(),
            res_type: model.res_type,
            res_id: model.res_id,
            kind: model.kind,
            name: model.name,
            path: model.path,
            real_path: model.real_path,
            create_time: model.create_time,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccessHistoryInput {
    pub res_type: i32,
    #[serde(default)]
    pub res_id: String,
    #[serde(default)]
    pub kind: i32,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub path: String,
    #[serde(default)]
    pub real_path: String,
}

#[tauri::command]
pub async fn access_history_add(
    state: tauri::State<'_, AppState>,
    input: AccessHistoryInput,
) -> AppResult<()> {
    crate::db::add_access_history(
        &state.db,
        crate::db::AccessHistoryInput {
            res_type: input.res_type,
            res_id: input.res_id,
            kind: input.kind,
            name: input.name,
            path: input.path,
            real_path: input.real_path,
        },
    )
    .await?;
    Ok(())
}

#[tauri::command]
pub async fn access_history_list(
    state: tauri::State<'_, AppState>,
    limit: Option<u64>,
) -> AppResult<Vec<AccessHistoryItem>> {
    let items = crate::db::list_access_history(&state.db, limit.unwrap_or(30).clamp(1, 200)).await?;
    Ok(items.into_iter().map(AccessHistoryItem::from).collect())
}

#[tauri::command]
pub async fn access_history_clear(state: tauri::State<'_, AppState>) -> AppResult<()> {
    crate::db::clear_access_history(&state.db).await?;
    Ok(())
}

// =================== Search History ===================

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHistoryItem {
    pub id: String,
    pub keyword: String,
    pub create_time: i64,
}

impl From<crate::db::nas_search_history::Model> for SearchHistoryItem {
    fn from(model: crate::db::nas_search_history::Model) -> Self {
        Self {
            id: model.id.to_string(),
            keyword: model.keyword,
            create_time: model.create_time,
        }
    }
}

#[tauri::command]
pub async fn search_history_add(
    state: tauri::State<'_, AppState>,
    keyword: String,
) -> AppResult<()> {
    crate::db::add_search_history(&state.db, &keyword).await?;
    Ok(())
}

#[tauri::command]
pub async fn search_history_list(
    state: tauri::State<'_, AppState>,
    limit: Option<u64>,
) -> AppResult<Vec<SearchHistoryItem>> {
    let items = crate::db::list_search_history(&state.db, limit.unwrap_or(20).clamp(1, 100)).await?;
    Ok(items.into_iter().map(SearchHistoryItem::from).collect())
}

#[tauri::command]
pub async fn search_history_clear(state: tauri::State<'_, AppState>) -> AppResult<()> {
    crate::db::clear_search_history(&state.db).await?;
    Ok(())
}
