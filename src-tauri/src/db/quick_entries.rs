use sea_orm::{
    ActiveModelTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait, Set, Statement,
    TransactionTrait,
};

use super::entities::nas_cfg_quick_entry::{ActiveModel, Entity, Model};
use super::now_millis;
use crate::sync::model::boolean::{NO, YES};

/// 管理面板保存的单个入口偏好；不覆盖累计使用次数与最近使用时间。
pub struct QuickEntryPatch {
    pub code: String,
    pub visible: bool,
    pub pinned: bool,
    pub sort_order: i32,
}

/// code 是不透明主键（内置 builtin:<slug>，市场为全局唯一码）：
/// 原样精确匹配、不做大小写归一化；仅限制长度与字符集。
fn normalize_code(code: &str) -> Option<String> {
    let code = code.trim();
    if code.is_empty()
        || code.len() > 64
        || !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'.' | b'-' | b'_'))
    {
        return None;
    }
    Some(code.to_string())
}

fn to_bool_enum(value: bool) -> i32 {
    if value { YES } else { NO }
}

pub async fn list_quick_entries(conn: &DatabaseConnection) -> Result<Vec<Model>, DbErr> {
    Entity::find().all(conn).await
}

/// 记录入口被打开一次：存在则原子递增，不存在则按默认可见状态插入。
/// 放在同一事务内读改写，避免连续点击丢计数。
pub async fn record_quick_entry_use(
    conn: &DatabaseConnection,
    code: &str,
) -> Result<(), DbErr> {
    let Some(code) = normalize_code(code) else {
        return Ok(());
    };

    let txn = conn.begin().await?;
    let now = now_millis();
    if let Some(existing) = Entity::find_by_id(&code).one(&txn).await? {
        let next_count = existing.use_count + 1;
        let mut model: ActiveModel = existing.into();
        model.use_count = Set(next_count);
        model.last_use_time = Set(now);
        model.update_time = Set(now);
        model.update(&txn).await?;
    } else {
        // 仅由启动统计产生的行：managed = NO，visible 由目录 defaultVisible 决定。
        ActiveModel {
            code: Set(code),
            managed: Set(NO),
            visible: Set(YES),
            pinned: Set(NO),
            sort_order: Set(0),
            use_count: Set(1),
            last_use_time: Set(now),
            create_time: Set(now),
            update_time: Set(now),
        }
        .insert(&txn)
        .await?;
    }
    txn.commit().await?;
    Ok(())
}

/// 批量保存显隐 / 置顶 / 自定义顺序；未知 code 也落库，兼容版本升级后新增的入口。
pub async fn save_quick_entries(
    conn: &DatabaseConnection,
    items: &[QuickEntryPatch],
) -> Result<(), DbErr> {
    let txn = conn.begin().await?;
    let now = now_millis();

    for item in items {
        let Some(code) = normalize_code(&item.code) else {
            continue;
        };
        let visible = to_bool_enum(item.visible);
        let pinned = to_bool_enum(item.pinned);
        let sort_order = item.sort_order;

        if let Some(existing) = Entity::find_by_id(&code).one(&txn).await? {
            let mut model: ActiveModel = existing.into();
            model.managed = Set(YES);
            model.visible = Set(visible);
            model.pinned = Set(pinned);
            model.sort_order = Set(sort_order);
            model.update_time = Set(now);
            model.update(&txn).await?;
        } else {
            ActiveModel {
                code: Set(code),
                managed: Set(YES),
                visible: Set(visible),
                pinned: Set(pinned),
                sort_order: Set(sort_order),
                use_count: Set(0),
                last_use_time: Set(0),
                create_time: Set(now),
                update_time: Set(now),
            }
            .insert(&txn)
            .await?;
        }
    }

    txn.commit().await?;
    Ok(())
}

/// 清空使用频次与最近使用时间，保留显隐 / 置顶 / 自定义顺序。
pub async fn reset_quick_entry_usage(conn: &DatabaseConnection) -> Result<(), DbErr> {
    let now = now_millis();
    conn.execute(Statement::from_sql_and_values(
        conn.get_database_backend(),
        "UPDATE nas_cfg_quick_entry SET use_count = 0, last_use_time = 0, update_time = ?",
        [now.into()],
    ))
    .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init;

    async fn temp_db() -> (std::path::PathBuf, DatabaseConnection) {
        let path = std::env::temp_dir().join(format!(
            "nas-quick-entry-{}-{}.db",
            std::process::id(),
            super::now_millis()
        ));
        let conn = init(&path).await.expect("init database");
        (path, conn)
    }

    #[tokio::test]
    async fn records_uses_and_resets_without_losing_layout() {
        let (path, conn) = temp_db().await;

        record_quick_entry_use(&conn, " notes ").await.expect("record");
        record_quick_entry_use(&conn, "notes").await.expect("record again");
        record_quick_entry_use(&conn, "").await.expect("ignore blank");
        record_quick_entry_use(&conn, "bad/code!").await.expect("ignore illegal chars");

        let rows = list_quick_entries(&conn).await.expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].code, "notes");
        assert_eq!(rows[0].managed, NO);
        assert_eq!(rows[0].use_count, 2);
        assert!(rows[0].last_use_time > 0);
        assert_eq!(rows[0].visible, YES);
        assert_eq!(rows[0].pinned, NO);

        save_quick_entries(
            &conn,
            &[QuickEntryPatch {
                code: "notes".into(),
                visible: false,
                pinned: true,
                sort_order: 3,
            }],
        )
        .await
        .expect("save");
        let rows = list_quick_entries(&conn).await.expect("list");
        assert_eq!(rows[0].managed, YES);
        assert_eq!(rows[0].visible, NO);
        assert_eq!(rows[0].pinned, YES);
        assert_eq!(rows[0].sort_order, 3);
        assert_eq!(rows[0].use_count, 2);

        reset_quick_entry_usage(&conn).await.expect("reset");
        let rows = list_quick_entries(&conn).await.expect("list");
        assert_eq!(rows[0].use_count, 0);
        assert_eq!(rows[0].last_use_time, 0);
        assert_eq!(rows[0].pinned, YES);

        // 不透明主键原样精确匹配，不做大小写归一化。
        record_quick_entry_use(&conn, "Notes").await.expect("case sensitive");
        assert_eq!(list_quick_entries(&conn).await.expect("list").len(), 2);

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }
}
