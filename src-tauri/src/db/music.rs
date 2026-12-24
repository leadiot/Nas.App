use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder,
    Set,
};
use std::collections::HashMap;
use crate::sync::model::{boolean, note_handle, result, row_delete, row_status};

use super::entities::{nas_app_music_detail, nas_app_music_header};
use super::{next_id, now_millis};

// =================== Music ===================

/// 默认歌单名：本地首次创建时使用，其它设备同步回来的默认歌单沿用服务端名称。
pub const DEFAULT_MUSIC_NAME: &str = "我喜欢";

/// 歌单的可编辑字段。
pub struct MusicHeaderInput {
    pub id: Option<i64>,
    pub name: String,
    /// 是否设为默认歌单；None 表示不改动，新建歌单恒为普通歌单。
    pub is_default: Option<i32>,
}

/// 曲目的可编辑字段。
pub struct MusicItemInput {
    pub header_id: i64,
    pub res_id: i64,
    pub name: String,
    /// 是否本地文件，见 ScmBoolEnum。
    pub local: i32,
    pub url: String,
}

/// 布尔枚举归一：只认 2 为「是」，其余一律「否」。
fn flag(value: i32) -> i32 {
    if value == boolean::YES {
        boolean::YES
    } else {
        boolean::NO
    }
}

fn music_name(value: &str) -> Result<String, DbErr> {
    let text: String = value.trim().chars().take(256).collect();
    if text.is_empty() {
        return Err(DbErr::Custom("歌单名称不能为空".to_string()));
    }

    Ok(text)
}

fn music_item_name(value: &str, res_id: i64) -> String {
    let text: String = value.trim().chars().take(256).collect();
    if text.is_empty() {
        format!("曲目 {res_id}")
    } else {
        text
    }
}

/// 歌单列表：默认歌单优先，其余按排序值、创建时间排列。
pub async fn list_music_headers(
    conn: &DatabaseConnection,
) -> Result<Vec<nas_app_music_header::Model>, DbErr> {
    nas_app_music_header::Entity::find()
        .filter(nas_app_music_header::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_music_header::Column::RowDelete.ne(row_delete::YES))
        .order_by_desc(nas_app_music_header::Column::IsDefault)
        .order_by_asc(nas_app_music_header::Column::Od)
        .order_by_asc(nas_app_music_header::Column::CreateTime)
        .all(conn)
        .await
}

/// 每个歌单的曲目数量，供列表页显示。
pub async fn music_item_counts(
    conn: &DatabaseConnection,
) -> Result<HashMap<i64, i64>, DbErr> {
    let rows = nas_app_music_detail::Entity::find()
        .filter(nas_app_music_detail::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_music_detail::Column::RowDelete.ne(row_delete::YES))
        .all(conn)
        .await?;

    let mut counts = HashMap::new();
    for row in rows {
        *counts.entry(row.header_id).or_insert(0) += 1;
    }

    Ok(counts)
}

