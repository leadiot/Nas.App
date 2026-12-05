use super::entities::{nas_log_file, nas_media_cursor, nas_media_item};
use super::{next_id, now_millis};
use sea_orm::{
    sea_query::OnConflict, ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, QueryOrder, QuerySelect, Set,
};
use crate::sync::model::{direction, handle};

/// 相册备份的默认水位线：尚未扫描过时所有字段为 0。
pub fn empty_cursor(folder_id: i64, volume: &str) -> nas_media_cursor::Model {
    nas_media_cursor::Model {
        folder_id,
        volume: volume.to_string(),
        generation: 0,
        max_id: 0,
        max_date_modified: 0,
        last_reconcile: 0,
        partial_access: 0,
        update_time: 0,
        create_time: 0,
    }
}

pub async fn get_media_cursor(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Option<nas_media_cursor::Model>, DbErr> {
    nas_media_cursor::Entity::find_by_id(folder_id)
        .one(conn)
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn save_media_cursor(
    conn: &DatabaseConnection,
    folder_id: i64,
    volume: &str,
    generation: i64,
    max_id: i64,
    max_date_modified: i64,
    last_reconcile: i64,
    partial_access: i32,
) -> Result<(), DbErr> {
    let now = now_millis();
    // 插入时写创建时间，冲突时只更新水位字段，保留原 create_time。
    nas_media_cursor::Entity::insert(nas_media_cursor::ActiveModel {
        folder_id: Set(folder_id),
        volume: Set(volume.to_string()),
        generation: Set(generation),
        max_id: Set(max_id),
        max_date_modified: Set(max_date_modified),
        last_reconcile: Set(last_reconcile),
        partial_access: Set(partial_access),
        update_time: Set(now),
        create_time: Set(now),
    })
    .on_conflict(
        OnConflict::column(nas_media_cursor::Column::FolderId)
            .update_columns([
                nas_media_cursor::Column::Volume,
                nas_media_cursor::Column::Generation,
                nas_media_cursor::Column::MaxId,
                nas_media_cursor::Column::MaxDateModified,
                nas_media_cursor::Column::LastReconcile,
                nas_media_cursor::Column::PartialAccess,
                nas_media_cursor::Column::UpdateTime,
            ])
            .to_owned(),
    )
    .exec(conn)
    .await?;

    Ok(())
}

pub async fn find_media_item(
    conn: &DatabaseConnection,
    folder_id: i64,
    media_id: i64,
) -> Result<Option<nas_media_item::Model>, DbErr> {
    nas_media_item::Entity::find()
        .filter(nas_media_item::Column::FolderId.eq(folder_id))
        .filter(nas_media_item::Column::MediaId.eq(media_id))
        .one(conn)
        .await
}

#[allow(clippy::too_many_arguments)]
pub async fn save_media_item(
    conn: &DatabaseConnection,
    existing: Option<&nas_media_item::Model>,
    folder_id: i64,
    media_id: i64,
    uri: &str,
    name: &str,
    virtual_path: &str,
    size: i64,
    date_modified: i64,
    media_type: i32,
    seen_generation: i64,
    res_id: i64,
) -> Result<nas_media_item::Model, DbErr> {
    let now = now_millis();
    let (id, create_time) = existing
        .map(|row| (row.id, row.create_time))
        .unwrap_or((next_id(), now));
    let model = nas_media_item::ActiveModel {
        id: Set(id),
        folder_id: Set(folder_id),
        media_id: Set(media_id),
        uri: Set(uri.to_string()),
        name: Set(name.to_string()),
        virtual_path: Set(virtual_path.to_string()),
        size: Set(size),
        date_modified: Set(date_modified),
        media_type: Set(media_type),
        seen_generation: Set(seen_generation),
        res_id: Set(res_id),
        update_time: Set(now),
        create_time: Set(create_time),
    };

    if existing.is_some() {
        Ok(model.update(conn).await?)
    } else {
        Ok(model.insert(conn).await?)
    }
}

/// 本轮校准中没有再次出现的行：已从 MediaStore 消失，或不再处于授权范围内。
pub async fn list_unseen_media_items(
    conn: &DatabaseConnection,
    folder_id: i64,
    generation: i64,
) -> Result<Vec<nas_media_item::Model>, DbErr> {
    nas_media_item::Entity::find()
        .filter(nas_media_item::Column::FolderId.eq(folder_id))
        .filter(nas_media_item::Column::SeenGeneration.lt(generation))
        .order_by_asc(nas_media_item::Column::MediaId)
        .all(conn)
        .await
}

/// 清理本轮校准未再次出现的行：seen_generation 小于当前批次的整批删除。
pub async fn delete_unseen_media_items(
    conn: &DatabaseConnection,
    folder_id: i64,
    generation: i64,
) -> Result<u64, DbErr> {
    Ok(nas_media_item::Entity::delete_many()
        .filter(nas_media_item::Column::FolderId.eq(folder_id))
        .filter(nas_media_item::Column::SeenGeneration.lt(generation))
        .exec(conn)
        .await?
        .rows_affected)
}

/// 待上传且源仍是 media:// 的日志，导出原图后才能交给通用上传流程。
pub async fn pending_media_logs(
    conn: &DatabaseConnection,
    folder_id: i64,
    limit: u64,
) -> Result<Vec<nas_log_file::Model>, DbErr> {
    nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Dir.eq(direction::UPLOAD))
        .filter(nas_log_file::Column::Handle.ne(handle::DONE))
        .filter(nas_log_file::Column::Src.starts_with("media://"))
        .order_by_asc(nas_log_file::Column::Id)
        .limit(limit.clamp(1, 50))
        .all(conn)
        .await
}

/// 原图导出完成后，把日志源改写成真实文件路径，后续上传与目录同步完全一致。
pub async fn set_log_source(
    conn: &DatabaseConnection,
    log_id: i64,
    src: &str,
) -> Result<(), DbErr> {
    if let Some(row) = nas_log_file::Entity::find_by_id(log_id).one(conn).await? {
        let mut model: nas_log_file::ActiveModel = row.into();
        model.src = Set(Some(src.to_string()));
        model.update_time = Set(now_millis());
        model.update(conn).await?;
    }

    Ok(())
}
