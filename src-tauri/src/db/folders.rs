use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectionTrait, DatabaseConnection, DbErr, EntityTrait,
    QueryFilter, Set, Statement, TransactionTrait,
};
use crate::sync::model::{row_status, watch};

use super::entities::{nas_cfg_config, nas_cfg_folder};
use super::{next_id, now_millis};

// =================== Folder Mapping ===================

pub async fn list_folders(conn: &DatabaseConnection) -> Result<Vec<nas_cfg_config::Model>, DbErr> {
    nas_cfg_config::Entity::find().all(conn).await
}

/// 用服务端初始化结果重建本地目录映射。
pub async fn replace_folders(
    conn: &DatabaseConnection,
    items: &[(String, String)],
) -> Result<(), DbErr> {
    // 先清后插必须同事务，否则中途失败会丢掉整张映射表。
    let tx = conn.begin().await?;
    nas_cfg_config::Entity::delete_many().exec(&tx).await?;

    for (key, value) in items {
        nas_cfg_config::ActiveModel {
            id: Set(next_id()),
            key: Set(key.clone()),
            value: Set(value.clone()),
        }
        .insert(&tx)
        .await?;
    }
    tx.commit().await?;

    Ok(())
}

// =================== Sync Folder Mapping ===================

pub async fn list_sync_folders(
    conn: &DatabaseConnection,
    terminal_id: i64,
) -> Result<Vec<nas_cfg_folder::Model>, DbErr> {
    let mut items = nas_cfg_folder::Entity::find()
        .filter(nas_cfg_folder::Column::TerminalId.eq(terminal_id))
        .filter(nas_cfg_folder::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await?;
    items.sort_by_key(|item| item.id);

    Ok(items)
}

/// 目录映射的可编辑字段，JSON 列表以文本存储，与旧库一致。
pub struct SyncFolderInput {
    pub id: Option<i64>,
    /// 新建时的初始运行状态（仅插入生效）：STOPPED 表示建好但等用户确认后再启动；None 为未运行。
    pub watch: Option<i32>,
    /// 远端根目录编号，由服务端解析后回写。
    pub res_id: i64,
    pub name: String,
    pub local_path: String,
    pub remote_node: i32,
    pub remote_path: String,
    pub sync: i32,
    pub inc: i32,
    pub css: i32,
    pub dss: i32,
    pub feq_type: i32,
    pub feq_qty: i32,
    pub feq_unit: i32,
    pub auto_clean: i32,
    pub keep_days: i32,
    pub include_all: i32,
    pub include_cats: Option<String>,
    pub include_exts: Option<String>,
    pub include_docs: Option<String>,
    pub include_dirs: Option<String>,
    pub exclude_cats: Option<String>,
    pub exclude_exts: Option<String>,
    pub exclude_docs: Option<String>,
    pub exclude_dirs: Option<String>,
    pub min_size: i64,
    pub max_size: i64,
}

/// 新增或更新目录映射，返回记录编号。
pub async fn save_sync_folder(
    conn: &DatabaseConnection,
    terminal_id: i64,
    input: SyncFolderInput,
) -> Result<i64, DbErr> {
    let time = now_millis();
    let id = input.id;

    if let Some(id) = id {
        if let Some(existing) = nas_cfg_folder::Entity::find_by_id(id).one(conn).await? {
            let mut model: nas_cfg_folder::ActiveModel = existing.into();
            model.res_id = Set(input.res_id);
            model.name = Set(input.name.clone());
            model.local_path = Set(input.local_path.clone());
            model.remote_node = Set(input.remote_node);
            model.remote_path = Set(input.remote_path.clone());
            model.sync = Set(input.sync);
            model.inc = Set(input.inc);
            model.css = Set(input.css);
            model.dss = Set(input.dss);
            model.feq_type = Set(input.feq_type);
            model.feq_qty = Set(input.feq_qty);
            model.feq_unit = Set(input.feq_unit);
            model.auto_clean = Set(input.auto_clean);
            model.keep_days = Set(input.keep_days);
            model.include_all = Set(input.include_all);
            model.include_cats = Set(input.include_cats.clone());
            model.include_exts = Set(input.include_exts.clone());
            model.include_docs = Set(input.include_docs.clone());
            model.include_dirs = Set(input.include_dirs.clone());
            model.exclude_cats = Set(input.exclude_cats.clone());
            model.exclude_exts = Set(input.exclude_exts.clone());
            model.exclude_docs = Set(input.exclude_docs.clone());
            model.exclude_dirs = Set(input.exclude_dirs.clone());
            model.min_size = Set(input.min_size);
            model.max_size = Set(input.max_size);
            model.update_time = Set(time);
            model.update(conn).await?;

            return Ok(id);
        }
    }

    let model = nas_cfg_folder::ActiveModel {
        id: Set(id.unwrap_or_else(next_id)),
        terminal_id: Set(terminal_id),
        res_id: Set(input.res_id),
        name: Set(input.name),
        local_path: Set(input.local_path),
        remote_node: Set(input.remote_node),
        remote_path: Set(input.remote_path),
        sync: Set(input.sync),
        inc: Set(input.inc),
        css: Set(input.css),
        dss: Set(input.dss),
        feq_type: Set(input.feq_type),
        feq_qty: Set(input.feq_qty),
        feq_unit: Set(input.feq_unit),
        last_time: Set(0),
        next_time: Set(0),
        auto_clean: Set(input.auto_clean),
        keep_days: Set(input.keep_days),
        include_all: Set(input.include_all),
        include_cats: Set(input.include_cats),
        include_exts: Set(input.include_exts),
        include_docs: Set(input.include_docs),
        include_dirs: Set(input.include_dirs),
        exclude_cats: Set(input.exclude_cats),
        exclude_exts: Set(input.exclude_exts),
        exclude_docs: Set(input.exclude_docs),
        exclude_dirs: Set(input.exclude_dirs),
        min_size: Set(input.min_size),
        max_size: Set(input.max_size),
        rules_version: Set(0),
        rules_backup_version: Set(0),
        // 监控状态是运行时状态，只在新建时给出初值：默认未运行，批量添加 / 恢复传 STOPPED。
        watch: Set(input
            .watch
            .filter(|value| matches!(*value, watch::IDLE | watch::STOPPED))
            .unwrap_or(watch::IDLE)),
        log_id: Set(0),
        error_code: Set(0),
        error_message: Set(None),
        row_status: Set(row_status::ENABLED),
        update_time: Set(time),
        create_time: Set(time),
    };
    let saved = model.insert(conn).await?;

    Ok(saved.id)
}

pub async fn set_sync_folder_enabled(
    conn: &DatabaseConnection,
    id: i64,
    enabled: bool,
) -> Result<(), DbErr> {
    let existing = nas_cfg_folder::Entity::find_by_id(id)
        .one(conn)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("目录映射不存在: {id}")))?;

    let mut model: nas_cfg_folder::ActiveModel = existing.into();
    model.row_status = Set(if enabled {
        row_status::ENABLED
    } else {
        row_status::DISABLED
    });
    model.update_time = Set(now_millis());
    model.update(conn).await?;

    Ok(())
}

