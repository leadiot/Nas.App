use crate::api;
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::state::AppState;
use crate::sync::model::row_delete;
use serde::{Deserialize, Serialize};

use super::{parse_id, parse_ids, require_terminal};

/// 便签目录编号：0/空/null 表示未分类，其余按服务端雪花 ID 解析。
fn parse_cat_id(value: &serde_json::Value) -> AppResult<i64> {
    match value {
        serde_json::Value::Null => Ok(0),
        serde_json::Value::Number(n) => n.as_i64().ok_or_else(|| {
            AppError::Api("目录编号无效".to_string())
        }),
        serde_json::Value::String(s) => {
            let text = s.trim();
            if text.is_empty() || text == "0" {
                Ok(0)
            } else {
                text.parse::<i64>()
                    .map_err(|_| AppError::Api("目录编号无效".to_string()))
            }
        }
        _ => Err(AppError::Api("目录编号无效".to_string())),
    }
}

// =================== Notes ===================

/// 便签视图对象，id / nasId 以字符串返回，避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteItem {
    pub id: String,
    pub nas_id: String,
    /// 来源系统真实 ID（IPC 字段 sourceId），用于恢复时更新指定系统记录。
    pub source_id: String,
    pub client: i32,
    pub types: i32,
    pub title: String,
    pub content: String,
    pub preview: String,
    pub folder: String,
    /// 目录编号以字符串返回，避免 19 位雪花 ID 在前端精度丢失。
    pub cat_id: String,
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
            source_id: model.source_id,
            client: model.client,
            types: model.types,
            title: model.title,
            content: model.content.unwrap_or_default(),
            preview: model.preview,
            folder: model.folder,
            cat_id: model.cat_id.to_string(),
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
    /// 内容类型：1 纯文本 / 2 HTML / 3 Markdown，缺省按纯文本处理。
    #[serde(default)]
    pub types: i32,
    pub title: String,
    pub content: String,
    #[serde(default)]
    pub folder: Option<String>,
    /// 目录编号兼容数字与字符串（前端以字符串承载雪花 ID）。
    #[serde(default)]
    pub cat_id: serde_json::Value,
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
    pub source_id: Option<String>,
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
            types: input.types,
            title: input.title,
            content: input.content,
            folder: input.folder,
            cat_id: parse_cat_id(&input.cat_id)?,
            source: input.source,
            color: input.color,
            pinned: input.pinned,
            archived: input.archived,
            priority: input.priority,
            reminder_time: input.reminder_time,
            source_id: input.source_id,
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
pub struct NoteCatItem {
    pub id: String,
    pub nas_id: String,
    pub name: String,
    pub color: String,
    pub od: i32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteCatInput {
    pub id: Option<String>,
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub od: i32,
}

#[tauri::command]
pub async fn note_cat_list(state: tauri::State<'_, AppState>) -> AppResult<Vec<NoteCatItem>> {
    let rows = crate::db::list_note_cats(&state.db).await?;
    Ok(rows
        .into_iter()
        .map(|m| NoteCatItem {
            id: m.id.to_string(),
            nas_id: m.nas_id.to_string(),
            name: m.name,
            color: m.color,
            od: m.od,
        })
        .collect())
}

/// 按服务端编号把目录同步结果转换为前端视图对象。
fn cat_item_from_model(model: crate::db::nas_app_notes_cat::Model) -> NoteCatItem {
    NoteCatItem {
        id: model.id.to_string(),
        nas_id: model.nas_id.to_string(),
        name: model.name,
        color: model.color,
        od: model.od,
    }
}

/// 目录变更统一在线直连服务端：先 Push 获取服务端 nas_id，再按返回结果落本地。
/// 非联网状态下直接失败，绝不在本地产生无 nas_id 的目录。
#[tauri::command]
pub async fn note_cat_save(
    state: tauri::State<'_, AppState>,
    input: NoteCatInput,
) -> AppResult<NoteCatItem> {
    let info = require_terminal(state.inner())?;
    let id = match input.id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_id(value)?),
        _ => None,
    };
    let local = match id {
        Some(id) => crate::db::get_note_cat(&state.db, id).await?,
        None => None,
    };
    if crate::db::find_active_cat_by_name(&state.db, &input.name, id)
        .await?
        .is_some()
    {
        return Err(AppError::Api("目录名称已存在".to_string()));
    }
    let time = crate::db::now_millis();
    let payload = api::NoteCatPushDto {
        id: local.as_ref().map(|m| m.id).unwrap_or(0),
        nas_id: local.as_ref().map(|m| m.nas_id).unwrap_or(0),
        row_delete: row_delete::NO,
        modify_time: local.as_ref().map(|m| m.modify_time).unwrap_or(time),
        sync_time: local.as_ref().map(|m| m.sync_time).unwrap_or(0),
        sync_result: 0,
        row_status: 1,
        create_time: local.as_ref().map(|m| m.create_time).unwrap_or(time),
        update_time: time,
        name: input.name,
        color: input.color,
        od: input.od,
        terminal_id: info.terminal_id,
    };
    let result = api::note_cat_push(&state.http, &info, &payload)
        .await
        .map_err(|e| AppError::Api(format!("目录操作需要联网：{e}")))?;
    if result.sync_result as i32 == api::sync_result::REJECTED {
        return Err(AppError::Api("服务端目录较新，请先同步后再修改".to_string()));
    }
    if result.sync_result as i32 != api::sync_result::ACCEPTED {
        return Err(AppError::Api(format!(
            "服务端返回未知同步结果 {}",
            result.sync_result
        )));
    }
    crate::db::apply_remote_note_cat(&state.db, &remote_cat(&result), true).await?;
    let model = crate::db::get_note_cat_by_nas_id(&state.db, result.nas_id)
        .await?
        .ok_or_else(|| AppError::Api("目录保存后未找到本地记录".to_string()))?;
    Ok(cat_item_from_model(model))
}

