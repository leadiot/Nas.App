use super::{nas_cfg_folder, nas_cfg_sync_rule, next_id, now_millis};
use crate::sync::model::boolean;
use crate::sync::rules::LegacyRules;
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, QueryOrder, Set, TransactionTrait,
};

/// 规则表按 sort_order 读取，保证「后匹配覆盖先匹配」语义稳定。
pub async fn list_rules(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Vec<nas_cfg_sync_rule::Model>, DbErr> {
    nas_cfg_sync_rule::Entity::find()
        .filter(nas_cfg_sync_rule::Column::FolderId.eq(folder_id))
        .order_by_asc(nas_cfg_sync_rule::Column::SortOrder)
        .order_by_asc(nas_cfg_sync_rule::Column::Id)
        .all(conn)
        .await
}

/// 编辑器与服务端备份用的多行文本。
pub async fn rules_text(conn: &DatabaseConnection, folder_id: i64) -> Result<String, DbErr> {
    let rules = list_rules(conn, folder_id).await?;
    Ok(rules
        .into_iter()
        .map(|item| item.pattern)
        .collect::<Vec<_>>()
        .join("\n"))
}

async fn insert_rules<C>(
    conn: &C,
    folder_id: i64,
    patterns: Vec<String>,
) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    let now = now_millis();
    for (index, pattern) in patterns.into_iter().enumerate() {
        let model = nas_cfg_sync_rule::ActiveModel {
            id: Set(next_id()),
            folder_id: Set(folder_id),
            pattern: Set(pattern),
            sort_order: Set(index as i32),
            enabled: Set(1),
            update_time: Set(now),
            create_time: Set(now),
        };
        model.insert(conn).await?;
    }
    Ok(())
}

/// 旧字段已迁移到规则表，运行时只保留新表，避免两套规则叠加生效。
pub async fn clear_legacy_fields(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<(), DbErr> {
    let Some(folder) = nas_cfg_folder::Entity::find_by_id(folder_id)
        .one(conn)
        .await?
    else {
        return Ok(());
    };
    let mut active: nas_cfg_folder::ActiveModel = folder.into();
    active.include_all = Set(boolean::YES);
    active.include_cats = Set(None);
    active.include_exts = Set(None);
    active.include_docs = Set(None);
    active.include_dirs = Set(None);
    active.exclude_cats = Set(None);
    active.exclude_exts = Set(None);
    active.exclude_docs = Set(None);
    active.exclude_dirs = Set(None);
    active.update(conn).await?;
    Ok(())
}

/// 把单个目录的旧 include/exclude 字段转换为规则表并清空旧字段。
/// 已存在规则时不覆盖，只清理残留旧字段；返回是否新写入了规则。
pub async fn migrate_legacy_rules_for_folder(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<bool, DbErr> {
    let txn = conn.begin().await?;
    let Some(folder) = nas_cfg_folder::Entity::find_by_id(folder_id)
        .one(&txn)
        .await?
    else {
        return Ok(false);
    };
    let legacy = LegacyRules::from(&folder);
    if !legacy.has_any_value() {
        return Ok(false);
    }

    let has_rules = !nas_cfg_sync_rule::Entity::find()
        .filter(nas_cfg_sync_rule::Column::FolderId.eq(folder_id))
        .all(&txn)
        .await?
        .is_empty();
    let next_version = folder.rules_version.saturating_add(1);
    let mut active: nas_cfg_folder::ActiveModel = folder.into();

    if !has_rules {
        let patterns = legacy
            .to_text()
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect::<Vec<_>>();
        insert_rules(&txn, folder_id, patterns).await?;
        active.rules_version = Set(next_version);
    }
    active.include_all = Set(boolean::YES);
    active.include_cats = Set(None);
    active.include_exts = Set(None);
    active.include_docs = Set(None);
    active.include_dirs = Set(None);
    active.exclude_cats = Set(None);
    active.exclude_exts = Set(None);
    active.exclude_docs = Set(None);
    active.exclude_dirs = Set(None);
    active.update(&txn).await?;
    txn.commit().await?;

    Ok(!has_rules)
}

/// 启动时调用：把所有仍带旧字段的目录迁移到规则表。
pub async fn migrate_legacy_rules(conn: &DatabaseConnection) -> Result<usize, DbErr> {
    let folders = nas_cfg_folder::Entity::find().all(conn).await?;
    let mut migrated = 0;
    for folder in folders {
        if LegacyRules::from(&folder).has_any_value()
            && migrate_legacy_rules_for_folder(conn, folder.id).await?
        {
            migrated += 1;
        }
    }
    Ok(migrated)
}

/// 整份替换某目录的规则，并递增本地版本。返回新的 rules_version。
pub async fn replace_rules(
    conn: &DatabaseConnection,
    folder_id: i64,
    patterns: Vec<String>,
) -> Result<i64, DbErr> {
    let txn = conn.begin().await?;
    let folder = nas_cfg_folder::Entity::find_by_id(folder_id)
        .one(&txn)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("同步目录 {folder_id} 不存在")))?;
    let version = folder.rules_version.saturating_add(1);

    nas_cfg_sync_rule::Entity::delete_many()
        .filter(nas_cfg_sync_rule::Column::FolderId.eq(folder_id))
        .exec(&txn)
        .await?;
    insert_rules(&txn, folder_id, patterns).await?;

    let mut active: nas_cfg_folder::ActiveModel = folder.into();
    active.rules_version = Set(version);
    active.include_all = Set(boolean::YES);
    active.include_cats = Set(None);
    active.include_exts = Set(None);
    active.include_docs = Set(None);
    active.include_dirs = Set(None);
    active.exclude_cats = Set(None);
    active.exclude_exts = Set(None);
    active.exclude_docs = Set(None);
    active.exclude_dirs = Set(None);
    active.update(&txn).await?;
    txn.commit().await?;

    Ok(version)
}