pub async fn delete_sync_folder(conn: &DatabaseConnection, id: i64) -> Result<(), DbErr> {
    nas_cfg_folder::Entity::delete_by_id(id).exec(conn).await?;

    Ok(())
}

// =================== Folder Runtime ===================

pub async fn set_folder_watch(
    conn: &DatabaseConnection,
    id: i64,
    watch: i32,
) -> Result<(), DbErr> {
    let model = nas_cfg_folder::ActiveModel {
        id: Set(id),
        watch: Set(watch),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_folder_res_id(
    conn: &DatabaseConnection,
    id: i64,
    res_id: i64,
) -> Result<(), DbErr> {
    let model = nas_cfg_folder::ActiveModel {
        id: Set(id),
        res_id: Set(res_id),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

/// 把本地目录配置改用服务端编号，并同步迁移关联记录。
pub async fn adopt_sync_folder_ids(
    conn: &DatabaseConnection,
    local_id: i64,
    server_id: i64,
    res_id: i64,
) -> Result<(), DbErr> {
    if local_id == server_id {
        return set_folder_res_id(conn, server_id, res_id).await;
    }

    // 服务端编号已在本地存在时，本地记录属于重复配置，直接删除。
    if nas_cfg_folder::Entity::find_by_id(server_id)
        .one(conn)
        .await?
        .is_some()
    {
        delete_sync_folder(conn, local_id).await?;
        return set_folder_res_id(conn, server_id, res_id).await;
    }

    let backend = conn.get_database_backend();
    let tx = conn.begin().await?;
    for (table, column) in [
        ("nas_cfg_folder", "id"),
        ("nas_log_file", "folder_id"),
        ("nas_res_file", "folder_id"),
    ] {
        tx.execute(Statement::from_sql_and_values(
            backend,
            format!("UPDATE {table} SET {column} = ? WHERE {column} = ?"),
            [server_id.into(), local_id.into()],
        ))
        .await?;
    }
    tx.execute(Statement::from_sql_and_values(
        backend,
        "UPDATE nas_cfg_folder SET res_id = ? WHERE id = ?",
        [res_id.into(), server_id.into()],
    ))
    .await?;
    tx.commit().await?;

    Ok(())
}

pub async fn set_folder_log_id(
    conn: &DatabaseConnection,
    id: i64,
    log_id: i64,
) -> Result<(), DbErr> {
    let model = nas_cfg_folder::ActiveModel {
        id: Set(id),
        log_id: Set(log_id),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

/// 一次调度成功：清空错误并更新调度时间，合并为一条 UPDATE。
/// 实时目录每秒都会走到这里，拆成两条只会平白多一倍写操作。
pub async fn set_folder_ok(
    conn: &DatabaseConnection,
    id: i64,
    last_time: i64,
    next_time: i64,
) -> Result<(), DbErr> {
    let model = nas_cfg_folder::ActiveModel {
        id: Set(id),
        error_code: Set(0),
        error_message: Set(None),
        last_time: Set(last_time),
        next_time: Set(next_time),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_folder_error(
    conn: &DatabaseConnection,
    id: i64,
    code: i32,
    message: Option<&str>,
) -> Result<(), DbErr> {
    let model = nas_cfg_folder::ActiveModel {
        id: Set(id),
        error_code: Set(code),
        error_message: Set(message.map(|text| text.to_string())),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}
