use crate::api;
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::state::AppState;
use crate::sync::model::row_delete;
use serde::{Deserialize, Serialize};

use super::{parse_id, parse_ids, require_terminal};

// =================== GTD ===================

fn default_gtd_handle() -> i32 {
    1
}

fn default_gtd_criticality() -> i32 {
    3
}

fn default_gtd_priority() -> i32 {
    2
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
    pub criticality: i32,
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
    pub modify_time: i64,
    pub update_time: i64,
    pub create_time: i64,
}

impl From<crate::db::nas_gtd_header::Model> for GtdTaskItem {
    fn from(model: crate::db::nas_gtd_header::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            cat_id: model.cat_id.to_string(),
            title: model.title,
            remark: model.remark,
            criticality: model.criticality,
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
            modify_time: model.modify_time,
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
    #[serde(default = "default_gtd_criticality")]
    pub criticality: i32,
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
            criticality: input.criticality,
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

/// 待办远端拉取基线时间在 scm_config 表中的键。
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
        criticality: dto.criticality as i32,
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
            criticality: item.criticality,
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
                if result.sync_result as i32 == api::sync_result::NOT_FOUND {
                    crate::db::mark_gtd_sync_failure(
                        &state.db,
                        item.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::REJECTED {
                    crate::db::apply_remote_gtd(&state.db, &remote_gtd(&result), true).await?;
                    crate::db::mark_gtd_sync_done(
                        &state.db,
                        item.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::ACCEPTED {
                    crate::db::mark_gtd_sync_done(
                        &state.db,
                        item.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                // 未知结果不能当成功处理，否则本地会被误标为已同步。
                let message = format!("服务端返回未知同步结果 {}", result.sync_result);
                crate::db::mark_gtd_sync_failure(&state.db, item.id, &message).await?;
                logger::warn("待办", format!("上传待办 {}：{message}", item.id));
                failed += 1;
            }
            Err(e) => {
                crate::db::mark_gtd_sync_failure(&state.db, item.id, &e.to_string()).await?;
                logger::warn("待办", format!("上传待办 {} 失败：{e}", item.id));
                failed += 1;
            }
        }
    }

    let anchor_time = crate::db::get_setting(&state.db, GTD_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    // 固定时间锚点分页拉全，全部应用后再推进游标：同一 sync_time 记录超过一页时不会漏拉。
    let mut remote_time = anchor_time;
    let mut page = 1;
    loop {
        let result = api::gtd_pull(&state.http, &info, anchor_time, page, GTD_PULL_LIMIT).await?;
        let count = result.items.len();

        for item in &result.items {
            if item.sync_time > remote_time {
                remote_time = item.sync_time;
            }
            if crate::db::apply_remote_gtd(&state.db, &remote_gtd(item), false).await? {
                downloaded += 1;
            }
        }

        if count < GTD_PULL_LIMIT as usize {
            break;
        }
        page += 1;
        if page > super::PULL_MAX_PAGES {
            logger::warn("待办", format!("增量拉取超过 {} 页，本次提前结束", super::PULL_MAX_PAGES));
            break;
        }
    }

    if remote_time > anchor_time {
        crate::db::set_setting(&state.db, GTD_REMOTE_TIME_KEY, &remote_time.to_string()).await?;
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

impl From<crate::db::nas_gtd_detail::Model> for GtdDetailItem {
    fn from(model: crate::db::nas_gtd_detail::Model) -> Self {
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
    #[serde(default = "default_gtd_criticality")]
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
