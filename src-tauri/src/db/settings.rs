use sea_orm::{sea_query::OnConflict, DatabaseConnection, DbErr, EntityTrait, Set};

use super::entities::scm_config::{ActiveModel, Column, Entity};
use super::now_millis;

// =================== Key-Value Operations ===================

pub async fn get_setting(conn: &DatabaseConnection, key: &str) -> Result<Option<String>, DbErr> {
    Ok(Entity::find_by_id(key.to_string())
        .one(conn)
        .await?
        .map(|model| model.value))
}

pub async fn set_setting(conn: &DatabaseConnection, key: &str, value: &str) -> Result<(), DbErr> {
    let now = now_millis();

    // SQLite upsert，省掉先查后写的一来一回。
    Entity::insert(ActiveModel {
        key: Set(key.to_string()),
        value: Set(value.to_string()),
        update_time: Set(now),
        create_time: Set(now),
    })
    .on_conflict(
        OnConflict::column(Column::Key)
            .update_columns([Column::Value, Column::UpdateTime])
            .to_owned(),
    )
    .exec(conn)
    .await?;

    Ok(())
}
