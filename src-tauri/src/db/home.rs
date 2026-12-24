use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, QueryOrder, QuerySelect, Set, Statement,
};

use super::entities::{nas_log_access, nas_log_search};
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

    let mut delete = nas_log_access::Entity::delete_many()
        .filter(nas_log_access::Column::RealPath.eq(real_path.to_string()));
    if !input.res_id.trim().is_empty() {
        delete = delete.filter(nas_log_access::Column::ResId.eq(input.res_id.trim().to_string()));
    }
    delete.exec(conn).await?;

    let time = now_millis();
    nas_log_access::ActiveModel {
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
) -> Result<Vec<nas_log_access::Model>, DbErr> {
    nas_log_access::Entity::find()
        .order_by_desc(nas_log_access::Column::CreateTime)
        .limit(limit)
        .all(conn)
        .await
}

pub async fn clear_access_history(conn: &DatabaseConnection) -> Result<(), DbErr> {
    nas_log_access::Entity::delete_many().exec(conn).await?;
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

    nas_log_search::Entity::delete_many()
        .filter(nas_log_search::Column::Keyword.eq(keyword.to_string()))
        .exec(conn)
        .await?;

    nas_log_search::ActiveModel {
        id: Set(next_id()),
        keyword: Set(keyword.to_string()),
        create_time: Set(now_millis()),
    }
    .insert(conn)
    .await?;

    // 裁剪在库内一次完成，避免全表载入和逐条删除。
    conn.execute(Statement::from_sql_and_values(
        conn.get_database_backend(),
        "DELETE FROM nas_log_search WHERE id NOT IN \
         (SELECT id FROM nas_log_search ORDER BY create_time DESC, id DESC LIMIT ?)",
        [(SEARCH_HISTORY_LIMIT as i64).into()],
    ))
    .await?;

    Ok(())
}

pub async fn list_search_history(
    conn: &DatabaseConnection,
    limit: u64,
) -> Result<Vec<nas_log_search::Model>, DbErr> {
    nas_log_search::Entity::find()
        .order_by_desc(nas_log_search::Column::CreateTime)
        .limit(limit)
        .all(conn)
        .await
}

pub async fn clear_search_history(conn: &DatabaseConnection) -> Result<(), DbErr> {
    nas_log_search::Entity::delete_many().exec(conn).await?;
    Ok(())
}