pub async fn get_music_header(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<nas_app_music_header::Model>, DbErr> {
    nas_app_music_header::Entity::find_by_id(id).one(conn).await
}

/// 默认歌单（我喜欢），没有时返回 None。
pub async fn default_music_header(
    conn: &DatabaseConnection,
) -> Result<Option<nas_app_music_header::Model>, DbErr> {
    nas_app_music_header::Entity::find()
        .filter(nas_app_music_header::Column::IsDefault.eq(boolean::YES))
        .filter(nas_app_music_header::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_music_header::Column::RowDelete.ne(row_delete::YES))
        .one(conn)
        .await
}

async fn find_music_header_by_nas_id(
    conn: &DatabaseConnection,
    nas_id: i64,
) -> Result<Option<nas_app_music_header::Model>, DbErr> {
    nas_app_music_header::Entity::find()
        .filter(nas_app_music_header::Column::NasId.eq(nas_id))
        .one(conn)
        .await
}

async fn music_name_exists(
    conn: &DatabaseConnection,
    name: &str,
    except_id: Option<i64>,
) -> Result<bool, DbErr> {
    let existing = nas_app_music_header::Entity::find()
        .filter(nas_app_music_header::Column::Name.eq(name))
        .one(conn)
        .await?;

    Ok(existing.is_some_and(|row| Some(row.id) != except_id))
}

/// 取默认歌单，没有就本地补建一条（默认歌单也参与同步）。
pub async fn ensure_default_music_header(
    conn: &DatabaseConnection,
    name: Option<&str>,
) -> Result<nas_app_music_header::Model, DbErr> {
    if let Some(row) = default_music_header(conn).await? {
        return Ok(row);
    }

    let base = name
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or(DEFAULT_MUSIC_NAME)
        .to_string();
    let mut candidate = base.clone();
    let mut seq = 2;
    while music_name_exists(conn, &candidate, None).await? {
        candidate = format!("{base} {seq}");
        seq += 1;
    }

    let time = now_millis();
    nas_app_music_header::ActiveModel {
        id: Set(next_id()),
        nas_id: Set(0),
        name: Set(candidate),
        is_default: Set(boolean::YES),
        od: Set(0),
        row_status: Set(row_status::ENABLED),
        row_delete: Set(row_delete::NO),
        sync_handle: Set(note_handle::TODO),
        sync_result: Set(result::NONE),
        sync_message: Set(String::new()),
        modify_time: Set(time),
        sync_time: Set(0),
        create_time: Set(time),
        update_time: Set(time),
    }
    .insert(conn)
    .await
}

/// 新增或重命名歌单；改动后重新进入待同步状态。
pub async fn save_music_header(
    conn: &DatabaseConnection,
    input: MusicHeaderInput,
) -> Result<nas_app_music_header::Model, DbErr> {
    let name = music_name(&input.name)?;

    if let Some(id) = input.id {
        let existing = get_music_header(conn, id)
            .await?
            .filter(|row| row.row_delete != row_delete::YES)
            .ok_or_else(|| DbErr::RecordNotFound(format!("歌单 {id} 不存在")))?;
        if music_name_exists(conn, &name, Some(id)).await? {
            return Err(DbErr::Custom("歌单名称已存在".to_string()));
        }

        // 仅允许把目标歌单升为默认，不允许取消当前默认歌单（保证始终有且仅有一条默认）。
        let make_default = input.is_default.map(flag) == Some(boolean::YES);
        let time = now_millis();
        if make_default {
            // 旧默认歌单降级并标待同步；update_time 早于目标歌单，确保先上传取消、再上传设默认。
            if let Some(old) = default_music_header(conn).await?.filter(|row| row.id != id) {
                let mut model: nas_app_music_header::ActiveModel = old.into();
                model.is_default = Set(boolean::NO);
                model.modify_time = Set(time);
                model.update_time = Set(time);
                model.sync_handle = Set(note_handle::TODO);
                model.sync_result = Set(result::NONE);
                model.sync_message = Set(String::new());
                model.update(conn).await?;
            }
        }

        let mut model: nas_app_music_header::ActiveModel = existing.into();
        model.name = Set(name);
        if make_default {
            model.is_default = Set(boolean::YES);
        }
        model.modify_time = Set(time);
        model.update_time = Set(if make_default { time + 1 } else { time });
        model.sync_handle = Set(note_handle::TODO);
        model.sync_result = Set(result::NONE);
        model.sync_message = Set(String::new());
        model.update(conn).await?;

        return get_music_header(conn, id)
            .await?
            .ok_or_else(|| DbErr::RecordNotFound(format!("歌单 {id} 不存在")));
    }

    if music_name_exists(conn, &name, None).await? {
        return Err(DbErr::Custom("歌单名称已存在".to_string()));
    }

    let od = list_music_headers(conn)
        .await?
        .iter()
        .map(|row| row.od)
        .max()
        .unwrap_or(0)
        + 1;
    let time = now_millis();

    nas_app_music_header::ActiveModel {
        id: Set(next_id()),
        nas_id: Set(0),
        name: Set(name),
        is_default: Set(boolean::NO),
        od: Set(od),
        row_status: Set(row_status::ENABLED),
        row_delete: Set(row_delete::NO),
        sync_handle: Set(note_handle::TODO),
        sync_result: Set(result::NONE),
        sync_message: Set(String::new()),
        modify_time: Set(time),
        sync_time: Set(0),
        create_time: Set(time),
        update_time: Set(time),
    }
    .insert(conn)
    .await
}

async fn delete_music_items_of_header(
    conn: &DatabaseConnection,
    header_id: i64,
) -> Result<u64, DbErr> {
    let rows = nas_app_music_detail::Entity::find()
        .filter(nas_app_music_detail::Column::HeaderId.eq(header_id))
        .filter(nas_app_music_detail::Column::RowDelete.ne(row_delete::YES))
        .all(conn)
        .await?;

    let time = now_millis();
    let mut affected = 0u64;
    for row in rows {
        if row.nas_id == 0 {
            affected += nas_app_music_detail::Entity::delete_by_id(row.id)
                .exec(conn)
                .await?
                .rows_affected;
            continue;
        }

        let mut model: nas_app_music_detail::ActiveModel = row.into();
        model.row_delete = Set(row_delete::YES);
        model.sync_handle = Set(note_handle::TODO);
        model.sync_result = Set(result::NONE);
        model.sync_message = Set(String::new());
        model.modify_time = Set(time);
        model.update_time = Set(time);
        model.update(conn).await?;
        affected += 1;
    }

    Ok(affected)
}

/// 删除歌单：默认歌单不允许删除；未上传的物理删除，已上传的标记删除并级联曲目。
pub async fn delete_music_headers(
    conn: &DatabaseConnection,
    ids: &[i64],
) -> Result<u64, DbErr> {
    let mut affected = 0u64;

    for id in ids {
        let Some(existing) = nas_app_music_header::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };
        if existing.is_default == boolean::YES {
            return Err(DbErr::Custom("默认歌单不能删除".to_string()));
        }

        if existing.nas_id == 0 {
            nas_app_music_detail::Entity::delete_many()
                .filter(nas_app_music_detail::Column::HeaderId.eq(*id))
                .exec(conn)
                .await?;
            affected += nas_app_music_header::Entity::delete_by_id(*id)
                .exec(conn)
                .await?
                .rows_affected;
            continue;
        }

        // 级联删除曲目：服务端按歌单级联，未上传的曲目本地直接移除。
        delete_music_items_of_header(conn, *id).await?;

        let time = now_millis();
        let mut model: nas_app_music_header::ActiveModel = existing.into();
        model.row_delete = Set(row_delete::YES);
        model.sync_handle = Set(note_handle::TODO);
        model.sync_result = Set(result::NONE);
        model.sync_message = Set(String::new());
        model.modify_time = Set(time);
        model.update_time = Set(time);
        model.update(conn).await?;
        affected += 1;
    }

    Ok(affected)
}

