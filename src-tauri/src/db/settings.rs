use sea_orm::{ActiveModelTrait, DatabaseConnection, DbErr, EntityTrait, Set};

use super::entities::entity::{ActiveModel, Entity};

// =================== Key-Value Operations ===================

pub async fn get_setting(conn: &DatabaseConnection, key: &str) -> Result<Option<String>, DbErr> {
    Ok(Entity::find_by_id(key.to_string())
        .one(conn)
        .await?
        .map(|model| model.value))
}

pub async fn set_setting(conn: &DatabaseConnection, key: &str, value: &str) -> Result<(), DbErr> {
    let now = chrono::Utc::now();

    match Entity::find_by_id(key.to_string()).one(conn).await? {
        Some(existing) => {
            let mut model: ActiveModel = existing.into();
            model.value = Set(value.to_string());
            model.updated_at = Set(now);
            model.update(conn).await?;
        }
        None => {
            ActiveModel {
                key: Set(key.to_string()),
                value: Set(value.to_string()),
                updated_at: Set(now),
            }
            .insert(conn)
            .await?;
        }
    }

    Ok(())
}
