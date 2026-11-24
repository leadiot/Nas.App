use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, Database, DatabaseConnection, DbErr,
    EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Schema, Set, Statement,
    TransactionTrait,
};
use crate::sync::model::{
    file_type, gtd_handle, gtd_notice, gtd_priority, gtd_remind, gtd_sync, handle, kind,
    legacy_handle, note_handle, result, row_delete, row_status, scan, watch, DEFAULT_VER, MAX_RETRY,
    NORMAL_ID, VIRTUAL_TAG,
};
use std::path::Path;

// =================== Entity Definition ===================

pub mod entity {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "settings")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub key: String,
        pub value: String,
        pub updated_at: DateTimeUtc,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod folder {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasCfgConfigDao 保持一致：id / key / value。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_cfg_config")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub key: String,
        pub value: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod folder_map {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasCfgFolderDao（nas_cfg_folder）字段保持一致，便于直接复用旧库。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_cfg_folder")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub terminal_id: i64,
        pub name: String,
        pub local_path: String,
        /// 远端节点，见 NasNodeEnums：4 设备 / 6 私密 / 7 公共。
        pub remote_node: i32,
        pub remote_path: String,
        /// 同步方向，见 NasSyncEnums。
        pub sync: i32,
        /// 增量同步，见 ScmBoolEnum。
        pub inc: i32,
        /// 冲突策略，见 NasCssEnum。
        pub css: i32,
        /// 删除策略，见 NasDssEnum。
        pub dss: i32,
        /// 周期类型，见 ScmFeqTypeEnum。
        pub feq: i32,
        pub feq_qty: i32,
        pub feq_uom: i32,
        pub last_time: i64,
        pub next_time: i64,
        /// 是否自动清理，见 ScmBoolEnum。
        pub auto_clean: i32,
        pub keep_days: i32,
        /// 是否包含所有类型，见 ScmBoolEnum。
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
        /// 监控状态，见 NasWatchEnums。
        pub watch: i32,
        pub res_id: i64,
        pub log_id: i64,
        pub error_code: i32,
        pub error_message: Option<String>,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod log_file {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasLogFileDao（nas_log_file）字段保持一致，便于直接复用旧库。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_log_file")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub folder_id: i64,
        pub dir_id: i64,
        pub res_id: i64,
        pub name: String,
        pub path: String,
        pub hash: Option<String>,
        pub size: i64,
        pub modify_time: i64,
        /// 文件类型，见 ScmFileTypeEnum：10 目录 / 20 文件。
        #[sea_orm(column_name = "type")]
        pub file_type: i32,
        /// 文档分类，见 ScmFileKindEnum。
        pub kind: i32,
        /// 操作，见 NasOptEnums。
        pub opt: i32,
        /// 方向，见 NasDirEnums。
        pub dir: i32,
        pub src: Option<String>,
        /// 同步状态，见 ScmHandleEnum。
        pub handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub result: i32,
        pub chunk_qty: i32,
        pub retry_qty: i32,
        pub message: Option<String>,
        pub ver: i64,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod res_file {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasResFileDao（nas_res_file）字段保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_res_file")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub folder_id: i64,
        pub dir_id: i64,
        /// 10 目录 / 20 文件。
        #[sea_orm(column_name = "type")]
        pub file_type: i32,
        pub kind: i32,
        pub name: String,
        pub label: String,
        pub path: String,
        pub hash: Option<String>,
        pub size: i64,
        pub modify_time: i64,
        /// 扫描状态，见 NasScanEnum。
        pub scan: i32,
        /// 处理状态，对应 ScmHandleEnum：1 待处理、2 暂停、3 进行中、4 已完成。
        pub handle: i32,
        pub p_delete: i32,
        pub s_delete: i32,
        pub is_delete: i32,
        pub is_conflict: i32,
        pub nas_id: i64,
        pub ver: i64,
        pub row_status: i32,
        pub create_time: i64,
        pub create_user: i64,
        pub update_time: i64,
        pub update_user: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod note {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 本地便签，字段与旧版 NasAppNotesDao（nas_app_notes）保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_notes")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub res_id: String,
        /// 终端类型，见 ScmClientType。
        pub client: i32,
        /// 便签类型，1 表示纯文本。
        pub types: i32,
        pub title: String,
        pub content: Option<String>,
        pub preview: String,
        pub folder: String,
        pub source: Option<String>,
        pub color: i32,
        pub date_created: i64,
        pub date_modified: i64,
        pub reminder_time: i64,
        pub pinned: bool,
        pub archived: bool,
        /// 优先级：0 普通 / 1 重要 / 2 紧急。
        pub priority: i32,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        pub modify_time: i64,
        /// 删除标记，见 ScmRowDeleteEnum。
        pub row_delete: i32,
        pub sync_time: i64,
        /// 同步状态，见旧版 ScmConstats。
        pub sync_handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub sync_result: i32,
        pub sync_message: String,
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod gtd_header {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasAppGtdHeaderDao（nas_gtd_header）字段保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_gtd_header")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 分类编号，当前没有分类接口，固定为 0。
        pub cat_id: i64,
        pub title: String,
        pub remark: Option<String>,
        /// 优先级，见 ScmGtdPriorityEnum：1 最紧急，4 最不重要。
        pub priority: i32,
        /// 提醒，见 ScmGtdRemindEnum。
        pub remind: i32,
        /// 周期表达式。
        pub cron: Option<String>,
        /// 通知方式，见 ScmGtdNoticeEnum。
        pub notice: i32,
        /// 上次执行时间（毫秒）。
        pub last_time: i64,
        /// 下次/截止时间（毫秒）。
        pub next_time: i64,
        /// 任务状态，见 ScmGtdHandleEnum。
        pub handle: i32,
        /// 来源，新建固定为 nas。
        pub source: Option<String>,
        /// 服务端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        /// 删除标记，见 ScmRowDeleteEnum。
        pub row_delete: i32,
        /// 本地修改时间（毫秒）。
        pub modify_time: i64,
        /// 服务端同步基线时间（毫秒）。
        pub sync_time: i64,
        /// 同步状态：1 待同步 / 3 已完成。
        pub sync_handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub sync_result: i32,
        pub sync_message: String,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod gtd_detail {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasAppGtdDetailDao（nas_gtd_detail）字段保持一致，仅本地保存。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_gtd_detail")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub header_id: i64,
        /// 明细时间（毫秒）。
        pub time: i64,
        pub title: Option<String>,
        pub remark: Option<String>,
        pub priority: i32,
        pub remind: i32,
        pub notice: i32,
        /// 任务状态，见 ScmGtdHandleEnum。
        pub handle: i32,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

use entity::{ActiveModel, Entity};

// =================== Connection ===================

/// 初始化本地 SQLite 数据库，并确保基础表存在。
pub async fn init(db_path: &Path) -> Result<DatabaseConnection, DbErr> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| DbErr::Custom(e.to_string()))?;
    }

    let url = format!("sqlite://{}?mode=rwc", db_path.to_string_lossy());
    let conn = Database::connect(&url).await?;
    setup_schema(&conn).await?;

    Ok(conn)
}

async fn table_columns<C>(conn: &C, table: &str) -> Result<Vec<String>, DbErr>
where
    C: ConnectionTrait,
{
    let sql = format!("PRAGMA table_info({table})");
    let rows = conn
        .query_all(Statement::from_string(conn.get_database_backend(), sql))
        .await?;

    Ok(rows
        .into_iter()
        .filter_map(|row| row.try_get::<String>("", "name").ok())
        .collect())
}

async fn drop_table<C>(conn: &C, table: &str)
where
    C: ConnectionTrait,
{
    let sql = format!("DROP TABLE IF EXISTS {table}");
    conn.execute(Statement::from_string(conn.get_database_backend(), sql))
        .await
        .ok();
}

/// 把旧版 SqlSugar 表重建为新实体结构：重命名旧表、按实体建新表、
/// 复制同名字段，新字段使用 0 填充，最后删除旧表。
async fn rebuild_legacy_table(
    conn: &DatabaseConnection,
    table: &str,
    create_stmt: Statement,
) -> Result<(), DbErr> {
    let old_columns = table_columns(conn, table).await?;
    if old_columns.is_empty() {
        return Ok(());
    }

    let txn = conn.begin().await?;
    let legacy = format!("{table}__legacy");

    drop_table(&txn, &legacy).await;
    txn.execute(Statement::from_string(
        txn.get_database_backend(),
        format!("ALTER TABLE \"{table}\" RENAME TO \"{legacy}\""),
    ))
    .await?;
    txn.execute(create_stmt).await?;

    let new_columns = table_columns(&txn, table).await?;
    let quote = |name: &String| format!("\"{name}\"");
    let insert_columns = new_columns.iter().map(quote).collect::<Vec<_>>().join(", ");
    let select_columns = new_columns
        .iter()
        .map(|name| {
            if old_columns.iter().any(|old| old == name) {
                quote(name)
            } else {
                "0".to_string()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");

    txn.execute(Statement::from_string(
        txn.get_database_backend(),
        format!(
            "INSERT INTO \"{table}\" ({insert_columns}) SELECT {select_columns} FROM \"{legacy}\""
        ),
    ))
    .await?;
    drop_table(&txn, &legacy).await;

    txn.commit().await?;
    Ok(())
}

/// 数据库版本标识，与旧版 NasDbHelper 一致。
const DB_KEY: &str = "nas.net";
/// 当前数据库版本号，升级表结构时同步递增。
const DB_VER: i64 = 13;
/// 当前数据库版本日期，与旧版 NasDbHelper 一致。
const DB_VER_DATE: &str = "2026-11-24";

async fn has_table<C>(conn: &C, table: &str) -> Result<bool, DbErr>
where
    C: ConnectionTrait,
{
    let sql =
        format!("SELECT name FROM sqlite_master WHERE type = 'table' AND name = '{table}'");
    Ok(conn
        .query_one(Statement::from_string(conn.get_database_backend(), sql))
        .await?
        .is_some())
}

async fn has_column<C>(conn: &C, table: &str, column: &str) -> Result<bool, DbErr>
where
    C: ConnectionTrait,
{
    if !has_table(conn, table).await? {
        return Ok(false);
    }

    Ok(table_columns(conn, table)
        .await?
        .iter()
        .any(|name| name == column))
}

async fn exec_sql<C>(conn: &C, sql: &str) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    conn.execute(Statement::from_string(conn.get_database_backend(), sql))
        .await?;
    Ok(())
}

async fn rename_table(conn: &DatabaseConnection, from: &str, to: &str) -> Result<(), DbErr> {
    if has_table(conn, from).await? && !has_table(conn, to).await? {
        exec_sql(conn, &format!("ALTER TABLE \"{from}\" RENAME TO \"{to}\"")).await?;
    }
    Ok(())
}

async fn rename_column(
    conn: &DatabaseConnection,
    table: &str,
    from: &str,
    to: &str,
) -> Result<(), DbErr> {
    if has_column(conn, table, from).await? && !has_column(conn, table, to).await? {
        exec_sql(
            conn,
            &format!("ALTER TABLE \"{table}\" RENAME COLUMN \"{from}\" TO \"{to}\""),
        )
        .await?;
    }
    Ok(())
}

async fn add_column(
    conn: &DatabaseConnection,
    table: &str,
    column: &str,
    definition: &str,
) -> Result<(), DbErr> {
    if has_table(conn, table).await? && !has_column(conn, table, column).await? {
        exec_sql(
            conn,
            &format!("ALTER TABLE \"{table}\" ADD COLUMN \"{column}\" {definition}"),
        )
        .await?;
    }
    Ok(())
}

async fn ensure_version_table(conn: &DatabaseConnection) -> Result<(), DbErr> {
    exec_sql(
        conn,
        "CREATE TABLE IF NOT EXISTS [scm_ver] (
            [id] integer NOT NULL PRIMARY KEY,
            [key] varchar(64) NOT NULL,
            [ver] int NOT NULL DEFAULT 0,
            [date] varchar(32) NOT NULL DEFAULT '',
            [update_time] bigint NOT NULL DEFAULT 0,
            [create_time] bigint NOT NULL DEFAULT 0
        )",
    )
    .await
}

async fn read_db_version(conn: &DatabaseConnection) -> Result<Option<i64>, DbErr> {
    let row = conn
        .query_one(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "SELECT [ver] FROM [scm_ver] WHERE [key] = ? ORDER BY [id] DESC LIMIT 1",
            [DB_KEY.into()],
        ))
        .await?;

    Ok(row.and_then(|row| row.try_get::<i64>("", "ver").ok()))
}

async fn write_db_version(conn: &DatabaseConnection, ver: i64, date: &str) -> Result<(), DbErr> {
    let now = chrono::Utc::now().timestamp_millis();
    let existing = conn
        .query_one(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "SELECT [id] FROM [scm_ver] WHERE [key] = ? LIMIT 1",
            [DB_KEY.into()],
        ))
        .await?;

    if existing.is_some() {
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ?, [date] = ?, [update_time] = ? WHERE [key] = ?",
            [ver.into(), date.into(), now.into(), DB_KEY.into()],
        ))
        .await?;
    } else {
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "INSERT INTO [scm_ver] ([id], [key], [ver], [date], [update_time], [create_time]) \
             VALUES (?, ?, ?, ?, ?, ?)",
            [
                next_id().into(),
                DB_KEY.into(),
                ver.into(),
                date.into(),
                now.into(),
                now.into(),
            ],
        ))
        .await?;
    }

    Ok(())
}