/// 歌单曲目，按排序值、创建时间排列。
pub async fn list_music_items(
    conn: &DatabaseConnection,
    header_id: i64,
) -> Result<Vec<nas_app_music_detail::Model>, DbErr> {
    nas_app_music_detail::Entity::find()
        .filter(nas_app_music_detail::Column::HeaderId.eq(header_id))
        .filter(nas_app_music_detail::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_music_detail::Column::RowDelete.ne(row_delete::YES))
        .order_by_asc(nas_app_music_detail::Column::Od)
        .order_by_asc(nas_app_music_detail::Column::CreateTime)
        .all(conn)
        .await
}

/// 查找歌单内的同名曲目：远端按 res_id、本地文件按路径判定，避免重复添加。
async fn find_music_item(
    conn: &DatabaseConnection,
    header_id: i64,
    res_id: i64,
    url: &str,
) -> Result<Option<nas_app_music_detail::Model>, DbErr> {
    let mut query = nas_app_music_detail::Entity::find()
        .filter(nas_app_music_detail::Column::HeaderId.eq(header_id))
        .filter(nas_app_music_detail::Column::RowDelete.ne(row_delete::YES));

    query = if res_id > 0 {
        query.filter(nas_app_music_detail::Column::ResId.eq(res_id))
    } else {
        query.filter(nas_app_music_detail::Column::ResId.eq(0))
            .filter(nas_app_music_detail::Column::Url.eq(url))
    };

    query.one(conn).await
}

