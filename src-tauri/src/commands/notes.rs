use crate::api;
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::state::AppState;
use crate::sync::model::row_delete;
use serde::{Deserialize, Serialize};

use super::{parse_id, parse_ids, require_terminal};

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

impl From<crate::db::nas_app_notes::Model> for NoteItem {
    fn from(model: crate::db::nas_app_notes::Model) -> Self {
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

/// 远端拉取基线时间在 scm_config 表中的键。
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
        reminder_time: dto.effective_i64("reminderTime", dto.reminder_time),
        pinned: dto.effective_bool("pinned", dto.pinned),
        archived: dto.effective_bool("archived", dto.archived),
        priority: dto.effective_i64("priority", dto.priority) as i32,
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
            id: note.id,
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
            os_params: api::NoteOsParams {
                reminder_time: note.reminder_time.to_string(),
                archived: note.archived.to_string(),
                pinned: note.pinned.to_string(),
                priority: note.priority.to_string(),
            },
        };

        match api::note_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::sync_result::NOT_FOUND {
                    crate::db::mark_note_sync_terminal_failure(
                        &state.db,
                        note.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::REJECTED {
                    crate::db::apply_remote_note(&state.db, &remote_note(&result), true).await?;
                    crate::db::mark_note_sync_done(
                        &state.db,
                        note.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::ACCEPTED {
                    crate::db::mark_note_sync_done(
                        &state.db,
                        note.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                // 未知结果要落库为失败，否则前端看不到原因，日志也永远停在待同步。
                let message = format!("服务端返回未知同步结果 {}", result.sync_result);
                crate::db::mark_note_sync_failure(&state.db, note.id, &message).await?;
                logger::warn("便签", format!("上传便签 {}：{message}", note.id));
                failed += 1;
            }
            Err(e) => {
                crate::db::mark_note_sync_failure(&state.db, note.id, &e.to_string()).await?;
                logger::warn("便签", format!("上传便签 {} 失败：{e}", note.id));
                failed += 1;
            }
        }
    }

    let anchor_time = crate::db::get_setting(&state.db, NOTES_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    // 固定时间锚点分页拉全，全部应用后再推进游标：同一 sync_time 记录超过一页时不会漏拉。
    let mut remote_time = anchor_time;
    let mut page = 1;
    loop {
        let result =
            api::note_pull(&state.http, &info, anchor_time, page, NOTES_PULL_LIMIT).await?;
        let count = result.items.len();

        for item in &result.items {
            if item.sync_time > remote_time {
                remote_time = item.sync_time;
            }
            if crate::db::apply_remote_note(&state.db, &remote_note(item), false).await? {
                downloaded += 1;
            }
        }

        if count < NOTES_PULL_LIMIT as usize {
            break;
        }
        page += 1;
        if page > super::PULL_MAX_PAGES {
            logger::warn("便签", format!("增量拉取超过 {} 页，本次提前结束", super::PULL_MAX_PAGES));
            break;
        }
    }

    if remote_time > anchor_time {
        crate::db::set_setting(&state.db, NOTES_REMOTE_TIME_KEY, &remote_time.to_string()).await?;
    }

    Ok(NoteSyncResult {
        uploaded,
        downloaded,
        failed,
    })
}
