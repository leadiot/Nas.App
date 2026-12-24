use crate::api;
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::state::AppState;
use crate::sync::model::{boolean, row_delete};
use serde::{Deserialize, Serialize};

use super::{parse_i64, parse_id, parse_ids, require_terminal};

// =================== Music ===================

fn default_local_flag() -> i32 {
    boolean::NO
}

/// 歌单视图对象，id / nasId 以字符串返回，避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicHeaderItem {
    pub id: String,
    pub nas_id: String,
    pub name: String,
    pub is_default: i32,
    pub od: i32,
    pub qty: i64,
    pub modify_time: i64,
    pub update_time: i64,
}

impl From<crate::db::nas_app_music_header::Model> for MusicHeaderItem {
    fn from(model: crate::db::nas_app_music_header::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            name: model.name,
            is_default: model.is_default,
            od: model.od,
            qty: 0,
            modify_time: model.modify_time,
            update_time: model.update_time,
        }
    }
}

/// 曲目视图对象，resId 以字符串返回，播放时直接替换进直链。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicItemItem {
    pub id: String,
    pub nas_id: String,
    pub header_id: String,
    pub res_id: String,
    pub name: String,
    pub local: i32,
    pub url: String,
    pub od: i32,
}

impl From<crate::db::nas_app_music_detail::Model> for MusicItemItem {
    fn from(model: crate::db::nas_app_music_detail::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            header_id: model.header_id.to_string(),
            res_id: model.res_id.to_string(),
            name: model.name,
            local: model.local,
            url: model.url,
            od: model.od,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicItemInput {
    pub header_id: String,
    #[serde(default)]
    pub res_id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_local_flag")]
    pub local: i32,
    #[serde(default)]
    pub url: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicFavoriteInput {
    #[serde(default)]
    pub res_id: Option<String>,
    #[serde(default)]
    pub name: String,
    #[serde(default = "default_local_flag")]
    pub local: i32,
    #[serde(default)]
    pub url: String,
}

/// 解析可选的远端文件编号，空串按 0（本地文件）处理。
fn optional_res_id(value: Option<&str>) -> AppResult<i64> {
    match value.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => parse_i64(text, "文件编号"),
        None => Ok(0),
    }
}

/// 歌单列表：默认歌单不存在时按传入名称补建，qty 为曲目数量。
#[tauri::command]
pub async fn music_list(
    state: tauri::State<'_, AppState>,
    default_name: Option<String>,
) -> AppResult<Vec<MusicHeaderItem>> {
    crate::db::ensure_default_music_header(&state.db, default_name.as_deref()).await?;

    let counts = crate::db::music_item_counts(&state.db).await?;
    let rows = crate::db::list_music_headers(&state.db).await?;

    Ok(rows
        .into_iter()
        .map(|row| {
            let qty = counts.get(&row.id).copied().unwrap_or(0);
            let mut item = MusicHeaderItem::from(row);
            item.qty = qty;
            item
        })
        .collect())
}

#[tauri::command]
pub async fn music_create(
    state: tauri::State<'_, AppState>,
    name: String,
) -> AppResult<MusicHeaderItem> {
    let model = crate::db::save_music_header(
        &state.db,
        crate::db::MusicHeaderInput {
            id: None,
            name,
            is_default: None,
        },
    )
    .await?;

    Ok(model.into())
}

#[tauri::command]
pub async fn music_rename(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    is_default: Option<i32>,
) -> AppResult<MusicHeaderItem> {
    let model = crate::db::save_music_header(
        &state.db,
        crate::db::MusicHeaderInput {
            id: Some(parse_id(&id)?),
            name,
            is_default,
        },
    )
    .await?;

    Ok(model.into())
}

#[tauri::command]
pub async fn music_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的歌单".to_string()));
    }

    Ok(crate::db::delete_music_headers(&state.db, &ids).await? as u32)
}

#[tauri::command]
pub async fn music_items(
    state: tauri::State<'_, AppState>,
    header_id: String,
) -> AppResult<Vec<MusicItemItem>> {
    let rows = crate::db::list_music_items(&state.db, parse_id(&header_id)?).await?;
    Ok(rows.into_iter().map(MusicItemItem::from).collect())
}