/// 往歌单添加曲目；重复添加时更新名称并重新标记待同步。
pub async fn add_music_item(
    conn: &DatabaseConnection,
    input: MusicItemInput,
) -> Result<nas_app_music_detail::Model, DbErr> {
    let header = get_music_header(conn, input.header_id)
        .await?
        .filter(|row| row.row_delete != row_delete::YES)
        .ok_or_else(|| DbErr::RecordNotFound(format!("歌单 {} 不存在", input.header_id)))?;

    let res_id = input.res_id.max(0);
    let local = flag(input.local);
    let url: String = input.url.trim().chars().take(1024).collect();
    let name = music_item_name(&input.name, res_id);
    let time = now_millis();

    if let Some(existing) = find_music_item(conn, header.id, res_id, &url).await? {
        let id = existing.id;
        let mut model: nas_app_music_detail::ActiveModel = existing.into();
        model.name = Set(name);
        model.local = Set(local);
        model.url = Set(url);
        model.modify_time = Set(time);
        model.update_time = Set(time);
        model.sync_handle = Set(note_handle::TODO);
        model.sync_result = Set(result::NONE);
        model.sync_message = Set(String::new());
        model.update(conn).await?;

        return nas_app_music_detail::Entity::find_by_id(id)
            .one(conn)
            .await?
            .ok_or_else(|| DbErr::RecordNotFound("曲目不存在".to_string()));
    }

    let od = list_music_items(conn, header.id)
        .await?
        .iter()
        .map(|row| row.od)
        .max()
        .unwrap_or(0)
        + 1;

    nas_app_music_detail::ActiveModel {
        id: Set(next_id()),
        nas_id: Set(0),
        header_id: Set(header.id),
        res_id: Set(res_id),
        name: Set(name),
        local: Set(local),
        url: Set(url),
        od: Set(od),
        row_status: Set(row_status::ENABLED),
        row_delete: Set(row_delete::NO),
        sync_handle: Set(note_handle::TODO),
        sync_result: Set(result::NONE),
        sync_message: Set(String::new()),
        modify_time: Set(time),
        sync_time: Set(0),
        create_time: Set(time),
        update_time: Set(time),
    }
    .insert(conn)
    .await
}

/// 移除曲目：未上传的物理删除，已上传的标记删除等待同步。
pub async fn remove_music_items(
    conn: &DatabaseConnection,
    ids: &[i64],
) -> Result<u64, DbErr> {
    let mut affected = 0u64;
    let time = now_millis();

    for id in ids {
        let Some(existing) = nas_app_music_detail::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            affected += nas_app_music_detail::Entity::delete_by_id(*id)
                .exec(conn)
                .await?
                .rows_affected;
            continue;
        }

        let mut model: nas_app_music_detail::ActiveModel = existing.into();
        model.row_delete = Set(row_delete::YES);
        model.sync_handle = Set(note_handle::TODO);
        model.sync_result = Set(result::NONE);
        model.sync_message = Set(String::new());
        model.modify_time = Set(time);
        model.update_time = Set(time);
        model.update(conn).await?;
        affected += 1;
    }

    Ok(affected)
}

/// 默认歌单里的曲目标识：远端取文件编号，本地文件取路径，前端据此渲染心形状态。
pub async fn music_favorites(conn: &DatabaseConnection) -> Result<Vec<String>, DbErr> {
    let Some(header) = default_music_header(conn).await? else {
        return Ok(Vec::new());
    };

    Ok(list_music_items(conn, header.id)
        .await?
        .into_iter()
        .map(|row| {
            if row.res_id > 0 {
                row.res_id.to_string()
            } else {
                row.url
            }
        })
        .filter(|key| !key.is_empty())
        .collect())
}

/// 切换收藏：在默认歌单里就移除，否则加入；返回切换后的状态。
pub async fn toggle_music_favorite(
    conn: &DatabaseConnection,
    input: MusicItemInput,
) -> Result<bool, DbErr> {
    let header = ensure_default_music_header(conn, Some(DEFAULT_MUSIC_NAME)).await?;
    let res_id = input.res_id.max(0);
    let url: String = input.url.trim().chars().take(1024).collect();

    if let Some(existing) = find_music_item(conn, header.id, res_id, &url).await? {
        remove_music_items(conn, &[existing.id]).await?;
        return Ok(false);
    }

    add_music_item(
        conn,
        MusicItemInput {
            header_id: header.id,
            ..input
        },
    )
    .await?;

    Ok(true)
}

/// 需要上传的歌单（含逻辑删除的记录）。
pub async fn list_music_todo(
    conn: &DatabaseConnection,
) -> Result<Vec<nas_app_music_header::Model>, DbErr> {
    nas_app_music_header::Entity::find()
        .filter(nas_app_music_header::Column::SyncHandle.eq(note_handle::TODO))
        .filter(nas_app_music_header::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_music_header::Column::UpdateTime)
        .all(conn)
        .await
}