/// 按旧版 NasDbHelper.OnUpgrade 的顺序执行结构升级。
async fn upgrade_schema(conn: &DatabaseConnection, from: i64) -> Result<(), DbErr> {
    if from < 1 {
        if has_column(conn, "nas_res_file", "type").await? {
            exec_sql(
                conn,
                "UPDATE nas_res_file SET type = type * 10 WHERE type > 0 AND type < 10",
            )
            .await?;
        }
        if has_column(conn, "nas_log_file", "type").await? {
            exec_sql(
                conn,
                "UPDATE nas_log_file SET type = type * 10 WHERE type > 0 AND type < 10",
            )
            .await?;
        }
    }

    if from < 2 {
        if has_column(conn, "nas_cfg_drive", "folder_id").await? {
            exec_sql(conn, "ALTER TABLE nas_cfg_drive DROP COLUMN folder_id").await?;
        }
        rename_table(conn, "nas_cfg_drive", "nas_cfg_folder").await?;
        rename_column(conn, "nas_cfg_folder", "last_id", "log_id").await?;
        rename_column(conn, "nas_log_file", "drive_id", "folder_id").await?;
        rename_column(conn, "nas_res_file", "drive_id", "folder_id").await?;
    }

    if from < 3 {
        rename_column(conn, "nas_cfg_folder", "dir", "sync").await?;
    }

    if from < 4 {
        rename_column(conn, "nas_cfg_folder", "kinds", "include_cats").await?;
        rename_column(conn, "nas_cfg_folder", "exts", "include_exts").await?;
        rename_column(conn, "nas_cfg_folder", "docs", "include_docs").await?;
        rename_column(conn, "nas_cfg_folder", "dirs", "include_dirs").await?;
    }

    if from < 5 {
        if has_table(conn, "nas_res_file").await? {
            exec_sql(
                conn,
                "UPDATE nas_res_file SET dir_id = 1 WHERE dir_id = 1000000000000000001",
            )
            .await?;
            exec_sql(
                conn,
                "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_path ON nas_res_file (path)",
            )
            .await?;
            exec_sql(
                conn,
                "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_dir_id_name ON nas_res_file (dir_id, name)",
            )
            .await?;
        }
    }

    if from < 6 {
        add_column(conn, "nas_res_file", "label", "varchar(256)").await?;
        if has_column(conn, "nas_res_file", "label").await? {
            exec_sql(
                conn,
                "UPDATE nas_res_file SET label = name WHERE label IS NULL OR label = ''",
            )
            .await?;
        }
    }

    if from < 7 {
        rename_column(conn, "nas_cfg_folder", "all", "include_all").await?;
        rename_column(conn, "nas_cfg_folder", "native_path", "local_path").await?;
    }

    if from < 8 {
        add_column(conn, "nas_cfg_folder", "keep_days", "int DEFAULT 0").await?;
        add_column(conn, "nas_cfg_folder", "auto_clean", "tinyint DEFAULT 0").await?;
    }

    if from < 10 {
        // 文件修改时间统一改为毫秒，历史秒级数据同步换算
        for table in ["nas_res_file", "nas_log_file"] {
            if has_table(conn, table).await? {
                exec_sql(
                    conn,
                    &format!(
                        "UPDATE {table} SET modify_time = modify_time * 1000 \
                         WHERE modify_time > 0 AND modify_time < 10000000000"
                    ),
                )
                .await?;
            }
        }
    }

    if from < 11 {
        // 创建/更新/同步时间统一改为毫秒，历史秒级数据同步换算
        for table in [
            "nas_cfg_config",
            "nas_cfg_folder",
            "nas_log_file",
            "nas_res_file",
            "nas_note",
            "gtd_task",
        ] {
            for column in ["create_time", "update_time"] {
                if has_column(conn, table, column).await? {
                    exec_sql(
                        conn,
                        &format!(
                            "UPDATE {table} SET {column} = {column} * 1000 \
                             WHERE {column} > 0 AND {column} < 10000000000"
                        ),
                    )
                    .await?;
                }
            }
        }
        for column in ["last_time", "next_time"] {
            if has_column(conn, "nas_cfg_folder", column).await? {
                exec_sql(
                    conn,
                    &format!(
                        "UPDATE nas_cfg_folder SET {column} = {column} * 1000 \
                         WHERE {column} > 0 AND {column} < 10000000000"
                    ),
                )
                .await?;
            }
        }
    }

    if from < 12 {
        // 便签表对齐旧版 NasAppNotesDao：nas_note 迁移为 nas_app_notes。
        if has_table(conn, "nas_note").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let stmt = schema.create_table_from_entity(note::Entity);
            conn.execute(backend.build(&stmt)).await.ok();

            let client = crate::platform::client_type();
            exec_sql(
                conn,
                &format!(
                    "INSERT OR REPLACE INTO nas_app_notes (
                        id, res_id, client, types, title, content, preview, folder, source, color,
                        date_created, date_modified, reminder_time, pinned, archived, priority,
                        nas_id, modify_time, row_delete, sync_time, sync_handle, sync_result,
                        sync_message, row_status, create_time, update_time
                    ) SELECT
                        id, '', {client}, types, title, content, summary, 'default', 'nas', 0,
                        create_time, update_time, 0, 0, 0, 0,
                        0, update_time, 1, 0, 1, 0,
                        '', row_status, create_time, update_time
                    FROM nas_note"
                ),
            )
            .await?;
            drop_table(conn, "nas_note").await;
        }
    }

    if from < 13 {
        // 待办表对齐旧版 NasAppGtdHeaderDao / NasAppGtdDetailDao：
        // gtd_task 迁移为 nas_gtd_header，并新增仅本地的 nas_gtd_detail。
        if has_table(conn, "gtd_task").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let header_stmt = schema.create_table_from_entity(gtd_header::Entity);
            conn.execute(backend.build(&header_stmt)).await.ok();
            let detail_stmt = schema.create_table_from_entity(gtd_detail::Entity);
            conn.execute(backend.build(&detail_stmt)).await.ok();

            exec_sql(
                conn,
                "INSERT OR REPLACE INTO nas_gtd_header (
                    id, cat_id, title, remark, priority, remind, cron, notice, last_time,
                    next_time, handle, source, nas_id, row_delete, modify_time, sync_time,
                    sync_handle, sync_result, sync_message, row_status, create_time, update_time
                ) SELECT
                    id, 0, title, content,
                    CASE priority WHEN 3 THEN 1 WHEN 2 THEN 2 WHEN 1 THEN 3 ELSE 4 END,
                    1, NULL, 0,
                    0,
                    CASE WHEN due_date > 0 AND due_date < 10000000000
                         THEN due_date * 1000 ELSE due_date END,
                    CASE status WHEN 1 THEN 2 WHEN 2 THEN 3 ELSE 1 END,
                    'nas', 0, 1, update_time, 0,
                    1, 0, '', row_status, create_time, update_time
                FROM gtd_task",
            )
            .await?;
            drop_table(conn, "gtd_task").await;
        }
    }

    Ok(())
}

async fn setup_schema(conn: &DatabaseConnection) -> Result<(), DbErr> {
    ensure_version_table(conn).await?;

    let version = read_db_version(conn).await?;
    let mut upgraded = false;
    if let Some(version) = version {
        if version < DB_VER {
            upgrade_schema(conn, version).await?;
            upgraded = true;
        }
    }

    ensure_schema(conn).await?;
    // 新库或完成升级后写入版本；版本高于当前程序时不回写，避免覆盖。
    if version.is_none() || upgraded {
        write_db_version(conn, DB_VER, DB_VER_DATE).await?;
    }

    Ok(())
}