/// 删除目录同样在线提交标记删除，并级联把名下便签 cat_id 归零、标记待同步。
#[tauri::command]
pub async fn note_cat_delete(
    state: tauri::State<'_, AppState>,
    id: String,
) -> AppResult<u32> {
    let info = require_terminal(state.inner())?;
    let existing = crate::db::get_note_cat(&state.db, parse_id(&id)?)
        .await?
        .ok_or_else(|| AppError::Api("目录不存在".to_string()))?;
    let time = crate::db::now_millis();
    let payload = api::NoteCatPushDto {
        id: existing.id,
        nas_id: existing.nas_id,
        row_delete: row_delete::YES,
        modify_time: time,
        sync_time: existing.sync_time,
        sync_result: 0,
        row_status: 1,
        create_time: existing.create_time,
        update_time: time,
        name: existing.name,
        color: existing.color,
        od: existing.od,
        terminal_id: info.terminal_id,
    };
    let result = api::note_cat_push(&state.http, &info, &payload)
        .await
        .map_err(|e| AppError::Api(format!("目录操作需要联网：{e}")))?;
    if result.sync_result as i32 != api::sync_result::ACCEPTED {
        return Err(AppError::Api("服务端未接受目录删除，请先同步后再试".to_string()));
    }
    Ok(crate::db::apply_remote_note_cat(&state.db, &remote_cat(&result), true)
        .await? as u32)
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
const NOTES_CAT_REMOTE_TIME_KEY: &str = "notes.cat.remote_time";
/// 每次拉取的条数，与服务端约定一致。
const NOTES_PULL_LIMIT: u32 = 50;

/// 服务端默认分类 ID（ScmEnv.DEFAULT_ID），客户端以 0 表示未分类。
const SCM_DEFAULT_ID: i64 = 1000000000000000001;

fn normalize_remote_cat_id(value: i64) -> i64 {
    if value == SCM_DEFAULT_ID || value <= 0 {
        0
    } else {
        value
    }
}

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
        cat_id: normalize_remote_cat_id(dto.cat_id),
        source: crate::api::app_source::normalize(Some(
            &dto.effective_top_text(dto.source.as_deref(), "source"),
        )),
        color: dto.color as i32,
        date_created: dto.date_created,
        date_modified: dto.date_modified,
        reminder_time: dto.effective_i64("reminderTime", dto.reminder_time),
        pinned: dto.effective_bool("pinned", dto.pinned),
        archived: dto.effective_bool("archived", dto.archived),
        priority: dto.effective_i64("priority", dto.priority) as i32,
        source_id: dto.effective_top_text(dto.source_id.as_deref(), "sourceId"),
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

/// 把服务端目录转换为本地落库结构。
fn remote_cat(dto: &api::SyncNoteCatDto) -> crate::db::RemoteNoteCat {
    crate::db::RemoteNoteCat {
        nas_id: dto.nas_id,
        name: dto.name.clone(),
        color: dto.color.clone().unwrap_or_default(),
        od: dto.od as i32,
        row_delete: if dto.row_delete == row_delete::YES as i64 {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

/// 手动同步目录与便签：先上传待同步目录与便签，再按基线时间增量拉取。
#[tauri::command]
pub async fn note_sync(state: tauri::State<'_, AppState>) -> AppResult<NoteSyncResult> {
    let info = require_terminal(state.inner())?;

    let mut uploaded = 0u32;
    let mut downloaded = 0u32;
    let mut failed = 0u32;

    // 目录变更统一在 note_cat_save / note_cat_delete 中在线直连服务端，
    // 因此这里只需上传待同步便签，再增量拉取服务端目录与便签。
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
            cat_id: note.cat_id,
            source: api::app_source::normalize(note.source.as_deref()),
            source_id: note.source_id.clone(),
            pinned: note.pinned,
            os_params: api::note_os_params(&note),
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

    let app = state.inner();
    let info = &info;

    // 先拉取目录，再拉取便签，便于列表即时解析目录颜色。
    let cat_anchor = crate::db::get_setting(&state.db, NOTES_CAT_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);
    let (cat_time, cat_pulled) = super::pull_all(
        cat_anchor,
        NOTES_PULL_LIMIT,
        |page| api::note_cat_pull(&app.http, info, cat_anchor, page, NOTES_PULL_LIMIT),
        |item: api::SyncNoteCatDto| async move {
            crate::db::apply_remote_note_cat(&app.db, &remote_cat(&item), false)
                .await
                .map_err(Into::into)
        },
        |item: &api::SyncNoteCatDto| item.sync_time,
        "便签目录",
    )
    .await?;
    downloaded += cat_pulled;
    if cat_time > cat_anchor {
        crate::db::set_setting(&state.db, NOTES_CAT_REMOTE_TIME_KEY, &cat_time.to_string())
            .await?;
    }

    let anchor_time = crate::db::get_setting(&state.db, NOTES_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    // 固定时间锚点分页拉全，全部应用后再推进游标：同一 sync_time 记录超过一页时不会漏拉。
    let (remote_time, pulled) = super::pull_all(
        anchor_time,
        NOTES_PULL_LIMIT,
        |page| api::note_pull(&app.http, info, anchor_time, page, NOTES_PULL_LIMIT),
        |item: api::SyncNoteDto| async move {
            crate::db::apply_remote_note(&app.db, &remote_note(&item), false)
                .await
                .map_err(Into::into)
        },
        |item: &api::SyncNoteDto| item.sync_time,
        "便签",
    )
    .await?;
    downloaded += pulled;

    if remote_time > anchor_time {
        crate::db::set_setting(&state.db, NOTES_REMOTE_TIME_KEY, &remote_time.to_string()).await?;
    }

    Ok(NoteSyncResult {
        uploaded,
        downloaded,
        failed,
    })
}