/// 需要上传的曲目：所属歌单已上传且未删除的记录才会入列。
pub async fn list_music_item_todo(
    conn: &DatabaseConnection,
) -> Result<Vec<nas_app_music_detail::Model>, DbErr> {
    let rows = nas_app_music_detail::Entity::find()
        .filter(nas_app_music_detail::Column::SyncHandle.eq(note_handle::TODO))
        .filter(nas_app_music_detail::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_music_detail::Column::UpdateTime)
        .all(conn)
        .await?;

    let headers = list_music_headers(conn).await?;
    let parent: HashMap<i64, &nas_app_music_header::Model> =
        headers.iter().map(|row| (row.id, row)).collect();

    Ok(rows
        .into_iter()
        .filter(|row| {
            // 歌单被删除时由服务端级联，歌单尚未上传时等下一轮。
            parent
                .get(&row.header_id)
                .is_some_and(|header| header.nas_id > 0 && header.row_delete != row_delete::YES)
        })
        .collect())
}

/// 取曲目所属歌单的服务端编号，用于推送时填 header_nas_id。
pub async fn music_item_header_nas_id(
    conn: &DatabaseConnection,
    header_id: i64,
) -> Result<i64, DbErr> {
    Ok(get_music_header(conn, header_id)
        .await?
        .map(|row| row.nas_id)
        .unwrap_or(0))
}

/// 服务端确认删除后清掉本地歌单与其曲目，避免留下阻塞同名的幽灵行。
pub async fn purge_music_header(
    conn: &DatabaseConnection,
    header_id: i64,
) -> Result<u64, DbErr> {
    nas_app_music_detail::Entity::delete_many()
        .filter(nas_app_music_detail::Column::HeaderId.eq(header_id))
        .exec(conn)
        .await?;

    Ok(nas_app_music_header::Entity::delete_by_id(header_id)
        .exec(conn)
        .await?
        .rows_affected)
}

sync_mark_fns!(
    entity: nas_app_music_header,
    failure: mark_music_sync_failure,
    terminal: mark_music_sync_terminal_failure,
    done: mark_music_sync_done,
    handle: note_handle::DONE,
);

sync_mark_fns!(
    entity: nas_app_music_detail,
    failure: mark_music_item_sync_failure,
    terminal: mark_music_item_sync_terminal_failure,
    done: mark_music_item_sync_done,
    handle: note_handle::DONE,
);