/// 校准当前表结构：创建缺失的表、修复旧字段差异并迁移处理状态。
async fn ensure_schema(conn: &DatabaseConnection) -> Result<(), DbErr> {
    let backend = conn.get_database_backend();
    let schema = Schema::new(backend);
    let stmt = schema.create_table_from_entity(Entity);
    let folder_stmt = schema.create_table_from_entity(folder::Entity);
    let folder_map_stmt = schema.create_table_from_entity(folder_map::Entity);
    let log_file_stmt = schema.create_table_from_entity(log_file::Entity);
    let res_file_stmt = schema.create_table_from_entity(res_file::Entity);
    let note_stmt = schema.create_table_from_entity(note::Entity);
    let gtd_header_stmt = schema.create_table_from_entity(gtd_header::Entity);
    let gtd_detail_stmt = schema.create_table_from_entity(gtd_detail::Entity);

    // 早期版本建的表与旧库字段不一致，检测到后直接重建（仅本地配置）。
    if let Ok(columns) = table_columns(conn, "nas_cfg_config").await {
        if !columns.is_empty() && !columns.iter().any(|name| name == "id") {
            drop_table(conn, "nas_cfg_config").await;
        }
    }
    if let Ok(columns) = table_columns(conn, "nas_cfg_folder").await {
        if !columns.is_empty() && !columns.iter().any(|name| name == "remote_node") {
            drop_table(conn, "nas_cfg_folder").await;
        }
    }
    if let Ok(columns) = table_columns(conn, "nas_log_file").await {
        if !columns.is_empty() && !columns.iter().any(|name| name == "folder_id") {
            drop_table(conn, "nas_log_file").await;
        }
    }
    if let Ok(columns) = table_columns(conn, "nas_res_file").await {
        if !columns.is_empty() && !columns.iter().any(|name| name == "folder_id") {
            drop_table(conn, "nas_res_file").await;
        }
    }

    // 旧版客户端表的 hash 为 NOT NULL 且缺少审计字段，导入后按当前实体重建，
    // 保留同名字段数据，新字段以 0 填充，避免后续写入空 hash 失败。
    if let Ok(columns) = table_columns(conn, "nas_res_file").await {
        if !columns.is_empty() && !columns.iter().any(|name| name == "create_user") {
            rebuild_legacy_table(conn, "nas_res_file", backend.build(&res_file_stmt)).await?;
            rebuild_legacy_table(conn, "nas_log_file", backend.build(&log_file_stmt)).await?;
        }
    }

    // 表已存在时忽略错误，后续可用迁移工具替代。
    conn.execute(backend.build(&stmt)).await.ok();
    conn.execute(backend.build(&folder_stmt)).await.ok();
    conn.execute(backend.build(&folder_map_stmt)).await.ok();
    conn.execute(backend.build(&log_file_stmt)).await.ok();
    conn.execute(backend.build(&res_file_stmt)).await.ok();
    conn.execute(backend.build(&note_stmt)).await.ok();
    conn.execute(backend.build(&gtd_header_stmt)).await.ok();
    conn.execute(backend.build(&gtd_detail_stmt)).await.ok();

    // 早期版本把处理状态写成 10/20/30，按原客户端枚举迁移为 1/3/4。
    for (from, to) in [
        (legacy_handle::TODO, handle::PENDING),
        (legacy_handle::DOING, handle::RUNNING),
        (legacy_handle::DONE, handle::DONE),
    ] {
        conn.execute(Statement::from_sql_and_values(
            backend,
            "UPDATE nas_log_file SET handle = ? WHERE handle = ?",
            [to.into(), from.into()],
        ))
        .await
        .ok();
    }

    Ok(())
}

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

// =================== Folder Mapping ===================

/// 与旧库一致的雪花风格编号，保证 id > 1000。
fn next_id() -> i64 {
    chrono::Utc::now().timestamp_micros()
}

pub fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub async fn list_folders(conn: &DatabaseConnection) -> Result<Vec<folder::Model>, DbErr> {
    folder::Entity::find().all(conn).await
}

/// 用服务端初始化结果重建本地目录映射。
pub async fn replace_folders(
    conn: &DatabaseConnection,
    items: &[(String, String)],
) -> Result<(), DbErr> {
    folder::Entity::delete_many().exec(conn).await?;

    for (key, value) in items {
        folder::ActiveModel {
            id: Set(next_id()),
            key: Set(key.clone()),
            value: Set(value.clone()),
        }
        .insert(conn)
        .await?;
    }

    Ok(())
}

// =================== Sync Folder Mapping ===================