#[tauri::command]
pub async fn music_add(
    state: tauri::State<'_, AppState>,
    input: MusicItemInput,
) -> AppResult<MusicItemItem> {
    let model = crate::db::add_music_item(
        &state.db,
        crate::db::MusicItemInput {
            header_id: parse_id(&input.header_id)?,
            res_id: optional_res_id(input.res_id.as_deref())?,
            name: input.name,
            local: input.local,
            url: input.url,
        },
    )
    .await?;

    Ok(model.into())
}

#[tauri::command]
pub async fn music_remove(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要移除的曲目".to_string()));
    }

    Ok(crate::db::remove_music_items(&state.db, &ids).await? as u32)
}

/// 默认歌单里的曲目标识，前端据此渲染心形状态。
#[tauri::command]
pub async fn music_favorites(state: tauri::State<'_, AppState>) -> AppResult<Vec<String>> {
    Ok(crate::db::music_favorites(&state.db).await?)
}

/// 切换收藏：心形恒表示「是否在『我喜欢』」，与播放来源无关。
#[tauri::command]
pub async fn music_favorite_toggle(
    state: tauri::State<'_, AppState>,
    input: MusicFavoriteInput,
) -> AppResult<bool> {
    Ok(crate::db::toggle_music_favorite(
        &state.db,
        crate::db::MusicItemInput {
            header_id: 0,
            res_id: optional_res_id(input.res_id.as_deref())?,
            name: input.name,
            local: input.local,
            url: input.url,
        },
    )
    .await?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MusicSyncResult {
    pub uploaded: u32,
    pub downloaded: u32,
    pub failed: u32,
}

/// 歌单远端拉取基线时间在 scm_config 表中的键。
const MUSIC_REMOTE_TIME_KEY: &str = "music.remote_time";
/// 曲目远端拉取基线时间在 scm_config 表中的键。
const MUSIC_ITEM_REMOTE_TIME_KEY: &str = "music.detail.remote_time";
/// 每次拉取的条数，与服务端约定一致。
const MUSIC_PULL_LIMIT: u32 = 50;

/// 把服务端记录转换为本地落库结构。
fn remote_music(dto: &api::SyncMusicDto) -> crate::db::RemoteMusicHeader {
    crate::db::RemoteMusicHeader {
        nas_id: dto.nas_id,
        name: dto.name.clone(),
        is_default: dto.is_default as i32,
        od: dto.od as i32,
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

fn remote_music_item(dto: &api::SyncMusicDetailDto) -> crate::db::RemoteMusicItem {
    crate::db::RemoteMusicItem {
        nas_id: dto.nas_id,
        header_nas_id: dto.header_nas_id,
        res_id: dto.res_id,
        name: dto.name.clone(),
        local: dto.local as i32,
        url: dto.url.clone(),
        od: dto.od as i32,
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

/// 读取本地保存的拉取基线时间。
async fn anchor_time(state: &AppState, key: &str) -> AppResult<i64> {
    Ok(crate::db::get_setting(&state.db, key)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0))
}

/// 手动同步音乐：先上传歌单、再上传曲目，最后按基线时间增量拉取。
#[tauri::command]
pub async fn music_sync(state: tauri::State<'_, AppState>) -> AppResult<MusicSyncResult> {
    let info = require_terminal(state.inner())?;

    let mut uploaded = 0u32;
    let mut downloaded = 0u32;
    let mut failed = 0u32;

    // 1. 歌单先上传：曲目推送依赖父歌单的 nas_id。
    for header in crate::db::list_music_todo(&state.db).await? {
        let payload = api::MusicPushDto {
            id: header.nas_id,
            nas_id: header.nas_id,
            row_delete: header.row_delete,
            modify_time: header.modify_time,
            sync_time: header.sync_time,
            sync_result: header.sync_result,
            row_status: header.row_status,
            create_time: header.create_time,
            update_time: header.update_time,
            name: header.name.clone(),
            is_default: header.is_default,
            od: header.od,
        };

        match api::music_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::sync_result::NOT_FOUND {
                    crate::db::mark_music_sync_terminal_failure(
                        &state.db,
                        header.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::REJECTED {
                    crate::db::apply_remote_music_header(&state.db, &remote_music(&result), true)
                        .await?;
                    crate::db::mark_music_sync_done(
                        &state.db,
                        header.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::ACCEPTED {
                    crate::db::mark_music_sync_done(
                        &state.db,
                        header.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                    // 服务端已级联删除歌单下的曲目，本地随之清理整条歌单。
                    if header.row_delete == row_delete::YES {
                        crate::db::purge_music_header(&state.db, header.id).await?;
                    }
                    uploaded += 1;
                    continue;
                }

                let message = format!("服务端返回未知同步结果 {}", result.sync_result);
                crate::db::mark_music_sync_failure(&state.db, header.id, &message).await?;
                logger::warn("音乐", format!("上传歌单 {}：{message}", header.id));
                failed += 1;
            }
            Err(e) => {
                crate::db::mark_music_sync_failure(&state.db, header.id, &e.to_string()).await?;
                logger::warn("音乐", format!("上传歌单 {} 失败：{e}", header.id));
                failed += 1;
            }
        }
    }

    // 2. 曲目上传：父歌单尚未上传的留在待同步队列，下一轮再推。
    for item in crate::db::list_music_item_todo(&state.db).await? {
        let header_nas_id = crate::db::music_item_header_nas_id(&state.db, item.header_id).await?;
        if header_nas_id == 0 {
            continue;
        }

        let payload = api::MusicDetailPushDto {
            id: item.nas_id,
            nas_id: item.nas_id,
            row_delete: item.row_delete,
            modify_time: item.modify_time,
            sync_time: item.sync_time,
            sync_result: item.sync_result,
            row_status: item.row_status,
            create_time: item.create_time,
            update_time: item.update_time,
            header_nas_id,
            res_id: item.res_id,
            name: item.name.clone(),
            local: item.local,
            url: item.url.clone(),
            od: item.od,
        };

        match api::music_detail_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::sync_result::NOT_FOUND {
                    crate::db::mark_music_item_sync_terminal_failure(
                        &state.db,
                        item.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::REJECTED {
                    crate::db::apply_remote_music_item(&state.db, &remote_music_item(&result), true)
                        .await?;
                    crate::db::mark_music_item_sync_done(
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
                    crate::db::mark_music_item_sync_done(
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

                let message = format!("服务端返回未知同步结果 {}", result.sync_result);
                crate::db::mark_music_item_sync_failure(&state.db, item.id, &message).await?;
                logger::warn("音乐", format!("上传曲目 {}：{message}", item.id));
                failed += 1;
            }
            Err(e) => {
                crate::db::mark_music_item_sync_failure(&state.db, item.id, &e.to_string()).await?;
                logger::warn("音乐", format!("上传曲目 {} 失败：{e}", item.id));
                failed += 1;
            }
        }
    }

    // 3. 先拉歌单，再拉曲目：曲目落库依赖父歌单的 nas_id。
    let header_anchor = anchor_time(state.inner(), MUSIC_REMOTE_TIME_KEY).await?;
    let app = state.inner();
    let (header_time, pulled) = super::pull_all(
        header_anchor,
        MUSIC_PULL_LIMIT,
        |page| api::music_pull(&app.http, &info, header_anchor, page, MUSIC_PULL_LIMIT),
        |item: api::SyncMusicDto| async move {
            crate::db::apply_remote_music_header(&app.db, &remote_music(&item), false)
                .await
                .map_err(Into::into)
        },
        |item: &api::SyncMusicDto| item.sync_time,
        "音乐",
    )
    .await?;
    downloaded += pulled;
    if header_time > header_anchor {
        crate::db::set_setting(&state.db, MUSIC_REMOTE_TIME_KEY, &header_time.to_string()).await?;
    }

    let item_anchor = anchor_time(state.inner(), MUSIC_ITEM_REMOTE_TIME_KEY).await?;
    let (item_time, pulled) = super::pull_all(
        item_anchor,
        MUSIC_PULL_LIMIT,
        |page| api::music_detail_pull(&app.http, &info, item_anchor, page, MUSIC_PULL_LIMIT),
        |item: api::SyncMusicDetailDto| async move {
            crate::db::apply_remote_music_item(&app.db, &remote_music_item(&item), false)
                .await
                .map_err(Into::into)
        },
        |item: &api::SyncMusicDetailDto| item.sync_time,
        "音乐",
    )
    .await?;
    downloaded += pulled;
    if item_time > item_anchor {
        crate::db::set_setting(&state.db, MUSIC_ITEM_REMOTE_TIME_KEY, &item_time.to_string())
            .await?;
    }

    Ok(MusicSyncResult {
        uploaded,
        downloaded,
        failed,
    })
}
