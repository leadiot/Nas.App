use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, Order, QueryFilter,
    QueryOrder, QuerySelect, Set,
};

use super::entities::{nas_access_history, nas_search_history};
use super::{next_id, now_millis};

// =================== Access History ===================

/// 首页「最近看过」的写入参数。
pub struct AccessHistoryInput {
    pub res_type: i32,
    pub res_id: String,
    pub kind: i32,
    pub name: String,
    pub path: String,
    pub real_path: String,
}

/// 写入一条访问记录；同一文件重复打开时先删除旧记录，保证列表按最近时间排序且不重复。
pub async fn add_access_history(
    conn: &DatabaseConnection,
    input: AccessHistoryInput,
) -> Result<(), DbErr> {
    let real_path = input.real_path.trim();
    if input.name.trim().is_empty() && real_path.is_empty() {
        return Ok(());
    }

    let mut query = nas_access_history::Entity::find();
    query = query.filter(nas_access_history::Column::RealPath.eq(real_path.to_string()));
    if !input.res_id.trim().is_empty() {
        query = query.filter(nas_access_history::Column::ResId.eq(input.res_id.trim().to_string()));
    }
    let existing = query.all(conn).await?;
    for model in existing {
        nas_access_history::Entity::delete_by_id(model.id).exec(conn).await?;
    }

    let time = now_millis();
    nas_access_history::ActiveModel {
        id: Set(next_id()),
        res_type: Set(input.res_type),
        res_id: Set(input.res_id.trim().to_string()),
        kind: Set(input.kind),
        name: Set(input.name.trim().to_string()),
        path: Set(input.path),
        real_path: Set(real_path.to_string()),
        create_time: Set(time),
    }
    .insert(conn)
    .await?;

    Ok(())
}

pub async fn list_access_history(
    conn: &DatabaseConnection,
    limit: u64,
) -> Result<Vec<nas_access_history::Model>, DbErr> {
    nas_access_history::Entity::find()
        .order_by_desc(nas_access_history::Column::CreateTime)
        .limit(limit)
        .all(conn)
        .await
}

pub async fn clear_access_history(conn: &DatabaseConnection) -> Result<(), DbErr> {
    nas_access_history::Entity::delete_many().exec(conn).await?;
    Ok(())
}

// =================== Search History ===================

const SEARCH_HISTORY_LIMIT: u64 = 20;

/// 写入搜索关键字；重复关键字移到最前，并裁剪到 20 条。
pub async fn add_search_history(
    conn: &DatabaseConnection,
    keyword: &str,
) -> Result<(), DbErr> {
    let keyword = keyword.trim();
    if keyword.is_empty() {
        return Ok(());
    }

    let existing = nas_search_history::Entity::find()
        .filter(nas_search_history::Column::Keyword.eq(keyword.to_string()))
        .all(conn)
        .await?;
    for model in existing {
        nas_search_history::Entity::delete_by_id(model.id).exec(conn).await?;
    }

    nas_search_history::ActiveModel {
        id: Set(next_id()),
        keyword: Set(keyword.to_string()),
        create_time: Set(now_millis()),
    }
    .insert(conn)
    .await?;

    let ids: Vec<i64> = nas_search_history::Entity::find()
        .order_by(nas_search_history::Column::CreateTime, Order::Asc)
        .all(conn)
        .await?
        .into_iter()
        .map(|item| item.id)
        .collect();
    if ids.len() as u64 > SEARCH_HISTORY_LIMIT {
        let extra = ids.len() as u64 - SEARCH_HISTORY_LIMIT;
        for id in ids.into_iter().take(extra as usize) {
            nas_search_history::Entity::delete_by_id(id).exec(conn).await?;
        }
    }

    Ok(())
}

pub async fn list_search_history(
    conn: &DatabaseConnection,
    limit: u64,
) -> Result<Vec<nas_search_history::Model>, DbErr> {
    nas_search_history::Entity::find()
        .order_by_desc(nas_search_history::Column::CreateTime)
        .limit(limit)
        .all(conn)
        .await
}

pub async fn clear_search_history(conn: &DatabaseConnection) -> Result<(), DbErr> {
    nas_search_history::Entity::delete_many().exec(conn).await?;
    Ok(())
}