/// 备份成功后只推进备份水位，避免重复重试。
pub async fn set_backup_version(
    conn: &DatabaseConnection,
    folder_id: i64,
    version: i64,
) -> Result<(), DbErr> {
    let Some(folder) = nas_cfg_folder::Entity::find_by_id(folder_id)
        .one(conn)
        .await?
    else {
        return Ok(());
    };
    if folder.rules_backup_version >= version {
        return Ok(());
    }

    let mut active: nas_cfg_folder::ActiveModel = folder.into();
    active.rules_backup_version = Set(version);
    active.update(conn).await?;
    Ok(())
}

/// 从服务端恢复规则：写入规则表并把本地版本与备份水位对齐到服务端版本。
pub async fn restore_rules(
    conn: &DatabaseConnection,
    folder_id: i64,
    patterns: Vec<String>,
    version: i64,
) -> Result<(), DbErr> {
    let txn = conn.begin().await?;
    let folder = nas_cfg_folder::Entity::find_by_id(folder_id)
        .one(&txn)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("同步目录 {folder_id} 不存在")))?;
    nas_cfg_sync_rule::Entity::delete_many()
        .filter(nas_cfg_sync_rule::Column::FolderId.eq(folder_id))
        .exec(&txn)
        .await?;
    insert_rules(&txn, folder_id, patterns).await?;

    let mut active: nas_cfg_folder::ActiveModel = folder.into();
    active.rules_version = Set(version);
    active.rules_backup_version = Set(version);
    active.include_all = Set(boolean::YES);
    active.include_cats = Set(None);
    active.include_exts = Set(None);
    active.include_docs = Set(None);
    active.include_dirs = Set(None);
    active.exclude_cats = Set(None);
    active.exclude_exts = Set(None);
    active.exclude_docs = Set(None);
    active.exclude_dirs = Set(None);
    active.update(&txn).await?;
    txn.commit().await?;

    Ok(())
}