pub async fn list_sync_folders(
    conn: &DatabaseConnection,
    terminal_id: i64,
) -> Result<Vec<folder_map::Model>, DbErr> {
    let mut items = folder_map::Entity::find()
        .filter(folder_map::Column::TerminalId.eq(terminal_id))
        .filter(folder_map::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await?;
    items.sort_by_key(|item| item.id);

    Ok(items)
}

/// 目录映射的可编辑字段，JSON 列表以文本存储，与旧库一致。
pub struct SyncFolderInput {
    pub id: Option<i64>,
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
    pub feq: i32,
    pub feq_qty: i32,
    pub feq_uom: i32,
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
        if let Some(existing) = folder_map::Entity::find_by_id(id).one(conn).await? {
            let mut model: folder_map::ActiveModel = existing.into();
            model.res_id = Set(input.res_id);
            model.name = Set(input.name.clone());
            model.local_path = Set(input.local_path.clone());
            model.remote_node = Set(input.remote_node);
            model.remote_path = Set(input.remote_path.clone());
            model.sync = Set(input.sync);
            model.inc = Set(input.inc);
            model.css = Set(input.css);
            model.dss = Set(input.dss);
            model.feq = Set(input.feq);
            model.feq_qty = Set(input.feq_qty);
            model.feq_uom = Set(input.feq_uom);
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

    let model = folder_map::ActiveModel {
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
        feq: Set(input.feq),
        feq_qty: Set(input.feq_qty),
        feq_uom: Set(input.feq_uom),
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
        // 监控状态为运行时状态，新建时置为未运行。
        watch: Set(watch::IDLE),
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
    let existing = folder_map::Entity::find_by_id(id)
        .one(conn)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("目录映射不存在: {id}")))?;

    let mut model: folder_map::ActiveModel = existing.into();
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
    folder_map::Entity::delete_by_id(id).exec(conn).await?;

    Ok(())
}

// =================== Sync Log ===================

/// 同步日志查询条件，与旧版 ListLogFileDaoByPage 一致。
pub struct LogFilter {
    pub folder_id: Option<i64>,
    pub dir: Option<i32>,
    pub opt: Option<i32>,
    pub handle: Option<i32>,
    pub result: Option<i32>,
    pub keyword: Option<String>,
}

/// 分页查询同步日志，按 id 倒序。
pub async fn list_sync_logs(
    conn: &DatabaseConnection,
    filter: &LogFilter,
    page: u32,
    limit: u32,
) -> Result<(Vec<log_file::Model>, u64), DbErr> {
    let mut query = log_file::Entity::find();

    if let Some(folder_id) = filter.folder_id {
        query = query.filter(log_file::Column::FolderId.eq(folder_id));
    }
    if let Some(dir) = filter.dir {
        query = query.filter(log_file::Column::Dir.eq(dir));
    }
    if let Some(opt) = filter.opt {
        query = query.filter(log_file::Column::Opt.eq(opt));
    }
    if let Some(handle) = filter.handle {
        query = query.filter(log_file::Column::Handle.eq(handle));
    }
    if let Some(result) = filter.result {
        query = query.filter(log_file::Column::Result.eq(result));
    }
    if let Some(keyword) = &filter.keyword {
        let keyword = keyword.trim();
        if !keyword.is_empty() {
            query = query.filter(log_file::Column::Name.contains(keyword));
        }
    }

    let total = query.clone().count(conn).await?;
    let page = page.max(1);
    let limit = limit.clamp(1, 200);
    let items = query
        .order_by_desc(log_file::Column::Id)
        .offset(((page - 1) as u64) * (limit as u64))
        .limit(limit as u64)
        .all(conn)
        .await?;

    Ok((items, total))
}

pub async fn delete_sync_logs(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    if ids.is_empty() {
        return Ok(0);
    }

    let result = log_file::Entity::delete_many()
        .filter(log_file::Column::Id.is_in(ids.to_vec()))
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

/// 清理同步日志：keep_days 为空时清空全部，否则清理指定天数之前的记录。
pub async fn clear_sync_logs(
    conn: &DatabaseConnection,
    keep_days: Option<i32>,
) -> Result<u64, DbErr> {
    let mut query = log_file::Entity::delete_many();

    if let Some(days) = keep_days {
        let days = days.clamp(1, 3650) as i64;
        let before = now_millis() - days * 86_400_000;
        query = query.filter(log_file::Column::CreateTime.lt(before));
    }

    let result = query.exec(conn).await?;

    Ok(result.rows_affected)
}

/// 将选中日志重置为待处理，供同步引擎重新消费。
pub async fn retry_sync_logs(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut updated = 0;
    let time = now_millis();

    for id in ids {
        let Some(existing) = log_file::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        let mut model: log_file::ActiveModel = existing.into();
        model.handle = Set(handle::PENDING);
        model.result = Set(result::NONE);
        model.retry_qty = Set(0);
        model.message = Set(None);
        model.update_time = Set(time);
        model.update(conn).await?;
        updated += 1;
    }

    Ok(updated)
}

// =================== Sync Resources ===================

pub fn now() -> i64 {
    now_millis()
}

pub async fn get_sync_folder(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<folder_map::Model>, DbErr> {
    folder_map::Entity::find_by_id(id).one(conn).await
}

/// 查询目录配置的虚拟根目录记录（path = nas:/）。
pub async fn get_root_res(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Option<res_file::Model>, DbErr> {
    res_file::Entity::find()
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::Path.eq(VIRTUAL_TAG))
        .filter(res_file::Column::FileType.eq(file_type::DIR))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

/// 确保根目录记录存在，nas_id 为远端根目录编号。
pub async fn ensure_root_res(
    conn: &DatabaseConnection,
    folder_id: i64,
    name: &str,
    nas_id: i64,
) -> Result<res_file::Model, DbErr> {
    if let Some(model) = get_root_res(conn, folder_id).await? {
        if model.nas_id != nas_id && nas_id > 0 {
            set_res_nas_id(conn, model.id, nas_id).await?;
            return Ok(res_file::Model { nas_id, ..model });
        }
        return Ok(model);
    }

    let time = now_millis();
    let model = res_file::ActiveModel {
        id: Set(next_id()),
        folder_id: Set(folder_id),
        dir_id: Set(NORMAL_ID),
        file_type: Set(file_type::DIR),
        kind: Set(kind::NONE),
        name: Set(name.to_string()),
        label: Set(name.to_string()),
        path: Set(VIRTUAL_TAG.to_string()),
        hash: Set(None),
        size: Set(0),
        modify_time: Set(now_millis()),
        scan: Set(scan::NORMAL),
        // 资源登记完成后即为已完成状态。
        handle: Set(handle::DONE),
        p_delete: Set(0),
        s_delete: Set(0),
        is_delete: Set(0),
        is_conflict: Set(0),
        nas_id: Set(nas_id),
        ver: Set(DEFAULT_VER),
        row_status: Set(row_status::ENABLED),
        create_time: Set(time),
        create_user: Set(0),
        update_time: Set(time),
        update_user: Set(0),
    };

    model.insert(conn).await
}

pub async fn find_res_child(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir_id: i64,
    file_type: i32,
    name: &str,
) -> Result<Option<res_file::Model>, DbErr> {
    res_file::Entity::find()
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::DirId.eq(dir_id))
        .filter(res_file::Column::FileType.eq(file_type))
        .filter(res_file::Column::Name.eq(name))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

pub async fn find_res_by_path(
    conn: &DatabaseConnection,
    folder_id: i64,
    path: &str,
) -> Result<Option<res_file::Model>, DbErr> {
    res_file::Entity::find()
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::Path.eq(path))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

pub async fn find_res_by_hash(
    conn: &DatabaseConnection,
    folder_id: i64,
    hash: &str,
) -> Result<Option<res_file::Model>, DbErr> {
    res_file::Entity::find()
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::FileType.eq(file_type::DOC))
        .filter(res_file::Column::Hash.eq(hash))
        .filter(res_file::Column::IsDelete.eq(0))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

pub async fn list_res_children(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir_id: i64,
    file_type: i32,
) -> Result<Vec<res_file::Model>, DbErr> {
    res_file::Entity::find()
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::DirId.eq(dir_id))
        .filter(res_file::Column::FileType.eq(file_type))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await
}

pub async fn list_res_all(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Vec<res_file::Model>, DbErr> {
    res_file::Entity::find()
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await
}

pub async fn list_res_by_scan(
    conn: &DatabaseConnection,
    folder_id: i64,
    scan: i32,
) -> Result<Vec<res_file::Model>, DbErr> {
    res_file::Entity::find()
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::Scan.eq(scan))
        .filter(res_file::Column::IsDelete.eq(0))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(res_file::Column::UpdateTime)
        .all(conn)
        .await
}

pub struct NewResFile {
    pub folder_id: i64,
    pub dir_id: i64,
    pub file_type: i32,
    pub kind: i32,
    pub name: String,
    pub path: String,
    pub hash: Option<String>,
    pub size: i64,
    pub modify_time: i64,
    pub scan: i32,
    pub nas_id: i64,
    pub ver: i64,
}

pub async fn insert_res_file(
    conn: &DatabaseConnection,
    input: NewResFile,
) -> Result<res_file::Model, DbErr> {
    let time = now_millis();
    let model = res_file::ActiveModel {
        id: Set(next_id()),
        folder_id: Set(input.folder_id),
        dir_id: Set(input.dir_id),
        file_type: Set(input.file_type),
        kind: Set(input.kind),
        label: Set(input.name.clone()),
        name: Set(input.name),
        path: Set(input.path),
        hash: Set(input.hash),
        size: Set(input.size),
        modify_time: Set(input.modify_time),
        scan: Set(input.scan),
        // 资源登记完成后即为已完成状态。
        handle: Set(handle::DONE),
        p_delete: Set(0),
        s_delete: Set(0),
        is_delete: Set(0),
        is_conflict: Set(0),
        nas_id: Set(input.nas_id),
        ver: Set(input.ver),
        row_status: Set(row_status::ENABLED),
        create_time: Set(time),
        create_user: Set(0),
        update_time: Set(time),
        update_user: Set(0),
    };

    model.insert(conn).await
}

pub async fn set_res_scan_one(
    conn: &DatabaseConnection,
    id: i64,
    scan: i32,
) -> Result<(), DbErr> {
    let model = res_file::ActiveModel {
        id: Set(id),
        scan: Set(scan),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn reset_res_scan(
    conn: &DatabaseConnection,
    folder_id: i64,
    scan: i32,
) -> Result<(), DbErr> {
    res_file::Entity::update_many()
        .col_expr(res_file::Column::Scan, sea_orm::sea_query::Expr::value(scan))
        .col_expr(
            res_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .exec(conn)
        .await?;

    Ok(())
}

/// 扫描结束后，仍为 Todo 的记录视为本地已删除。
pub async fn todo_to_delete(conn: &DatabaseConnection, folder_id: i64) -> Result<u64, DbErr> {
    let result = res_file::Entity::update_many()
        .col_expr(res_file::Column::Scan, sea_orm::sea_query::Expr::value(scan::DELETE))
        .col_expr(
            res_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(res_file::Column::FolderId.eq(folder_id))
        .filter(res_file::Column::Scan.eq(scan::TODO))
        .filter(res_file::Column::DirId.ne(NORMAL_ID))
        .filter(res_file::Column::RowStatus.ne(row_status::DELETED))
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

pub async fn set_res_meta(
    conn: &DatabaseConnection,
    id: i64,
    size: i64,
    modify_time: i64,
    scan: i32,
) -> Result<(), DbErr> {
    let model = res_file::ActiveModel {
        id: Set(id),
        size: Set(size),
        modify_time: Set(modify_time),
        scan: Set(scan),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_res_hash(
    conn: &DatabaseConnection,
    id: i64,
    hash: &str,
) -> Result<(), DbErr> {
    let model = res_file::ActiveModel {
        id: Set(id),
        hash: Set(Some(hash.to_string())),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_res_nas_id(
    conn: &DatabaseConnection,
    id: i64,
    nas_id: i64,
) -> Result<(), DbErr> {
    let model = res_file::ActiveModel {
        id: Set(id),
        nas_id: Set(nas_id),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_res_parent(
    conn: &DatabaseConnection,
    id: i64,
    parent_id: i64,
    name: &str,
    path: &str,
) -> Result<(), DbErr> {
    let model = res_file::ActiveModel {
        id: Set(id),
        dir_id: Set(parent_id),
        name: Set(name.to_string()),
        label: Set(name.to_string()),
        path: Set(path.to_string()),
        scan: Set(scan::NORMAL),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_res_deleted(
    conn: &DatabaseConnection,
    id: i64,
    deleted: bool,
) -> Result<(), DbErr> {
    let model = res_file::ActiveModel {
        id: Set(id),
        is_delete: Set(if deleted { 1 } else { 0 }),
        s_delete: Set(if deleted { 1 } else { 0 }),
        scan: Set(scan::NORMAL),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn delete_res(conn: &DatabaseConnection, id: i64) -> Result<(), DbErr> {
    res_file::Entity::delete_by_id(id).exec(conn).await?;

    Ok(())
}

// =================== Sync Log Queue ===================

pub struct NewLogFile {
    pub folder_id: i64,
    pub dir_id: i64,
    pub res_id: i64,
    pub name: String,
    pub path: String,
    pub hash: Option<String>,
    pub size: i64,
    pub modify_time: i64,
    pub file_type: i32,
    pub kind: i32,
    pub opt: i32,
    pub dir: i32,
    pub src: Option<String>,
    pub ver: i64,
}

pub async fn insert_log_file(
    conn: &DatabaseConnection,
    input: NewLogFile,
) -> Result<log_file::Model, DbErr> {
    let time = now_millis();
    let model = log_file::ActiveModel {
        id: Set(next_id()),
        folder_id: Set(input.folder_id),
        dir_id: Set(input.dir_id),
        res_id: Set(input.res_id),
        name: Set(input.name),
        path: Set(input.path),
        hash: Set(input.hash),
        size: Set(input.size),
        modify_time: Set(input.modify_time),
        file_type: Set(input.file_type),
        kind: Set(input.kind),
        opt: Set(input.opt),
        dir: Set(input.dir),
        src: Set(input.src),
        handle: Set(handle::PENDING),
        result: Set(result::NONE),
        chunk_qty: Set(0),
        retry_qty: Set(0),
        message: Set(None),
        ver: Set(input.ver),
        row_status: Set(row_status::ENABLED),
        update_time: Set(time),
        create_time: Set(time),
    };

    model.insert(conn).await
}

pub async fn has_pending_log(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir: i32,
    res_id: i64,
    opt: i32,
) -> Result<bool, DbErr> {
    let count = log_file::Entity::find()
        .filter(log_file::Column::FolderId.eq(folder_id))
        .filter(log_file::Column::Dir.eq(dir))
        .filter(log_file::Column::ResId.eq(res_id))
        .filter(log_file::Column::Opt.eq(opt))
        .filter(log_file::Column::Handle.ne(handle::DONE))
        .count(conn)
        .await?;

    Ok(count > 0)
}

pub async fn pending_logs(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir: i32,
    limit: u64,
) -> Result<Vec<log_file::Model>, DbErr> {
    log_file::Entity::find()
        .filter(log_file::Column::FolderId.eq(folder_id))
        .filter(log_file::Column::Dir.eq(dir))
        .filter(log_file::Column::Handle.ne(handle::DONE))
        .order_by_asc(log_file::Column::Id)
        .limit(limit.clamp(1, 200))
        .all(conn)
        .await
}

pub async fn folder_pending_count(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir: i32,
) -> Result<u64, DbErr> {
    log_file::Entity::find()
        .filter(log_file::Column::FolderId.eq(folder_id))
        .filter(log_file::Column::Dir.eq(dir))
        .filter(log_file::Column::Handle.ne(handle::DONE))
        .count(conn)
        .await
}

pub async fn mark_log_doing(conn: &DatabaseConnection, id: i64) -> Result<(), DbErr> {
    let model = log_file::ActiveModel {
        id: Set(id),
        handle: Set(handle::RUNNING),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn success_log_file(conn: &DatabaseConnection, id: i64) -> Result<(), DbErr> {
    let model = log_file::ActiveModel {
        id: Set(id),
        handle: Set(handle::DONE),
        result: Set(result::SUCCESS),
        message: Set(None),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

/// 将日志直接标记为完成，并写入说明信息（如增量同步忽略删除）。
pub async fn complete_log_file(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let model = log_file::ActiveModel {
        id: Set(id),
        handle: Set(handle::DONE),
        result: Set(result::SUCCESS),
        message: Set(Some(message.to_string())),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

/// 失败计数，达到 3 次后置为最终失败。
pub async fn failure_log_file(
    conn: &DatabaseConnection,
    id: i64,
    tag: &str,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = log_file::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let retry = existing.retry_qty + 1;
    let final_failure = retry >= MAX_RETRY;
    let text = if final_failure {
        format!("【{tag}】{message}（重试{retry}次后失败）")
    } else {
        format!("【{tag}】{message}（第{retry}次重试）")
    };

    let mut model: log_file::ActiveModel = existing.into();
    model.retry_qty = Set(retry);
    model.handle = Set(if final_failure {
        handle::DONE
    } else {
        handle::PENDING
    });
    model.result = Set(if final_failure {
        result::FAILURE
    } else {
        result::NONE
    });
    model.message = Set(Some(text));
    model.update_time = Set(now_millis());
    model.update(conn).await?;

    Ok(())
}

// =================== Folder Runtime ===================

pub async fn set_folder_watch(
    conn: &DatabaseConnection,
    id: i64,
    watch: i32,
) -> Result<(), DbErr> {
    let model = folder_map::ActiveModel {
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
    let model = folder_map::ActiveModel {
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
    if folder_map::Entity::find_by_id(server_id)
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
    let model = folder_map::ActiveModel {
        id: Set(id),
        log_id: Set(log_id),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_folder_times(
    conn: &DatabaseConnection,
    id: i64,
    last_time: i64,
    next_time: i64,
) -> Result<(), DbErr> {
    let model = folder_map::ActiveModel {
        id: Set(id),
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
    let model = folder_map::ActiveModel {
        id: Set(id),
        error_code: Set(code),
        error_message: Set(message.map(|text| text.to_string())),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

// =================== Notes ===================

/// 便签的可编辑字段。
pub struct NoteInput {
    pub id: Option<i64>,
    pub title: String,
    pub content: String,
    pub folder: Option<String>,
    pub source: Option<String>,
    pub color: i32,
    pub pinned: bool,
    pub archived: bool,
    pub priority: i32,
    pub reminder_time: i64,
    pub res_id: Option<String>,
}

/// 远端便签落库所需的字段。
pub struct RemoteNote {
    pub nas_id: i64,
    pub client: i32,
    pub types: i32,
    pub title: String,
    pub content: String,
    pub folder: String,
    pub source: String,
    pub color: i32,
    pub date_created: i64,
    pub date_modified: i64,
    pub reminder_time: i64,
    pub pinned: bool,
    pub archived: bool,
    pub priority: i32,
    pub res_id: String,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

/// 生成便签预览：取正文第一行、去掉回车，超过 32 字符时截取前 29 字符加省略号。
fn note_preview(content: &str) -> String {
    let first_line = content
        .split('\n')
        .next()
        .unwrap_or_default()
        .replace('\r', "");
    if first_line.chars().count() > 32 {
        first_line.chars().take(29).collect::<String>() + "…"
    } else {
        first_line
    }
}

fn note_folder(value: Option<&str>) -> String {
    let text = value.unwrap_or_default().trim();
    if text.is_empty() {
        "default".to_string()
    } else {
        text.to_string()
    }
}

fn note_source(value: Option<&str>) -> String {
    let text = value.unwrap_or_default().trim();
    if text.is_empty() {
        "nas".to_string()
    } else {
        text.to_string()
    }
}

fn note_title(value: &str) -> String {
    let text = value.trim();
    if text.is_empty() {
        "无标题笔记".to_string()
    } else {
        text.to_string()
    }
}

pub async fn list_notes(
    conn: &DatabaseConnection,
    keyword: Option<&str>,
) -> Result<Vec<note::Model>, DbErr> {
    let mut query = note::Entity::find()
        .filter(note::Column::RowStatus.ne(row_status::DELETED))
        .filter(note::Column::RowDelete.ne(row_delete::YES))
        .order_by_desc(note::Column::Pinned)
        .order_by_desc(note::Column::DateModified);

    if let Some(keyword) = keyword.map(str::trim).filter(|text| !text.is_empty()) {
        let pattern = format!("%{keyword}%");
        query = query.filter(
            Condition::any()
                .add(note::Column::Title.like(pattern.clone()))
                .add(note::Column::Preview.like(pattern.clone()))
                .add(note::Column::Content.like(pattern)),
        );
    }

    query.all(conn).await
}

pub async fn get_note(conn: &DatabaseConnection, id: i64) -> Result<Option<note::Model>, DbErr> {
    note::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新便签；更新后重置为待同步状态。
pub async fn save_note(
    conn: &DatabaseConnection,
    input: NoteInput,
) -> Result<note::Model, DbErr> {
    let title = note_title(&input.title);
    let preview = note_preview(&input.content);
    let folder = note_folder(input.folder.as_deref());
    let source = note_source(input.source.as_deref());
    let res_id = input.res_id.as_deref().unwrap_or_default().trim().to_string();
    let time = now_millis();

    if let Some(id) = input.id {
        if let Some(existing) = note::Entity::find_by_id(id).one(conn).await? {
            let mut model: note::ActiveModel = existing.into();
            model.title = Set(title);
            model.content = Set(Some(input.content));
            model.preview = Set(preview);
            model.folder = Set(folder);
            model.source = Set(Some(source));
            model.res_id = Set(res_id);
            model.color = Set(input.color);
            model.pinned = Set(input.pinned);
            model.archived = Set(input.archived);
            model.priority = Set(input.priority);
            model.reminder_time = Set(input.reminder_time);
            model.date_modified = Set(time);
            model.modify_time = Set(time);
            model.update_time = Set(time);
            model.sync_handle = Set(note_handle::TODO);
            model.sync_result = Set(result::NONE);
            model.sync_message = Set(String::new());
            model.update(conn).await?;

            return get_note(conn, id)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("便签 {id} 不存在")));
        }
    }

    note::ActiveModel {
        id: Set(next_id()),
        res_id: Set(res_id),
        client: Set(crate::platform::client_type()),
        types: Set(1),
        title: Set(title),
        content: Set(Some(input.content)),
        preview: Set(preview),
        folder: Set(folder),
        source: Set(Some(source)),
        color: Set(input.color),
        date_created: Set(time),
        date_modified: Set(time),
        reminder_time: Set(input.reminder_time),
        pinned: Set(input.pinned),
        archived: Set(input.archived),
        priority: Set(input.priority),
        nas_id: Set(0),
        modify_time: Set(time),
        row_delete: Set(row_delete::NO),
        sync_time: Set(0),
        sync_handle: Set(note_handle::TODO),
        sync_result: Set(result::NONE),
        sync_message: Set(String::new()),
        row_status: Set(row_status::ENABLED),
        create_time: Set(time),
        update_time: Set(time),
    }
    .insert(conn)
    .await
}

/// 删除便签：未上传的物理删除，已上传的标记为待同步的逻辑删除。
pub async fn delete_notes(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut affected = 0u64;

    for id in ids {
        let Some(existing) = note::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            affected += note::Entity::delete_by_id(*id).exec(conn).await?.rows_affected;
            continue;
        }

        let time = now_millis();
        let mut model: note::ActiveModel = existing.into();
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

/// 需要上传的便签（含逻辑删除的记录）。
pub async fn list_notes_todo(conn: &DatabaseConnection) -> Result<Vec<note::Model>, DbErr> {
    note::Entity::find()
        .filter(note::Column::SyncHandle.eq(note_handle::TODO))
        .filter(note::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(note::Column::UpdateTime)
        .all(conn)
        .await
}

pub async fn mark_note_sync_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = note::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: note::ActiveModel = existing.into();
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;

    Ok(())
}

pub async fn mark_note_sync_done(
    conn: &DatabaseConnection,
    id: i64,
    nas_id: i64,
    sync_time: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = note::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: note::ActiveModel = existing.into();
    model.nas_id = Set(nas_id);
    model.sync_time = Set(sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;

    Ok(())
}

/// 落库远端便签：新增或按同步时间覆盖；本地待同步且非强制时保留本地。
pub async fn apply_remote_note(
    conn: &DatabaseConnection,
    remote: &RemoteNote,
    force: bool,
) -> Result<bool, DbErr> {
    let title = note_title(&remote.title);
    let preview = note_preview(&remote.content);
    let folder = note_folder(Some(&remote.folder));
    let source = note_source(Some(&remote.source));
    let now = now_millis();

    let existing = note::Entity::find()
        .filter(note::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        note::ActiveModel {
            id: Set(next_id()),
            res_id: Set(remote.res_id.clone()),
            client: Set(remote.client),
            types: Set(remote.types),
            title: Set(title),
            content: Set(Some(remote.content.clone())),
            preview: Set(preview),
            folder: Set(folder),
            source: Set(Some(source)),
            color: Set(remote.color),
            date_created: Set(remote.date_created),
            date_modified: Set(remote.date_modified),
            reminder_time: Set(remote.reminder_time),
            pinned: Set(remote.pinned),
            archived: Set(remote.archived),
            priority: Set(remote.priority),
            nas_id: Set(remote.nas_id),
            modify_time: Set(remote.modify_time),
            row_delete: Set(remote.row_delete),
            sync_time: Set(remote.sync_time),
            sync_handle: Set(note_handle::DONE),
            sync_result: Set(result::SUCCESS),
            sync_message: Set(String::new()),
            row_status: Set(row_status::ENABLED),
            create_time: Set(now),
            update_time: Set(now),
        }
        .insert(conn)
        .await?;

        return Ok(true);
    };

    if remote.sync_time == local.sync_time {
        return Ok(false);
    }
    if remote.sync_time < local.sync_time
        && local.sync_handle == note_handle::TODO
        && !force
    {
        return Ok(false);
    }

    let mut model: note::ActiveModel = local.into();
    model.client = Set(remote.client);
    model.types = Set(remote.types);
    model.title = Set(title);
    model.content = Set(Some(remote.content.clone()));
    model.preview = Set(preview);
    model.folder = Set(folder);
    model.source = Set(Some(source));
    model.res_id = Set(remote.res_id.clone());
    model.color = Set(remote.color);
    model.date_created = Set(remote.date_created);
    model.date_modified = Set(remote.date_modified);
    model.reminder_time = Set(remote.reminder_time);
    model.pinned = Set(remote.pinned);
    model.archived = Set(remote.archived);
    model.priority = Set(remote.priority);
    model.nas_id = Set(remote.nas_id);
    model.modify_time = Set(remote.modify_time);
    model.row_delete = Set(remote.row_delete);
    model.sync_time = Set(remote.sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(String::new());
    model.row_status = Set(row_status::ENABLED);
    model.update_time = Set(now);
    model.update(conn).await?;

    Ok(true)
}

#[cfg(test)]
mod note_tests {
    use super::*;

    fn note_input(title: &str, content: &str) -> NoteInput {
        NoteInput {
            id: None,
            title: title.to_string(),
            content: content.to_string(),
            folder: None,
            source: None,
            color: 0,
            pinned: false,
            archived: false,
            priority: 0,
            reminder_time: 0,
            res_id: None,
        }
    }

    fn remote_note(nas_id: i64, sync_time: i64, title: &str, content: &str) -> RemoteNote {
        RemoteNote {
            nas_id,
            client: crate::platform::client_type(),
            types: 1,
            title: title.to_string(),
            content: content.to_string(),
            folder: "default".to_string(),
            source: "nas".to_string(),
            color: 0,
            date_created: sync_time,
            date_modified: sync_time,
            reminder_time: 0,
            pinned: false,
            archived: false,
            priority: 0,
            res_id: String::new(),
            row_delete: row_delete::NO,
            modify_time: sync_time,
            sync_time,
        }
    }

    #[test]
    fn preview_takes_first_line_and_limits_length() {
        assert_eq!(note_preview("第一行\r\n第二行"), "第一行");
        assert_eq!(note_preview("短内容"), "短内容");
        assert_eq!(note_preview(&"甲".repeat(40)).chars().count(), 30);
        assert!(note_preview(&"甲".repeat(40)).ends_with('…'));
    }

    #[tokio::test]
    async fn saves_lists_and_deletes_notes() {
        let path = std::env::temp_dir().join(format!("nas-note-test-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_note(&conn, note_input("第一条", "甲".repeat(100).as_str()))
            .await
            .expect("insert note");
        assert_eq!(saved.preview.chars().count(), 30);
        assert_eq!(saved.folder, "default");
        assert_eq!(saved.source.as_deref(), Some("nas"));
        assert_eq!(saved.types, 1);
        assert_eq!(saved.nas_id, 0);
        assert_eq!(saved.row_delete, row_delete::NO);
        assert_eq!(saved.sync_handle, note_handle::TODO);

        let updated = save_note(
            &conn,
            NoteInput {
                id: Some(saved.id),
                title: String::new(),
                content: "修改后的内容".to_string(),
                folder: Some("工作".to_string()),
                source: None,
                color: 0,
                pinned: true,
                archived: true,
                priority: 2,
                reminder_time: 0,
                res_id: None,
            },
        )
        .await
        .expect("update note");
        assert_eq!(updated.title, "无标题笔记");
        assert_eq!(updated.folder, "工作");
        assert!(updated.pinned);
        assert!(updated.archived);
        assert_eq!(updated.priority, 2);
        assert!(updated.date_modified >= saved.date_modified);
        assert_eq!(updated.sync_handle, note_handle::TODO);

        let matched = list_notes(&conn, Some("修改")).await.expect("search");
        assert_eq!(matched.len(), 1);
        assert!(list_notes(&conn, Some("不存在"))
            .await
            .expect("search")
            .is_empty());

        assert_eq!(delete_notes(&conn, &[saved.id]).await.expect("delete"), 1);
        assert!(list_notes(&conn, None).await.expect("list").is_empty());

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn uploaded_note_delete_is_logical() {
        let path = std::env::temp_dir().join(format!("nas-note-delete-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_note(&conn, note_input("待删除", "内容"))
            .await
            .expect("insert note");
        mark_note_sync_done(&conn, saved.id, 7001, 1000, "数据同步完成！")
            .await
            .expect("mark done");

        assert_eq!(delete_notes(&conn, &[saved.id]).await.expect("delete"), 1);
        let row = get_note(&conn, saved.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.row_delete, row_delete::YES);
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert!(list_notes(&conn, None).await.expect("list").is_empty());

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn applies_remote_note_by_sync_time() {
        let path = std::env::temp_dir().join(format!("nas-note-remote-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        assert!(apply_remote_note(&conn, &remote_note(9001, 1000, "远端一", "内容一"), false)
            .await
            .expect("create remote"));
        let rows = list_notes(&conn, None).await.expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].nas_id, 9001);
        assert_eq!(rows[0].preview, "内容一");
        assert_eq!(rows[0].sync_handle, note_handle::DONE);

        // 同步时间相同直接跳过
        assert!(!apply_remote_note(&conn, &remote_note(9001, 1000, "改标题", "改内容"), false)
            .await
            .expect("same sync time"));

        // 本地存在待同步修改时保留本地
        let local = save_note(
            &conn,
            NoteInput {
                id: Some(rows[0].id),
                ..note_input("本地标题", "本地内容")
            },
        )
        .await
        .expect("local edit");
        assert_eq!(local.sync_handle, note_handle::TODO);
        assert!(!apply_remote_note(&conn, &remote_note(9001, 500, "旧远端", "旧内容"), false)
            .await
            .expect("protect local"));
        assert_eq!(
            get_note(&conn, local.id).await.expect("read").expect("kept").title,
            "本地标题"
        );

        // 远端较新时覆盖
        assert!(apply_remote_note(&conn, &remote_note(9001, 2000, "远端二", "内容二"), false)
            .await
            .expect("remote newer"));
        let refreshed = get_note(&conn, local.id).await.expect("read").expect("kept");
        assert_eq!(refreshed.title, "远端二");
        assert_eq!(refreshed.sync_handle, note_handle::DONE);

        // force 时即使远端较旧也覆盖
        assert!(apply_remote_note(&conn, &remote_note(9001, 1500, "服务端", "服务端内容"), true)
            .await
            .expect("force"));
        assert_eq!(
            get_note(&conn, local.id).await.expect("read").expect("kept").title,
            "服务端"
        );

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn migrates_nas_note_to_nas_app_notes() {
        let path = std::env::temp_dir().join(format!("nas-note-migrate-{}.db", next_id()));
        let url = format!("sqlite://{}?mode=rwc", path.to_string_lossy());
        let conn = Database::connect(&url).await.expect("open temp database");
        ensure_version_table(&conn).await.expect("version table");
        exec_sql(
            &conn,
            "CREATE TABLE nas_note (
                id integer NOT NULL PRIMARY KEY,
                types integer NOT NULL DEFAULT 1,
                title varchar(256) NOT NULL DEFAULT '',
                summary text NOT NULL DEFAULT '',
                content text NOT NULL DEFAULT '',
                cat_id bigint NOT NULL DEFAULT 0,
                fav integer NOT NULL DEFAULT 0,
                ver integer NOT NULL DEFAULT 1,
                row_status integer NOT NULL DEFAULT 1,
                update_time bigint NOT NULL DEFAULT 0,
                create_time bigint NOT NULL DEFAULT 0
            )",
        )
        .await
        .expect("legacy table");
        exec_sql(
            &conn,
            "INSERT INTO nas_note (id, types, title, summary, content, update_time, create_time) \
             VALUES (9, 1, '旧标题', '旧摘要', '旧正文', 1700000000000, 1600000000000)",
        )
        .await
        .expect("legacy row");
        write_db_version(&conn, 11, "2026-11-24")
            .await
            .expect("write version");

        setup_schema(&conn).await.expect("upgrade schema");

        assert!(has_table(&conn, "nas_app_notes").await.expect("new table"));
        assert!(!has_table(&conn, "nas_note").await.expect("old table dropped"));

        let row = get_note(&conn, 9)
            .await
            .expect("read note")
            .expect("migrated");
        assert_eq!(row.title, "旧标题");
        assert_eq!(row.content.as_deref(), Some("旧正文"));
        assert_eq!(row.preview, "旧摘要");
        assert_eq!(row.folder, "default");
        assert_eq!(row.source.as_deref(), Some("nas"));
        assert_eq!(row.date_created, 1600000000000);
        assert_eq!(row.date_modified, 1700000000000);
        assert_eq!(row.row_delete, row_delete::NO);
        assert_eq!(row.sync_handle, note_handle::TODO);

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }
}

// =================== GTD ===================

/// 待办头档的可编辑字段。
pub struct GtdHeaderInput {
    pub id: Option<i64>,
    pub title: String,
    pub remark: Option<String>,
    pub priority: i32,
    pub remind: i32,
    pub notice: i32,
    pub cron: Option<String>,
    pub last_time: i64,
    pub next_time: i64,
    pub handle: i32,
}

/// 规范化可选文本：去空白后为空时存 NULL，并限制最大长度。
fn optional_text(value: Option<String>, max: usize) -> Option<String> {
    value
        .map(|text| text.trim().chars().take(max).collect::<String>())
        .filter(|text| !text.is_empty())
}

fn clamp_priority(value: i32) -> i32 {
    value.clamp(gtd_priority::LEVEL_1, gtd_priority::LEVEL_4)
}

fn clamp_remind(value: i32) -> i32 {
    value.clamp(gtd_remind::CLOSE, gtd_remind::OPEN)
}

fn clamp_notice(value: i32) -> i32 {
    value.clamp(gtd_notice::NONE, gtd_notice::ALERT)
}

/// 查询待办头档，按状态、优先级、截止时间排列。
pub async fn list_gtd_headers(
    conn: &DatabaseConnection,
    handle: Option<i32>,
) -> Result<Vec<gtd_header::Model>, DbErr> {
    let mut query = gtd_header::Entity::find()
        .filter(gtd_header::Column::RowStatus.ne(row_status::DELETED))
        .filter(gtd_header::Column::RowDelete.ne(row_delete::YES));

    if let Some(handle) =
        handle.filter(|value| (gtd_handle::TODO..=gtd_handle::DONE).contains(value))
    {
        query = query.filter(gtd_header::Column::Handle.eq(handle));
    }

    query
        .order_by_asc(gtd_header::Column::Handle)
        .order_by_asc(gtd_header::Column::Priority)
        .order_by_asc(gtd_header::Column::NextTime)
        .order_by_desc(gtd_header::Column::Id)
        .all(conn)
        .await
}

pub async fn get_gtd_header(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<gtd_header::Model>, DbErr> {
    gtd_header::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新待办头档，改动后重新进入待同步状态。
pub async fn save_gtd_header(
    conn: &DatabaseConnection,
    input: GtdHeaderInput,
) -> Result<gtd_header::Model, DbErr> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(DbErr::Custom("任务标题不能为空".to_string()));
    }

    let title: String = title.chars().take(256).collect();
    let remark = optional_text(input.remark, 1024);
    let cron = optional_text(input.cron, 128);
    let priority = clamp_priority(input.priority);
    let remind = clamp_remind(input.remind);
    let notice = clamp_notice(input.notice);
    let handle = input.handle.clamp(0, gtd_handle::DONE);
    let last_time = input.last_time.max(0);
    let next_time = input.next_time.max(0);
    let time = now_millis();

    if let Some(id) = input.id {
        if gtd_header::Entity::find_by_id(id).one(conn).await?.is_some() {
            let model = gtd_header::ActiveModel {
                id: Set(id),
                title: Set(title),
                remark: Set(remark),
                priority: Set(priority),
                remind: Set(remind),
                notice: Set(notice),
                cron: Set(cron),
                last_time: Set(last_time),
                next_time: Set(next_time),
                handle: Set(handle),
                modify_time: Set(time),
                update_time: Set(time),
                sync_handle: Set(gtd_sync::TODO),
                sync_result: Set(result::NONE),
                sync_message: Set(String::new()),
                ..Default::default()
            };
            model.update(conn).await?;

            return get_gtd_header(conn, id)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("任务 {id} 不存在")));
        }
    }

    let id = next_id();
    gtd_header::ActiveModel {
        id: Set(id),
        cat_id: Set(0),
        title: Set(title),
        remark: Set(remark),
        priority: Set(priority),
        remind: Set(remind),
        cron: Set(cron),
        notice: Set(notice),
        last_time: Set(last_time),
        next_time: Set(next_time),
        handle: Set(handle),
        source: Set(Some("nas".to_string())),
        nas_id: Set(0),
        row_delete: Set(row_delete::NO),
        modify_time: Set(time),
        sync_time: Set(0),
        sync_handle: Set(gtd_sync::TODO),
        sync_result: Set(result::NONE),
        sync_message: Set(String::new()),
        row_status: Set(row_status::ENABLED),
        create_time: Set(time),
        update_time: Set(time),
    }
    .insert(conn)
    .await
}

/// 删除待办：未上传的物理删除，已上传的标记删除等待同步。
pub async fn delete_gtd_headers(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut affected = 0u64;

    for id in ids {
        let Some(existing) = gtd_header::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            gtd_detail::Entity::delete_many()
                .filter(gtd_detail::Column::HeaderId.eq(*id))
                .exec(conn)
                .await?;
            affected += gtd_header::Entity::delete_by_id(*id).exec(conn).await?.rows_affected;
            continue;
        }

        let time = now_millis();
        let mut model: gtd_header::ActiveModel = existing.into();
        model.row_delete = Set(row_delete::YES);
        model.sync_handle = Set(gtd_sync::TODO);
        model.sync_result = Set(result::NONE);
        model.sync_message = Set(String::new());
        model.modify_time = Set(time);
        model.update_time = Set(time);
        model.update(conn).await?;
        affected += 1;
    }

    Ok(affected)
}

/// 按旧版规则切换任务状态：待办 → 进行中 → 已完成 → 待办。
pub async fn toggle_gtd_handle(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<gtd_header::Model, DbErr> {
    let existing = gtd_header::Entity::find_by_id(id)
        .one(conn)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("任务 {id} 不存在")))?;

    let next = match existing.handle {
        gtd_handle::TODO => gtd_handle::DOING,
        gtd_handle::DOING => gtd_handle::DONE,
        _ => gtd_handle::TODO,
    };

    let time = now_millis();
    gtd_header::ActiveModel {
        id: Set(id),
        handle: Set(next),
        modify_time: Set(time),
        update_time: Set(time),
        sync_handle: Set(gtd_sync::TODO),
        sync_result: Set(result::NONE),
        sync_message: Set(String::new()),
        ..Default::default()
    }
    .update(conn)
    .await?;

    get_gtd_header(conn, id)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("任务 {id} 不存在")))
}

/// 需要上传的待办头档（含逻辑删除的记录）。
pub async fn list_gtd_todo(conn: &DatabaseConnection) -> Result<Vec<gtd_header::Model>, DbErr> {
    gtd_header::Entity::find()
        .filter(gtd_header::Column::SyncHandle.eq(gtd_sync::TODO))
        .filter(gtd_header::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(gtd_header::Column::UpdateTime)
        .all(conn)
        .await
}

pub async fn mark_gtd_sync_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = gtd_header::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: gtd_header::ActiveModel = existing.into();
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;

    Ok(())
}

pub async fn mark_gtd_sync_done(
    conn: &DatabaseConnection,
    id: i64,
    nas_id: i64,
    sync_time: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = gtd_header::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: gtd_header::ActiveModel = existing.into();
    model.nas_id = Set(nas_id);
    model.sync_time = Set(sync_time);
    model.sync_handle = Set(gtd_sync::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;

    Ok(())
}

/// 远端待办落库数据结构。
pub struct RemoteGtd {
    pub nas_id: i64,
    pub cat_id: i64,
    pub title: String,
    pub remark: Option<String>,
    pub priority: i32,
    pub remind: i32,
    pub cron: Option<String>,
    pub notice: i32,
    pub last_time: i64,
    pub next_time: i64,
    pub handle: i32,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

/// 落库远端待办：新增或按同步时间覆盖；本地待同步且非强制时保留本地。
pub async fn apply_remote_gtd(
    conn: &DatabaseConnection,
    remote: &RemoteGtd,
    force: bool,
) -> Result<bool, DbErr> {
    let title: String = {
        let text = remote.title.trim();
        let text = if text.is_empty() { "未命名任务" } else { text };
        text.chars().take(256).collect()
    };
    let remark = optional_text(remote.remark.clone(), 1024);
    let cron = optional_text(remote.cron.clone(), 128);
    let priority = clamp_priority(remote.priority);
    let remind = clamp_remind(remote.remind);
    let notice = clamp_notice(remote.notice);
    let handle = if (gtd_handle::TODO..=gtd_handle::DONE).contains(&remote.handle) {
        remote.handle
    } else {
        gtd_handle::TODO
    };
    let last_time = remote.last_time.max(0);
    let next_time = remote.next_time.max(0);
    let row_delete = if remote.row_delete == row_delete::YES {
        row_delete::YES
    } else {
        row_delete::NO
    };
    let now = now_millis();

    let existing = gtd_header::Entity::find()
        .filter(gtd_header::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        gtd_header::ActiveModel {
            id: Set(next_id()),
            cat_id: Set(remote.cat_id),
            title: Set(title),
            remark: Set(remark),
            priority: Set(priority),
            remind: Set(remind),
            cron: Set(cron),
            notice: Set(notice),
            last_time: Set(last_time),
            next_time: Set(next_time),
            handle: Set(handle),
            source: Set(Some("nas".to_string())),
            nas_id: Set(remote.nas_id),
            row_delete: Set(row_delete),
            modify_time: Set(remote.modify_time),
            sync_time: Set(remote.sync_time),
            sync_handle: Set(gtd_sync::DONE),
            sync_result: Set(result::SUCCESS),
            sync_message: Set(String::new()),
            row_status: Set(row_status::ENABLED),
            create_time: Set(now),
            update_time: Set(now),
        }
        .insert(conn)
        .await?;

        return Ok(true);
    };

    if remote.sync_time == local.sync_time {
        return Ok(false);
    }
    if remote.sync_time < local.sync_time && local.sync_handle == gtd_sync::TODO && !force {
        return Ok(false);
    }

    let mut model: gtd_header::ActiveModel = local.into();
    model.cat_id = Set(remote.cat_id);
    model.title = Set(title);
    model.remark = Set(remark);
    model.priority = Set(priority);
    model.remind = Set(remind);
    model.cron = Set(cron);
    model.notice = Set(notice);
    model.last_time = Set(last_time);
    model.next_time = Set(next_time);
    model.handle = Set(handle);
    model.nas_id = Set(remote.nas_id);
    model.row_delete = Set(row_delete);
    model.modify_time = Set(remote.modify_time);
    model.sync_time = Set(remote.sync_time);
    model.sync_handle = Set(gtd_sync::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(String::new());
    model.update_time = Set(now);
    model.update(conn).await?;

    Ok(true)
}

// =================== GTD Detail ===================

/// 待办明细的可编辑字段。
pub struct GtdDetailInput {
    pub id: Option<i64>,
    pub header_id: i64,
    pub time: i64,
    pub title: Option<String>,
    pub remark: Option<String>,
    pub priority: i32,
    pub remind: i32,
    pub notice: i32,
    pub handle: i32,
}

pub async fn list_gtd_details(
    conn: &DatabaseConnection,
    header_id: i64,
) -> Result<Vec<gtd_detail::Model>, DbErr> {
    gtd_detail::Entity::find()
        .filter(gtd_detail::Column::HeaderId.eq(header_id))
        .filter(gtd_detail::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(gtd_detail::Column::Time)
        .order_by_asc(gtd_detail::Column::Id)
        .all(conn)
        .await
}

pub async fn get_gtd_detail(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<gtd_detail::Model>, DbErr> {
    gtd_detail::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新待办明细，明细仅本地保存。
pub async fn save_gtd_detail(
    conn: &DatabaseConnection,
    input: GtdDetailInput,
) -> Result<gtd_detail::Model, DbErr> {
    let title = optional_text(input.title, 256);
    let remark = optional_text(input.remark, 1024);
    if title.is_none() && remark.is_none() {
        return Err(DbErr::Custom("子任务内容不能为空".to_string()));
    }

    let priority = clamp_priority(input.priority);
    let remind = clamp_remind(input.remind);
    let notice = clamp_notice(input.notice);
    let handle = input.handle.clamp(gtd_handle::TODO, gtd_handle::DONE);
    let time = if input.time > 0 {
        input.time
    } else {
        now_millis()
    };
    let now = now_millis();

    if let Some(id) = input.id {
        if gtd_detail::Entity::find_by_id(id).one(conn).await?.is_some() {
            gtd_detail::ActiveModel {
                id: Set(id),
                title: Set(title),
                remark: Set(remark),
                priority: Set(priority),
                remind: Set(remind),
                notice: Set(notice),
                handle: Set(handle),
                time: Set(time),
                update_time: Set(now),
                ..Default::default()
            }
            .update(conn)
            .await?;

            return get_gtd_detail(conn, id)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("子任务 {id} 不存在")));
        }
    }

    let id = next_id();
    gtd_detail::ActiveModel {
        id: Set(id),
        header_id: Set(input.header_id),
        time: Set(time),
        title: Set(title),
        remark: Set(remark),
        priority: Set(priority),
        remind: Set(remind),
        notice: Set(notice),
        handle: Set(handle),
        row_status: Set(row_status::ENABLED),
        create_time: Set(now),
        update_time: Set(now),
    }
    .insert(conn)
    .await
}

/// 明细仅本地保存，删除直接落到物理删除。
pub async fn delete_gtd_details(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    if ids.is_empty() {
        return Ok(0);
    }

    let result = gtd_detail::Entity::delete_many()
        .filter(gtd_detail::Column::Id.is_in(ids.to_vec()))
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

#[cfg(test)]
mod gtd_task_tests {
    use super::*;

    fn header_input(title: &str, priority: i32, next_time: i64) -> GtdHeaderInput {
        GtdHeaderInput {
            id: None,
            title: title.to_string(),
            remark: Some("备注".to_string()),
            priority,
            remind: gtd_remind::CLOSE,
            notice: gtd_notice::NONE,
            cron: None,
            last_time: 0,
            next_time,
            handle: gtd_handle::TODO,
        }
    }

    fn remote_gtd(nas_id: i64, sync_time: i64, title: &str) -> RemoteGtd {
        RemoteGtd {
            nas_id,
            cat_id: 0,
            title: title.to_string(),
            remark: Some("远端备注".to_string()),
            priority: gtd_priority::LEVEL_2,
            remind: gtd_remind::CLOSE,
            cron: None,
            notice: gtd_notice::NONE,
            last_time: 0,
            next_time: sync_time,
            handle: gtd_handle::TODO,
            row_delete: row_delete::NO,
            modify_time: sync_time,
            sync_time,
        }
    }

    fn detail_input(header_id: i64, title: &str) -> GtdDetailInput {
        GtdDetailInput {
            id: None,
            header_id,
            time: 0,
            title: Some(title.to_string()),
            remark: None,
            priority: gtd_priority::LEVEL_2,
            remind: gtd_remind::CLOSE,
            notice: gtd_notice::NONE,
            handle: gtd_handle::TODO,
        }
    }

    #[tokio::test]
    async fn saves_filters_orders_and_toggles_headers() {
        let path = std::env::temp_dir().join(format!("nas-gtd-test-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let low = save_gtd_header(&conn, header_input("不重要", gtd_priority::LEVEL_4, 200))
            .await
            .expect("insert level4");
        let urgent = save_gtd_header(&conn, header_input("紧急", gtd_priority::LEVEL_1, 300))
            .await
            .expect("insert level1");
        let medium = save_gtd_header(&conn, header_input("次要", gtd_priority::LEVEL_2, 100))
            .await
            .expect("insert level2");

        assert_eq!(low.nas_id, 0);
        assert_eq!(low.row_delete, row_delete::NO);
        assert_eq!(low.sync_handle, gtd_sync::TODO);
        assert_eq!(low.cat_id, 0);
        assert_eq!(low.source.as_deref(), Some("nas"));

        let all = list_gtd_headers(&conn, None).await.expect("list all");
        assert_eq!(
            all.iter().map(|item| item.id).collect::<Vec<_>>(),
            vec![urgent.id, medium.id, low.id]
        );

        let todo = list_gtd_headers(&conn, Some(gtd_handle::TODO))
            .await
            .expect("filter todo");
        assert_eq!(todo.len(), 3);
        assert!(list_gtd_headers(&conn, Some(gtd_handle::DOING))
            .await
            .expect("filter doing")
            .is_empty());

        let toggled = toggle_gtd_handle(&conn, low.id).await.expect("toggle");
        assert_eq!(toggled.handle, gtd_handle::DOING);
        let toggled = toggle_gtd_handle(&conn, low.id).await.expect("toggle");
        assert_eq!(toggled.handle, gtd_handle::DONE);
        let toggled = toggle_gtd_handle(&conn, low.id).await.expect("toggle");
        assert_eq!(toggled.handle, gtd_handle::TODO);

        let updated = save_gtd_header(
            &conn,
            GtdHeaderInput {
                id: Some(medium.id),
                title: "  改期任务  ".to_string(),
                remark: Some("   ".to_string()),
                priority: 9,
                remind: 9,
                notice: 9,
                cron: Some("  ".to_string()),
                last_time: 0,
                next_time: -5,
                handle: 9,
            },
        )
        .await
        .expect("update header");
        assert_eq!(updated.title, "改期任务");
        assert_eq!(updated.remark, None);
        assert_eq!(updated.cron, None);
        assert_eq!(updated.priority, gtd_priority::LEVEL_4);
        assert_eq!(updated.remind, gtd_remind::OPEN);
        assert_eq!(updated.notice, gtd_notice::ALERT);
        assert_eq!(updated.handle, gtd_handle::DONE);
        assert_eq!(updated.next_time, 0);
        assert_eq!(updated.sync_handle, gtd_sync::TODO);

        let empty = GtdHeaderInput {
            id: None,
            title: "   ".to_string(),
            remark: None,
            priority: gtd_priority::LEVEL_1,
            remind: gtd_remind::CLOSE,
            notice: gtd_notice::NONE,
            cron: None,
            last_time: 0,
            next_time: 0,
            handle: gtd_handle::TODO,
        };
        assert!(save_gtd_header(&conn, empty).await.is_err());

        assert_eq!(
            delete_gtd_headers(&conn, &[urgent.id])
                .await
                .expect("delete"),
            1
        );
        assert_eq!(
            list_gtd_headers(&conn, None).await.expect("list").len(),
            2
        );

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn uploaded_header_delete_is_logical() {
        let path = std::env::temp_dir().join(format!("nas-gtd-delete-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_gtd_header(
            &conn,
            header_input("待删除", gtd_priority::LEVEL_2, 0),
        )
        .await
        .expect("insert header");
        let detail = save_gtd_detail(&conn, detail_input(saved.id, "子任务"))
            .await
            .expect("insert detail");
        mark_gtd_sync_done(&conn, saved.id, 7001, 1000, "数据同步完成！")
            .await
            .expect("mark done");

        assert_eq!(
            delete_gtd_headers(&conn, &[saved.id])
                .await
                .expect("delete"),
            1
        );
        let row = get_gtd_header(&conn, saved.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.row_delete, row_delete::YES);
        assert_eq!(row.sync_handle, gtd_sync::TODO);
        assert!(list_gtd_headers(&conn, None)
            .await
            .expect("list")
            .is_empty());
        // 逻辑删除保留明细，等上传完成后再清理
        assert!(get_gtd_detail(&conn, detail.id)
            .await
            .expect("read detail")
            .is_some());

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn applies_remote_gtd_by_sync_time() {
        let path = std::env::temp_dir().join(format!("nas-gtd-remote-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        assert!(
            apply_remote_gtd(&conn, &remote_gtd(9001, 1000, "远端一"), false)
                .await
                .expect("create remote")
        );
        let rows = list_gtd_headers(&conn, None).await.expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].nas_id, 9001);
        assert_eq!(rows[0].title, "远端一");
        assert_eq!(rows[0].sync_handle, gtd_sync::DONE);

        // 同步时间相同直接跳过
        assert!(!apply_remote_gtd(&conn, &remote_gtd(9001, 1000, "改标题"), false)
            .await
            .expect("same sync time"));

        // 本地存在待同步修改时保留本地
        let local = save_gtd_header(
            &conn,
            GtdHeaderInput {
                id: Some(rows[0].id),
                ..header_input("本地标题", gtd_priority::LEVEL_3, 0)
            },
        )
        .await
        .expect("local edit");
        assert_eq!(local.sync_handle, gtd_sync::TODO);
        assert!(!apply_remote_gtd(&conn, &remote_gtd(9001, 500, "旧远端"), false)
            .await
            .expect("protect local"));
        assert_eq!(
            get_gtd_header(&conn, local.id)
                .await
                .expect("read")
                .expect("kept")
                .title,
            "本地标题"
        );

        // 远端较新时覆盖
        assert!(apply_remote_gtd(&conn, &remote_gtd(9001, 2000, "远端二"), false)
            .await
            .expect("remote newer"));
        let refreshed = get_gtd_header(&conn, local.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(refreshed.title, "远端二");
        assert_eq!(refreshed.sync_handle, gtd_sync::DONE);

        // force 时即使远端较旧也覆盖
        assert!(apply_remote_gtd(&conn, &remote_gtd(9001, 1500, "服务端"), true)
            .await
            .expect("force"));
        assert_eq!(
            get_gtd_header(&conn, local.id)
                .await
                .expect("read")
                .expect("kept")
                .title,
            "服务端"
        );

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn manages_details_and_cascades_delete() {
        let path = std::env::temp_dir().join(format!("nas-gtd-detail-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let header = save_gtd_header(
            &conn,
            header_input("带子任务", gtd_priority::LEVEL_2, 0),
        )
        .await
        .expect("insert header");

        let first = save_gtd_detail(&conn, detail_input(header.id, "子任务一"))
            .await
            .expect("insert detail");
        assert_eq!(
            list_gtd_details(&conn, header.id)
                .await
                .expect("list details")
                .len(),
            1
        );

        let updated = save_gtd_detail(
            &conn,
            GtdDetailInput {
                id: Some(first.id),
                title: Some("子任务一（改）".to_string()),
                handle: gtd_handle::DONE,
                ..detail_input(header.id, "子任务一")
            },
        )
        .await
        .expect("update detail");
        assert_eq!(updated.title.as_deref(), Some("子任务一（改）"));
        assert_eq!(updated.handle, gtd_handle::DONE);

        assert!(save_gtd_detail(
            &conn,
            GtdDetailInput {
                title: Some("   ".to_string()),
                ..detail_input(header.id, "子任务一")
            },
        )
        .await
        .is_err());

        assert_eq!(
            delete_gtd_details(&conn, &[first.id])
                .await
                .expect("delete detail"),
            1
        );

        let second = save_gtd_detail(&conn, detail_input(header.id, "子任务二"))
            .await
            .expect("insert detail");
        assert_eq!(
            delete_gtd_headers(&conn, &[header.id])
                .await
                .expect("delete header"),
            1
        );
        assert!(get_gtd_detail(&conn, second.id)
            .await
            .expect("read detail")
            .is_none());

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn migrates_gtd_task_to_nas_gtd_header() {
        let path = std::env::temp_dir().join(format!("nas-gtd-migrate-{}.db", next_id()));
        let url = format!("sqlite://{}?mode=rwc", path.to_string_lossy());
        let conn = Database::connect(&url).await.expect("open temp database");
        ensure_version_table(&conn).await.expect("version table");
        exec_sql(
            &conn,
            "CREATE TABLE gtd_task (
                id integer NOT NULL PRIMARY KEY,
                title varchar(256) NOT NULL DEFAULT '',
                content text,
                status integer NOT NULL DEFAULT 0,
                priority integer NOT NULL DEFAULT 0,
                due_date bigint NOT NULL DEFAULT 0,
                category varchar(64),
                row_status integer NOT NULL DEFAULT 1,
                update_time bigint NOT NULL DEFAULT 0,
                create_time bigint NOT NULL DEFAULT 0
            )",
        )
        .await
        .expect("legacy table");
        exec_sql(
            &conn,
            "INSERT INTO gtd_task (
                id, title, content, status, priority, due_date, category,
                row_status, update_time, create_time
             ) VALUES (5, '旧任务', '旧备注', 2, 3, 100, '工作', 1, 1700000000000,
                1600000000000)",
        )
        .await
        .expect("legacy row");
        write_db_version(&conn, 12, "2026-11-24")
            .await
            .expect("write version");

        setup_schema(&conn).await.expect("upgrade schema");

        assert!(has_table(&conn, "nas_gtd_header").await.expect("new header"));
        assert!(has_table(&conn, "nas_gtd_detail").await.expect("new detail"));
        assert!(!has_table(&conn, "gtd_task").await.expect("old table dropped"));

        let row = get_gtd_header(&conn, 5)
            .await
            .expect("read header")
            .expect("migrated");
        assert_eq!(row.title, "旧任务");
        assert_eq!(row.remark.as_deref(), Some("旧备注"));
        assert_eq!(row.priority, gtd_priority::LEVEL_1);
        assert_eq!(row.handle, gtd_handle::DONE);
        assert_eq!(row.next_time, 100000);
        assert_eq!(row.remind, gtd_remind::CLOSE);
        assert_eq!(row.notice, gtd_notice::NONE);
        assert_eq!(row.source.as_deref(), Some("nas"));
        assert_eq!(row.row_delete, row_delete::NO);
        assert_eq!(row.sync_handle, gtd_sync::TODO);
        assert_eq!(row.modify_time, 1700000000000);

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }
}

#[cfg(test)]
mod version_tests {
    use super::*;

    async fn stored_version(conn: &DatabaseConnection) -> (i64, String) {
        let row = conn
            .query_one(Statement::from_sql_and_values(
                conn.get_database_backend(),
                "SELECT [ver], [date] FROM [scm_ver] WHERE [key] = ?",
                [DB_KEY.into()],
            ))
            .await
            .expect("query version")
            .expect("version exists");
        (
            row.try_get::<i64>("", "ver").expect("read ver"),
            row.try_get::<String>("", "date").expect("read date"),
        )
    }

    #[tokio::test]
    async fn creates_version_for_new_database() {
        let path = std::env::temp_dir().join(format!("nas-ver-new-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        let (ver, date) = stored_version(&conn).await;
        assert_eq!(ver, DB_VER);
        assert_eq!(date, DB_VER_DATE);

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn upgrades_version_seven_database() {
        let path = std::env::temp_dir().join(format!("nas-ver-old-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        // 模拟版本 7：缺少版本 8 新增的字段。
        conn.execute(Statement::from_string(
            conn.get_database_backend(),
            "ALTER TABLE nas_cfg_folder DROP COLUMN keep_days",
        ))
        .await
        .expect("drop keep_days");
        conn.execute(Statement::from_string(
            conn.get_database_backend(),
            "ALTER TABLE nas_cfg_folder DROP COLUMN auto_clean",
        ))
        .await
        .expect("drop auto_clean");
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ? WHERE [key] = ?",
            [7i64.into(), DB_KEY.into()],
        ))
        .await
        .expect("set version");
        conn.close().await.ok();

        let conn = init(&path).await.expect("upgrade database");
        let columns = table_columns(&conn, "nas_cfg_folder")
            .await
            .expect("read folder columns");
        assert!(columns.iter().any(|name| name == "keep_days"));
        assert!(columns.iter().any(|name| name == "auto_clean"));

        let (ver, _) = stored_version(&conn).await;
        assert_eq!(ver, DB_VER);

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }
}

#[cfg(test)]
mod log_tests {
    use super::*;

    #[tokio::test]
    async fn completes_incremental_delete_log_with_message() {
        let path = std::env::temp_dir().join(format!("nas-log-test-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let log = insert_log_file(
            &conn,
            NewLogFile {
                folder_id: 1,
                dir_id: NORMAL_ID,
                res_id: 2,
                name: "a.txt".to_string(),
                path: "/a.txt".to_string(),
                hash: None,
                size: 1,
                modify_time: 1,
                file_type: file_type::DOC,
                kind: kind::NONE,
                opt: crate::sync::model::opt::DELETE,
                dir: crate::sync::model::direction::UPLOAD,
                src: None,
                ver: DEFAULT_VER,
            },
        )
        .await
        .expect("insert log");

        complete_log_file(&conn, log.id, "增量策略下不做同步")
            .await
            .expect("complete log");

        let saved = log_file::Entity::find_by_id(log.id)
            .one(&conn)
            .await
            .expect("query log")
            .expect("log exists");
        assert_eq!(saved.handle, handle::DONE);
        assert_eq!(saved.result, result::SUCCESS);
        assert_eq!(saved.message.as_deref(), Some("增量策略下不做同步"));

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }
}