/// 远端歌单落库字段。
pub struct RemoteMusicHeader {
    pub nas_id: i64,
    pub name: String,
    pub is_default: i32,
    pub od: i32,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

/// 远端曲目落库字段。
pub struct RemoteMusicItem {
    pub nas_id: i64,
    pub header_nas_id: i64,
    pub res_id: i64,
    pub name: String,
    pub local: i32,
    pub url: String,
    pub od: i32,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

/// 落库远端歌单：新增或按同步时间覆盖；本地待同步且非强制时保留本地。
pub async fn apply_remote_music_header(
    conn: &DatabaseConnection,
    remote: &RemoteMusicHeader,
    force: bool,
) -> Result<bool, DbErr> {
    let name = music_name(&remote.name).unwrap_or_else(|_| "未命名歌单".to_string());
    let is_default = flag(remote.is_default);
    let od = remote.od.max(0);
    let row_delete = if remote.row_delete == row_delete::YES {
        row_delete::YES
    } else {
        row_delete::NO
    };
    let now = now_millis();

    // 默认歌单只能有一条：远端带来的默认歌单优先，本地未上传的那条降级为普通歌单。
    if is_default == boolean::YES {
        if let Some(local_default) = default_music_header(conn).await? {
            if local_default.nas_id != remote.nas_id {
                let mut model: nas_app_music_header::ActiveModel = local_default.into();
                model.is_default = Set(boolean::NO);
                model.update_time = Set(now);
                model.update(conn).await?;
            }
        }
    }

    let existing = find_music_header_by_nas_id(conn, remote.nas_id).await?;

    let Some(local) = existing else {
        nas_app_music_header::ActiveModel {
            id: Set(next_id()),
            nas_id: Set(remote.nas_id),
            name: Set(name),
            is_default: Set(is_default),
            od: Set(od),
            row_status: Set(row_status::ENABLED),
            row_delete: Set(row_delete),
            sync_handle: Set(note_handle::DONE),
            sync_result: Set(result::SUCCESS),
            sync_message: Set(String::new()),
            modify_time: Set(remote.modify_time),
            sync_time: Set(remote.sync_time),
            create_time: Set(now),
            update_time: Set(now),
        }
        .insert(conn)
        .await?;

        return Ok(true);
    };

    if !force && remote.sync_time == local.sync_time {
        return Ok(false);
    }
    if remote.sync_time < local.sync_time && local.sync_handle == note_handle::TODO && !force {
        return Ok(false);
    }

    let mut model: nas_app_music_header::ActiveModel = local.into();
    model.name = Set(name);
    model.is_default = Set(is_default);
    model.od = Set(od);
    model.nas_id = Set(remote.nas_id);
    model.row_delete = Set(row_delete);
    model.modify_time = Set(remote.modify_time);
    model.sync_time = Set(remote.sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(String::new());
    model.update_time = Set(now);
    model.update(conn).await?;

    Ok(true)
}

/// 落库远端曲目：父歌单缺失时跳过（等父记录先落库）。
pub async fn apply_remote_music_item(
    conn: &DatabaseConnection,
    remote: &RemoteMusicItem,
    force: bool,
) -> Result<bool, DbErr> {
    let Some(header) = find_music_header_by_nas_id(conn, remote.header_nas_id).await? else {
        crate::logger::warn(
            "音乐",
            format!("远端曲目 {} 的歌单 {} 不存在，已跳过", remote.nas_id, remote.header_nas_id),
        );
        return Ok(false);
    };

    let res_id = remote.res_id.max(0);
    let name = music_item_name(&remote.name, res_id);
    let local = flag(remote.local);
    let url: String = remote.url.trim().chars().take(1024).collect();
    let od = remote.od.max(0);
    let row_delete = if remote.row_delete == row_delete::YES {
        row_delete::YES
    } else {
        row_delete::NO
    };
    let now = now_millis();

    let existing = nas_app_music_detail::Entity::find()
        .filter(nas_app_music_detail::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local_row) = existing else {
        nas_app_music_detail::ActiveModel {
            id: Set(next_id()),
            nas_id: Set(remote.nas_id),
            header_id: Set(header.id),
            res_id: Set(res_id),
            name: Set(name),
            local: Set(local),
            url: Set(url),
            od: Set(od),
            row_status: Set(row_status::ENABLED),
            row_delete: Set(row_delete),
            sync_handle: Set(note_handle::DONE),
            sync_result: Set(result::SUCCESS),
            sync_message: Set(String::new()),
            modify_time: Set(remote.modify_time),
            sync_time: Set(remote.sync_time),
            create_time: Set(now),
            update_time: Set(now),
        }
        .insert(conn)
        .await?;

        return Ok(true);
    };

    if !force && remote.sync_time == local_row.sync_time {
        return Ok(false);
    }
    if remote.sync_time < local_row.sync_time
        && local_row.sync_handle == note_handle::TODO
        && !force
    {
        return Ok(false);
    }

    let mut model: nas_app_music_detail::ActiveModel = local_row.into();
    model.header_id = Set(header.id);
    model.res_id = Set(res_id);
    model.name = Set(name);
    model.local = Set(local);
    model.url = Set(url);
    model.od = Set(od);
    model.nas_id = Set(remote.nas_id);
    model.row_delete = Set(row_delete);
    model.modify_time = Set(remote.modify_time);
    model.sync_time = Set(remote.sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(String::new());
    model.update_time = Set(now);
    model.update(conn).await?;

    Ok(true)
}

#[cfg(test)]
mod music_tests {
    use super::*;

    use super::super::schema::{init, remove_test_database};

    async fn open() -> (DatabaseConnection, std::path::PathBuf) {
        let path = std::env::temp_dir().join(format!("nas-music-test-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        (conn, path)
    }

    fn item(header_id: i64, res_id: i64, name: &str) -> MusicItemInput {
        MusicItemInput {
            header_id,
            res_id,
            name: name.to_string(),
            local: boolean::NO,
            url: String::new(),
        }
    }

    #[tokio::test]
    async fn manages_headers_and_items() {
        let (conn, path) = open().await;

        let default = ensure_default_music_header(&conn, Some("我喜欢"))
            .await
            .expect("default header");
        assert_eq!(default.is_default, boolean::YES);
        assert_eq!(default.sync_handle, note_handle::TODO);
        // 重复调用不再新建
        assert_eq!(
            ensure_default_music_header(&conn, None)
                .await
                .expect("reuse default")
                .id,
            default.id
        );

        let created = save_music_header(
            &conn,
            MusicHeaderInput {
                id: None,
                name: "  通勤  ".to_string(),
                is_default: None,
            },
        )
        .await
        .expect("create header");
        assert_eq!(created.name, "通勤");
        assert_eq!(created.is_default, boolean::NO);
        assert_eq!(created.od, 1);

        // 同名歌单不允许创建
        assert!(save_music_header(
            &conn,
            MusicHeaderInput {
                id: None,
                name: "通勤".to_string(),
                is_default: None,
            },
        )
        .await
        .is_err());

        let renamed = save_music_header(
            &conn,
            MusicHeaderInput {
                id: Some(created.id),
                name: "夜间".to_string(),
                is_default: None,
            },
        )
        .await
        .expect("rename");
        assert_eq!(renamed.name, "夜间");

        let first = add_music_item(&conn, item(created.id, 1001, "第一首"))
            .await
            .expect("add item");
        assert_eq!(first.od, 1);
        // 重复添加只更新名称，不新增行
        let again = add_music_item(&conn, item(created.id, 1001, "第一首（改）"))
            .await
            .expect("dedupe");
        assert_eq!(again.id, first.id);
        assert_eq!(again.name, "第一首（改）");
        assert_eq!(
            list_music_items(&conn, created.id)
                .await
                .expect("list items")
                .len(),
            1
        );

        // 本地文件按路径去重
        let local_first = add_music_item(
            &conn,
            MusicItemInput {
                local: boolean::YES,
                url: "/music/a.mp3".to_string(),
                ..item(created.id, 0, "本地曲目")
            },
        )
        .await
        .expect("add local");
        let local_again = add_music_item(
            &conn,
            MusicItemInput {
                local: boolean::YES,
                url: "/music/a.mp3".to_string(),
                ..item(created.id, 0, "本地曲目")
            },
        )
        .await
        .expect("dedupe local");
        assert_eq!(local_again.id, local_first.id);

        let counts = music_item_counts(&conn).await.expect("counts");
        assert_eq!(counts.get(&created.id).copied(), Some(2));

        assert_eq!(
            remove_music_items(&conn, &[first.id]).await.expect("remove"),
            1
        );
        assert_eq!(
            list_music_items(&conn, created.id)
                .await
                .expect("list")
                .len(),
            1
        );

        // 默认歌单不可删除
        assert!(delete_music_headers(&conn, &[default.id]).await.is_err());
        assert_eq!(
            delete_music_headers(&conn, &[created.id])
                .await
                .expect("delete header"),
            1
        );
        assert!(list_music_headers(&conn).await.expect("list").len() == 1);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn switches_default_playlist_and_favorites_follow() {
        let (conn, path) = open().await;

        let original = ensure_default_music_header(&conn, Some("我喜欢"))
            .await
            .expect("default header");
        let created = save_music_header(
            &conn,
            MusicHeaderInput {
                id: None,
                name: "通勤".to_string(),
                is_default: None,
            },
        )
        .await
        .expect("create header");

        assert!(toggle_music_favorite(&conn, item(0, 4001, "旧收藏"))
            .await
            .expect("favorite old"));
        assert_eq!(
            list_music_items(&conn, original.id)
                .await
                .expect("items")
                .len(),
            1
        );

        let promoted = save_music_header(
            &conn,
            MusicHeaderInput {
                id: Some(created.id),
                name: "通勤".to_string(),
                is_default: Some(boolean::YES),
            },
        )
        .await
        .expect("promote default");
        assert_eq!(promoted.is_default, boolean::YES);
        assert_eq!(promoted.sync_handle, note_handle::TODO);

        let demoted = get_music_header(&conn, original.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(demoted.is_default, boolean::NO);
        assert_eq!(demoted.sync_handle, note_handle::TODO);
        assert!(promoted.update_time > demoted.update_time);
        assert_eq!(
            default_music_header(&conn)
                .await
                .expect("default")
                .expect("exists")
                .id,
            promoted.id
        );

        // 收藏自动落到新的默认歌单，并同步更新心形状态集合
        assert!(toggle_music_favorite(&conn, item(0, 4002, "新收藏"))
            .await
            .expect("favorite new"));
        assert_eq!(
            list_music_items(&conn, promoted.id)
                .await
                .expect("new items")
                .into_iter()
                .map(|row| row.res_id)
                .collect::<Vec<_>>(),
            vec![4002]
        );
        assert_eq!(
            music_favorites(&conn).await.expect("favorites"),
            vec!["4002".to_string()]
        );

        // 不允许取消当前默认歌单
        save_music_header(
            &conn,
            MusicHeaderInput {
                id: Some(promoted.id),
                name: "通勤".to_string(),
                is_default: Some(boolean::NO),
            },
        )
        .await
        .expect("keep default");
        assert_eq!(
            default_music_header(&conn)
                .await
                .expect("default")
                .expect("exists")
                .id,
            promoted.id
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn toggles_favorites_in_default_playlist() {
        let (conn, path) = open().await;

        assert!(toggle_music_favorite(&conn, item(0, 2001, "喜欢的歌"))
            .await
            .expect("favorite on"));
        assert_eq!(
            music_favorites(&conn).await.expect("favorites"),
            vec!["2001".to_string()]
        );

        assert!(!toggle_music_favorite(&conn, item(0, 2001, "喜欢的歌"))
            .await
            .expect("favorite off"));
        assert!(music_favorites(&conn).await.expect("favorites").is_empty());

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn uploaded_header_delete_cascades_items() {
        let (conn, path) = open().await;

        let default = ensure_default_music_header(&conn, None)
            .await
            .expect("default");
        let created = save_music_header(
            &conn,
            MusicHeaderInput {
                id: None,
                name: "待删除".to_string(),
                is_default: None,
            },
        )
        .await
        .expect("create");
        let kept = add_music_item(&conn, item(created.id, 3001, "远端曲目"))
            .await
            .expect("remote item");
        let local = add_music_item(
            &conn,
            MusicItemInput {
                local: boolean::YES,
                url: "/music/b.mp3".to_string(),
                ..item(created.id, 0, "本地曲目")
            },
        )
        .await
        .expect("local item");

        mark_music_sync_done(&conn, created.id, 9001, 1000, "数据同步完成！")
            .await
            .expect("mark header");
        mark_music_item_sync_done(&conn, kept.id, 9101, 1000, "数据同步完成！")
            .await
            .expect("mark item");

        assert_eq!(
            delete_music_headers(&conn, &[created.id])
                .await
                .expect("delete"),
            1
        );
        let row = get_music_header(&conn, created.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.row_delete, row_delete::YES);
        assert_eq!(row.sync_handle, note_handle::TODO);

        // 已上传曲目标记删除等待同步，未上传的曲目直接移除。
        let item_row = nas_app_music_detail::Entity::find_by_id(kept.id)
            .one(&conn)
            .await
            .expect("read item")
            .expect("kept item");
        assert_eq!(item_row.row_delete, row_delete::YES);
        assert!(
            nas_app_music_detail::Entity::find_by_id(local.id)
                .one(&conn)
                .await
                .expect("read local")
                .is_none()
        );

        // 歌单已删除时曲目不入待同步队列（由服务端级联）。
        assert!(list_music_item_todo(&conn).await.expect("todo").is_empty());
        assert_eq!(
            list_music_todo(&conn)
                .await
                .expect("todo headers")
                .into_iter()
                .map(|row| row.id)
                .collect::<Vec<_>>(),
            vec![default.id, created.id]
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn applies_remote_music() {
        let (conn, path) = open().await;

        // 本地先有一条未上传的默认歌单，远端默认歌单到来时让位。
        let local_default = ensure_default_music_header(&conn, Some("我喜欢"))
            .await
            .expect("local default");

        let remote_header = RemoteMusicHeader {
            nas_id: 7001,
            name: "Liked".to_string(),
            is_default: boolean::YES,
            od: 0,
            row_delete: row_delete::NO,
            modify_time: 1000,
            sync_time: 1000,
        };
        assert!(apply_remote_music_header(&conn, &remote_header, false)
            .await
            .expect("apply header"));
        let demoted = get_music_header(&conn, local_default.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(demoted.is_default, boolean::NO);
        assert_eq!(
            default_music_header(&conn)
                .await
                .expect("default")
                .expect("exists")
                .nas_id,
            7001
        );

        let remote_item = RemoteMusicItem {
            nas_id: 7101,
            header_nas_id: 7001,
            res_id: 8001,
            name: "远端曲目".to_string(),
            local: boolean::NO,
            url: String::new(),
            od: 1,
            row_delete: row_delete::NO,
            modify_time: 1000,
            sync_time: 1000,
        };
        assert!(apply_remote_music_item(&conn, &remote_item, false)
            .await
            .expect("apply item"));
        assert_eq!(
            music_favorites(&conn).await.expect("favorites"),
            vec!["8001".to_string()]
        );
        // 相同同步时间不重复落库
        assert!(!apply_remote_music_item(&conn, &remote_item, false)
            .await
            .expect("skip same"));

        // 父歌单不存在的曲目直接跳过
        assert!(!apply_remote_music_item(
            &conn,
            &RemoteMusicItem {
                nas_id: 7102,
                header_nas_id: 9999,
                ..remote_item
            },
            false
        )
        .await
        .expect("skip orphan"));

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