/// 本地规则版本高于备份版本时为脏，需要补备份。
pub async fn has_pending_backup(conn: &DatabaseConnection) -> Result<Vec<i64>, DbErr> {
    let folders = nas_cfg_folder::Entity::find().all(conn).await?;
    Ok(folders
        .into_iter()
        .filter(|item| item.rules_version > item.rules_backup_version)
        .map(|item| item.id)
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::schema::{
        ensure_version_table, remove_test_database, setup_schema, write_db_version,
    };
    use crate::db::sync_log::get_sync_folder;
    use sea_orm::{Database, Schema};

    #[tokio::test]
    async fn migrates_legacy_folder_fields_into_rules_table() {
        let path = std::env::temp_dir().join(format!("nas-rules-migrate-{}.db", next_id()));
        let url = format!("sqlite://{}?mode=rwc", path.to_string_lossy());
        let conn = Database::connect(&url).await.expect("open temp database");
        ensure_version_table(&conn).await.expect("version table");

        let backend = conn.get_database_backend();
        let schema = Schema::new(backend);
        conn.execute(backend.build(&schema.create_table_from_entity(nas_cfg_folder::Entity)))
            .await
            .expect("folder table");
        write_db_version(&conn, 21, "2026-12-01")
            .await
            .expect("legacy version");

        nas_cfg_folder::ActiveModel {
            id: Set(9),
            terminal_id: Set(1),
            name: Set("旧目录".to_string()),
            local_path: Set("nas:/photos".to_string()),
            remote_node: Set(4),
            remote_path: Set("/Devices/photos".to_string()),
            sync: Set(3),
            inc: Set(1),
            css: Set(3),
            dss: Set(2),
            feq_type: Set(1),
            feq_qty: Set(0),
            feq_unit: Set(0),
            last_time: Set(0),
            next_time: Set(0),
            auto_clean: Set(1),
            keep_days: Set(0),
            include_all: Set(1),
            include_cats: Set(None),
            include_exts: Set(Some(r#"[".tmp"]"#.to_string())),
            include_docs: Set(Some("thumbs.db".to_string())),
            include_dirs: Set(Some("build".to_string())),
            exclude_cats: Set(None),
            exclude_exts: Set(None),
            exclude_docs: Set(None),
            exclude_dirs: Set(None),
            min_size: Set(0),
            max_size: Set(0),
            rules_version: Set(0),
            rules_backup_version: Set(0),
            watch: Set(1),
            res_id: Set(0),
            log_id: Set(0),
            error_code: Set(0),
            error_message: Set(None),
            row_status: Set(1),
            update_time: Set(1),
            create_time: Set(1),
        }
        .insert(&conn)
        .await
        .expect("legacy folder");

        setup_schema(&conn, &path).await.expect("upgrade schema");

        assert_eq!(
            rules_text(&conn, 9).await.expect("migrated rules"),
            "*\n!**/\n!*.tmp\n!thumbs.db\n!**/build/**"
        );
        let folder = get_sync_folder(&conn, 9)
            .await
            .expect("read folder")
            .expect("folder exists");
        assert_eq!(folder.include_all, boolean::YES);
        for value in [
            &folder.include_cats,
            &folder.include_exts,
            &folder.include_docs,
            &folder.include_dirs,
            &folder.exclude_cats,
            &folder.exclude_exts,
            &folder.exclude_docs,
            &folder.exclude_dirs,
        ] {
            assert!(value.as_deref().map_or(true, str::is_empty));
        }
        assert_eq!(folder.rules_version, 1);
        assert_eq!(folder.rules_backup_version, 0);

        // 再次启动不会重复迁移或覆盖用户后续修改的规则。
        setup_schema(&conn, &path).await.expect("recheck schema");
        assert_eq!(rules_text(&conn, 9).await.expect("rules"), "*\n!**/\n!*.tmp\n!thumbs.db\n!**/build/**");
        let folder = get_sync_folder(&conn, 9)
            .await
            .expect("read folder")
            .expect("folder exists");
        assert_eq!(folder.rules_version, 1);

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
