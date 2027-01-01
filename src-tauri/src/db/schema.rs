use crate::sync::model::{handle, legacy_handle};
use sea_orm::{
    ConnectOptions, ConnectionTrait, Database, DatabaseConnection, DbErr, Schema, Statement,
    TransactionTrait,
};
use std::path::{Path, PathBuf};

use super::entities::scm_config::Entity;
use super::entities::{
    nas_app_gtd_detail, nas_app_gtd_header, nas_app_contacts, nas_app_music_detail,
    nas_app_music_header, nas_app_notes, nas_app_notes_cat, nas_app_otp, nas_app_sms, nas_cfg_config, nas_cfg_folder,
    nas_cfg_quick_entry, nas_cfg_sync_rule, nas_log_access, nas_log_file, nas_log_search,
    nas_media_cursor, nas_media_item, nas_res_file,
};
use super::next_id;

// =================== Connection ===================

/// 初始化本地 SQLite 数据库，并确保基础表存在。
pub async fn init(db_path: &Path) -> Result<DatabaseConnection, DbErr> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| DbErr::Custom(e.to_string()))?;
    }

    // sqlx 的连接串只认 mode/cache/immutable/vfs，其余 pragma 需要显式下发。
    let url = format!("sqlite://{}?mode=rwc", db_path.to_string_lossy());
    let mut options = ConnectOptions::new(url);
    // 连接级 PRAGMA：WAL 允许读写并发；synchronous=NORMAL 省掉每次提交的 fsync
    // （掉电可能丢最后几个事务，台账可由下一次扫描对账重建）；放大页缓存并让临时表留在内存。
    // sea-orm 的 SQLite 连接池固定为单连接，这里设置的 PRAGMA 对所有语句生效。
    options.map_sqlx_sqlite_opts(|opts| {
        opts.pragma("journal_mode", "WAL")
            .pragma("synchronous", "NORMAL")
            .pragma("cache_size", "-20000")
            .pragma("temp_store", "MEMORY")
    });
    // SQL 语句日志默认关闭：未开 NAS_LOG_SQL 时语句级别为 Off，连事件都不产生；
    // 开启后输出 DEBUG 级别语句，超过阈值的慢查询另以 WARN 标记，便于单独筛出。
    let sql_log = crate::logger::sql_enabled();
    options
        .sqlx_logging_level(if sql_log {
            log::LevelFilter::Debug
        } else {
            log::LevelFilter::Off
        })
        .sqlx_slow_statements_logging_settings(
            if sql_log {
                log::LevelFilter::Warn
            } else {
                log::LevelFilter::Off
            },
            std::time::Duration::from_millis(500),
        );
    let conn = Database::connect(options).await?;
    enable_wal(&conn).await?;
    setup_schema(&conn, db_path).await?;

    Ok(conn)
}

/// WAL 记录在库文件头里，切换一次后对所有后续连接生效，避免多目录并发读写互相阻塞。
/// `busy_timeout` 由 sqlx 默认给出 5 秒，无需在这里再设。
async fn enable_wal(conn: &DatabaseConnection) -> Result<(), DbErr> {
    let row = conn
        .query_one(Statement::from_string(
            conn.get_database_backend(),
            "PRAGMA journal_mode = WAL".to_string(),
        ))
        .await?
        .ok_or_else(|| DbErr::Custom("读取 journal_mode 失败".to_string()))?;
    let mode: String = row.try_get("", "journal_mode").unwrap_or_default();
    if !mode.eq_ignore_ascii_case("wal") {
        crate::logger::warn(
            "数据库",
            format!("WAL 未生效（当前为 {mode}），并发写入可能互相阻塞"),
        );
    }

    Ok(())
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
/// 自身不开事务，由调用方（结构升级）在事务里统一提交。
async fn rebuild_legacy_table<C>(conn: &C, table: &str, create_stmt: Statement) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    let old_columns = table_columns(conn, table).await?;
    if old_columns.is_empty() {
        return Ok(());
    }

    let legacy = format!("{table}__legacy");

    drop_table(conn, &legacy).await;
    conn.execute(Statement::from_string(
        conn.get_database_backend(),
        format!("ALTER TABLE \"{table}\" RENAME TO \"{legacy}\""),
    ))
    .await?;
    conn.execute(create_stmt).await?;

    let new_columns = table_columns(conn, table).await?;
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

    conn.execute(Statement::from_string(
        conn.get_database_backend(),
        format!(
            "INSERT INTO \"{table}\" ({insert_columns}) SELECT {select_columns} FROM \"{legacy}\""
        ),
    ))
    .await?;
    drop_table(conn, &legacy).await;

    Ok(())
}

/// 数据库版本标识，与旧版 NasDbHelper 一致。
const DB_KEY: &str = "nas.net";
/// 当前数据库版本号，升级表结构时同步递增。
const DB_VER: i64 = 35;
/// 当前数据库版本日期，与旧版 NasDbHelper 一致。
const DB_VER_DATE: &str = "2027-01-01";

pub(super) async fn has_table<C>(conn: &C, table: &str) -> Result<bool, DbErr>
where
    C: ConnectionTrait,
{
    let sql = format!("SELECT name FROM sqlite_master WHERE type = 'table' AND name = '{table}'");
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

pub(super) async fn exec_sql<C>(conn: &C, sql: &str) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    conn.execute(Statement::from_string(conn.get_database_backend(), sql))
        .await?;
    Ok(())
}

async fn rename_table<C>(conn: &C, from: &str, to: &str) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    if has_table(conn, from).await? && !has_table(conn, to).await? {
        exec_sql(conn, &format!("ALTER TABLE \"{from}\" RENAME TO \"{to}\"")).await?;
    }
    Ok(())
}

async fn rename_column<C>(conn: &C, table: &str, from: &str, to: &str) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    if has_column(conn, table, from).await? && !has_column(conn, table, to).await? {
        exec_sql(
            conn,
            &format!("ALTER TABLE \"{table}\" RENAME COLUMN \"{from}\" TO \"{to}\""),
        )
        .await?;
    }
    Ok(())
}

async fn add_column<C>(conn: &C, table: &str, column: &str, definition: &str) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    if has_table(conn, table).await? && !has_column(conn, table, column).await? {
        exec_sql(
            conn,
            &format!("ALTER TABLE \"{table}\" ADD COLUMN \"{column}\" {definition}"),
        )
        .await?;
    }
    Ok(())
}

pub(super) async fn ensure_version_table<C>(conn: &C) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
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

async fn read_db_version<C>(conn: &C) -> Result<Option<i64>, DbErr>
where
    C: ConnectionTrait,
{
    let row = conn
        .query_one(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "SELECT [ver] FROM [scm_ver] WHERE [key] = ? ORDER BY [id] DESC LIMIT 1",
            [DB_KEY.into()],
        ))
        .await?;

    Ok(row.and_then(|row| row.try_get::<i64>("", "ver").ok()))
}

pub(super) async fn write_db_version<C>(conn: &C, ver: i64, date: &str) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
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
async fn upgrade_schema<C>(conn: &C, from: i64) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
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
            let stmt = schema.create_table_from_entity(nas_app_notes::Entity);
            conn.execute(backend.build(&stmt)).await.ok();

            let client = crate::platform::client_type();
            exec_sql(
                conn,
                &format!(
                    "INSERT OR REPLACE INTO nas_app_notes (
                        id, source_id, client, types, title, content, preview, folder, cat_id, source, color,
                        date_created, date_modified, reminder_time, pinned, archived, priority,
                        nas_id, modify_time, row_delete, sync_time, sync_handle, sync_result,
                        sync_message, row_status, create_time, update_time
                    ) SELECT
                        id, '', {client}, types, title, content, summary, 'default', 0, 'nas', 0,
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
        // gtd_task 迁移为 nas_app_gtd_header，并新增仅本地的 nas_app_gtd_detail。
        if has_table(conn, "gtd_task").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let header_stmt = schema.create_table_from_entity(nas_app_gtd_header::Entity);
            conn.execute(backend.build(&header_stmt)).await.ok();
            let detail_stmt = schema.create_table_from_entity(nas_app_gtd_detail::Entity);
            conn.execute(backend.build(&detail_stmt)).await.ok();

            exec_sql(
                conn,
                "INSERT OR REPLACE INTO nas_app_gtd_header (
                    id, cat_id, title, remark, criticality, priority, remind, cron, notice, last_time,
                    next_time, handle, source, nas_id, row_delete, modify_time, sync_time,
                    sync_handle, sync_result, sync_message, row_status, create_time, update_time
                ) SELECT
                    id, 0, title, content,
                    CASE priority WHEN 3 THEN 1 WHEN 2 THEN 2 WHEN 1 THEN 3 ELSE 4 END,
                    2, 1, NULL, 0,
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

    if from < 14 {
        // settings 表更名为 scm_config，时间字段改为毫秒并补创建时间。
        rename_table(conn, "settings", "scm_config").await?;
        if has_column(conn, "scm_config", "updated_at").await? {
            add_column(conn, "scm_config", "update_time", "bigint DEFAULT 0").await?;
            exec_sql(
                conn,
                "UPDATE scm_config \
                 SET update_time = COALESCE(CAST(strftime('%s', updated_at) AS INTEGER), 0) * 1000 \
                 WHERE updated_at IS NOT NULL",
            )
            .await?;
            exec_sql(conn, "ALTER TABLE scm_config DROP COLUMN updated_at").await?;
        }
        add_column(conn, "scm_config", "create_time", "bigint DEFAULT 0").await?;

        if has_table(conn, "scm_config").await? {
            let now = super::now_millis();
            exec_sql(
                conn,
                &format!("UPDATE scm_config SET update_time = {now} WHERE update_time = 0"),
            )
            .await?;
            exec_sql(
                conn,
                "UPDATE scm_config SET create_time = update_time WHERE create_time = 0",
            )
            .await?;
        }
    }

    if from < 15 {
        // 索引改由 ensure_indexes 按实际查询形态统一维护，此处清理早期的两条冗余索引。
        exec_sql(conn, "DROP INDEX IF EXISTS IDX_nas_res_file_path").await?;
        exec_sql(conn, "DROP INDEX IF EXISTS IDX_nas_res_file_dir_id_name").await?;
    }

    if from < 16 {
        // 新增本地联系人表，字段对齐 NasAppContactsDao。
        if !has_table(conn, "nas_app_contacts").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let stmt = schema.create_table_from_entity(nas_app_contacts::Entity);
            conn.execute(backend.build(&stmt)).await?;
        }
    }

    if from < 17 {
        // 新增本地短信表，字段对齐 NasAppSmsDao。
        if !has_table(conn, "nas_app_sms").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let stmt = schema.create_table_from_entity(nas_app_sms::Entity);
            conn.execute(backend.build(&stmt)).await?;
        }
    }

    if from < 18 {
        // 新增本地令牌表，字段对齐 NasAppOtpDao。
        if !has_table(conn, "nas_app_otp").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let stmt = schema.create_table_from_entity(nas_app_otp::Entity);
            conn.execute(backend.build(&stmt)).await?;
        }
    }

    if from < 19 && !has_column(conn, "nas_gtd_header", "criticality").await? {
        // 旧版先补低/中/高优先级；直接创建最新表的迁移无需再补旧字段。
        add_column(
            conn,
            "nas_gtd_header",
            "priority_level",
            "integer NOT NULL DEFAULT 2",
        )
        .await?;
    }

    if from < 20 && has_column(conn, "nas_gtd_header", "priority_level").await? {
        // 字段语义统一：criticality 为四档紧要性，priority 为低/中/高优先级。
        rename_column(conn, "nas_gtd_header", "priority", "criticality").await?;
        rename_column(conn, "nas_gtd_header", "priority_level", "priority").await?;
    }

    if from < 21 {
        // 旧版客户端表的 hash 为 NOT NULL，且带 create_user / update_user 审计字段；
        // 按当前实体重建，保留同名字段数据，新字段以 0 填充，避免写入空 hash 失败。
        let backend = conn.get_database_backend();
        let schema = Schema::new(backend);
        rebuild_legacy_table(
            conn,
            "nas_res_file",
            backend.build(&schema.create_table_from_entity(nas_res_file::Entity)),
        )
        .await?;
        rebuild_legacy_table(
            conn,
            "nas_log_file",
            backend.build(&schema.create_table_from_entity(nas_log_file::Entity)),
        )
        .await?;
    }

    if from < 22 {
        // 过滤规则从目录表的定长字段迁移为有序规则表，旧库直接补表补列。
        if !has_table(conn, "nas_cfg_sync_rule").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let stmt = schema.create_table_from_entity(nas_cfg_sync_rule::Entity);
            conn.execute(backend.build(&stmt)).await?;
        }
        if !has_column(conn, "nas_cfg_folder", "rules_version").await? {
            add_column(conn, "nas_cfg_folder", "rules_version", "bigint DEFAULT 0").await?;
        }
        if !has_column(conn, "nas_cfg_folder", "rules_backup_version").await? {
            add_column(
                conn,
                "nas_cfg_folder",
                "rules_backup_version",
                "bigint DEFAULT 0",
            )
            .await?;
        }
        // 旧 include/exclude 字段的数据迁移在事务提交后的 ensure_schema 中统一执行。
    }

    if from < 23 && has_table(conn, "nas_log_file").await? {
        // 日志来源说明独立成列，不复用系统自用的 message（可能被结果覆盖）。
        if !has_column(conn, "nas_log_file", "source").await? {
            add_column(conn, "nas_log_file", "source", "varchar(128)").await?;
        }
        // 存量日志均为文件系统事件产生，回填统一来源说明。
        conn.execute(Statement::from_string(
            conn.get_database_backend(),
            "UPDATE nas_log_file SET source = '系统事件' WHERE source IS NULL OR source = ''",
        ))
        .await?;
    }

    if from < 24 && has_table(conn, "nas_log_file").await? {
        // source 改为枚举（1 系统事件 / 2 用户事件），可读说明移到 remark。
        if !has_column(conn, "nas_log_file", "remark").await? {
            add_column(conn, "nas_log_file", "remark", "varchar(512)").await?;
        }
        // 未知来源文本先落到 remark，避免映射成枚举后丢失信息。
        exec_sql(
            conn,
            "UPDATE nas_log_file SET remark = source \
             WHERE (remark IS NULL OR remark = '') AND source IS NOT NULL AND source <> '' \
             AND source NOT IN ('系统事件', '添加规则时删除', '1', '2')",
        )
        .await?;
        exec_sql(
            conn,
            "UPDATE nas_log_file SET remark = '添加规则时删除' \
             WHERE source = '添加规则时删除' AND (remark IS NULL OR remark = '')",
        )
        .await?;
        exec_sql(
            conn,
            "UPDATE nas_log_file SET source = '1' \
             WHERE source IS NULL OR source = '' OR source = '系统事件'",
        )
        .await?;
        exec_sql(
            conn,
            "UPDATE nas_log_file SET source = '2' WHERE source NOT IN ('1', '2')",
        )
        .await?;
        // 按当前实体重建，source 由文本 affinity 转为整数，remark 原样保留。
        let backend = conn.get_database_backend();
        let schema = Schema::new(backend);
        rebuild_legacy_table(
            conn,
            "nas_log_file",
            backend.build(&schema.create_table_from_entity(nas_log_file::Entity)),
        )
        .await?;
    }

    if from < 25 {
        // 表名统一到 nas_log_* / nas_cfg_* 前缀，旧库直接改名，数据原样保留。
        rename_table(conn, "nas_access_history", "nas_log_access").await?;
        rename_table(conn, "nas_search_history", "nas_log_search").await?;
        rename_table(conn, "nas_sync_rule", "nas_cfg_sync_rule").await?;
        // SQLite 的索引随表改名保留原索引名，删掉让 INDEX_SQL 按新名重建。
        exec_sql(conn, "DROP INDEX IF EXISTS IDX_nas_sync_rule_folder_order").await?;
    }

    if from < 26 {
        // 待办表跟随 nas_app_* 前缀统一命名，旧库直接改名保留数据。
        rename_table(conn, "nas_gtd_header", "nas_app_gtd_header").await?;
        rename_table(conn, "nas_gtd_detail", "nas_app_gtd_detail").await?;
        exec_sql(conn, "DROP INDEX IF EXISTS IDX_nas_gtd_header_nas_id").await?;
        exec_sql(conn, "DROP INDEX IF EXISTS IDX_nas_gtd_detail_header").await?;
    }

    if from < 27 {
        // 新增本地歌单头档与曲目表（对齐音乐模块的本地优先同步结构）。
        for table in ["nas_app_music_header", "nas_app_music_detail"] {
            if has_table(conn, table).await? {
                continue;
            }
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let stmt = if table == "nas_app_music_header" {
                schema.create_table_from_entity(nas_app_music_header::Entity)
            } else {
                schema.create_table_from_entity(nas_app_music_detail::Entity)
            };
            conn.execute(backend.build(&stmt)).await?;
        }
    }

    if from < 28 {
        // 歌单排序字段统一为 od（order of display），与服务端字段名对齐。
        rename_column(conn, "nas_app_music_header", "sort_order", "od").await?;
        rename_column(conn, "nas_app_music_detail", "sort_order", "od").await?;
    }

    if from < 29 {
        // 同步目录频次字段对齐远端 NasCfgFolderDto：feq -> feq_type，feq_uom -> feq_unit。
        rename_column(conn, "nas_cfg_folder", "feq", "feq_type").await?;
        rename_column(conn, "nas_cfg_folder", "feq_uom", "feq_unit").await?;
    }

    if from < 30 && !has_table(conn, "nas_cfg_quick_entry").await? {
        // 新增首页快捷入口个性化表（本地显隐 / 置顶 / 自定义顺序 / 使用频次）。
        let backend = conn.get_database_backend();
        let schema = Schema::new(backend);
        let stmt = schema.create_table_from_entity(nas_cfg_quick_entry::Entity);
        conn.execute(backend.build(&stmt)).await?;
    }

    if from < 31 {
        // 区分「用户显式保存的偏好行」与「仅由启动统计产生的行」：
        // 存量行视为已管理，避免升级后用户已隐藏的入口重新出现。
        add_column(conn, "nas_cfg_quick_entry", "managed", "tinyint DEFAULT 0").await?;
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE nas_cfg_quick_entry SET managed = ? WHERE managed = 0",
            [crate::sync::model::boolean::YES.into()],
        ))
        .await?;
    }

    if from < 32 {
        // 新增便签目录表（目录名与颜色独立同步），便签以 cat_id 关联。
        if !has_table(conn, "nas_app_notes_cat").await? {
            let backend = conn.get_database_backend();
            let schema = Schema::new(backend);
            let stmt = schema.create_table_from_entity(nas_app_notes_cat::Entity);
            conn.execute(backend.build(&stmt)).await?;
        }
        add_column(conn, "nas_app_notes", "cat_id", "bigint DEFAULT 0").await?;
    }

    if from < 33 {
        // 便签 / 联系人 / 短信的来源系统 ID 更名为 source_id，与文件资源 res_id 区分。
        rename_column(conn, "nas_app_notes", "res_id", "source_id").await?;
        rename_column(conn, "nas_app_contacts", "res_id", "source_id").await?;
        rename_column(conn, "nas_app_sms", "res_id", "source_id").await?;
    }

    if from < 34 && has_table(conn, "nas_app_notes_cat").await? {
        // 便签目录名唯一：合并存量同名目录，保留 id 最小的一条；
        // 重复目录下的便签改挂到保留目录的 nas_id 并标记待同步，重复目录标逻辑删除。
        use sea_orm::{ActiveModelTrait, ColumnTrait, EntityTrait, QueryFilter, QueryOrder, Set};
        let cats = nas_app_notes_cat::Entity::find()
            .filter(nas_app_notes_cat::Column::RowDelete.ne(crate::sync::model::row_delete::YES))
            .order_by_asc(nas_app_notes_cat::Column::Id)
            .all(conn)
            .await?;
        let mut seen = std::collections::HashMap::<String, i64>::new();
        let time = crate::db::now_millis();
        for cat in cats {
            let keep_id = if cat.nas_id > 0 { cat.nas_id } else { cat.id };
            if let Some(&target) = seen.get(&cat.name) {
                let mut ids = vec![cat.id];
                if cat.nas_id > 0 && cat.nas_id != cat.id {
                    ids.push(cat.nas_id);
                }
                crate::db::reassign_notes_cat(conn, &ids, target).await?;
                let sync_time = time.max(cat.sync_time);
                let mut model: nas_app_notes_cat::ActiveModel = cat.into();
                model.row_delete = Set(crate::sync::model::row_delete::YES);
                model.modify_time = Set(time);
                model.sync_time = Set(sync_time);
                model.update_time = Set(time);
                model.update(conn).await?;
            } else {
                seen.insert(cat.name.clone(), keep_id);
            }
        }
    }

    if from < 35 && has_table(conn, "nas_app_music_header").await? {
        // 播放列表允许重名：解除歌单名称唯一索引（默认歌单唯一仍由部分索引约束）。
        exec_sql(conn, "DROP INDEX IF EXISTS IDX_nas_app_music_header_name").await?;
    }

    Ok(())
}

/// 同步查询与副本清理用到的索引：多数以 folder_id 开头走同步热路径，
/// 末尾几条按 nas_id / 删除台账形态建立，供回收站清理使用。
/// 全部由 ensure_indexes 幂等创建，新增索引不需要递增 DB_VER。
const INDEX_SQL: [&str; 26] = [
    "CREATE INDEX IF NOT EXISTS IDX_nas_cfg_sync_rule_folder_order ON nas_cfg_sync_rule (folder_id, sort_order)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_folder_path ON nas_res_file (folder_id, path)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_folder_dir_name \
     ON nas_res_file (folder_id, dir_id, name)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_folder_hash ON nas_res_file (folder_id, hash)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_folder_scan ON nas_res_file (folder_id, scan)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_log_file_folder_dir_handle \
     ON nas_log_file (folder_id, dir, handle)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_log_file_folder_res ON nas_log_file (folder_id, res_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_log_file_create_time ON nas_log_file (create_time)",
    "CREATE UNIQUE INDEX IF NOT EXISTS IDX_nas_media_item_folder_media \
     ON nas_media_item (folder_id, media_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_media_item_folder_seen \
     ON nas_media_item (folder_id, seen_generation)",
    // 回收副本清理：按 nas_id 定位已删除台账，不以 folder_id 开头。
    "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_nas_id ON nas_res_file (nas_id)",
    // 回收副本清理：按删除标记与 update_time 批量载入台账、purge 过期行。
    "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_deleted \
     ON nas_res_file (is_delete, s_delete, update_time)",
    // 增量同步按 nas_id 匹配本地记录。
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_notes_nas_id ON nas_app_notes (nas_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_notes_cat_id ON nas_app_notes (cat_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_notes_cat_sync_time ON nas_app_notes_cat (sync_time)",
    // 便签目录名唯一（仅约束未删除目录）；DB_VER 34 迁移已合并存量重名目录。
    "CREATE UNIQUE INDEX IF NOT EXISTS IDX_nas_app_notes_cat_name \
     ON nas_app_notes_cat (name) WHERE row_delete = 0",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_gtd_header_nas_id ON nas_app_gtd_header (nas_id)",
    // 待办详情按表头批量读取 / 删除。
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_gtd_detail_header ON nas_app_gtd_detail (header_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_contacts_nas_id ON nas_app_contacts (nas_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_sms_nas_id ON nas_app_sms (nas_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_otp_nas_id ON nas_app_otp (nas_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_otp_secret ON nas_app_otp (secret)",
    // 歌单名允许重复，不建唯一索引；同一账号只允许一条默认歌单，用部分索引约束。
    "CREATE UNIQUE INDEX IF NOT EXISTS IDX_nas_app_music_header_default \
     ON nas_app_music_header (is_default) WHERE is_default = 2",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_music_header_nas_id ON nas_app_music_header (nas_id)",
    // 同一歌单内同一远端文件只保留一条；header_id 前缀也覆盖按歌单读取曲目。
    "CREATE UNIQUE INDEX IF NOT EXISTS IDX_nas_app_music_detail_header_res \
     ON nas_app_music_detail (header_id, res_id)",
    "CREATE INDEX IF NOT EXISTS IDX_nas_app_music_detail_nas_id ON nas_app_music_detail (nas_id)",
];

async fn ensure_indexes<C>(conn: &C) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    for sql in INDEX_SQL {
        exec_sql(conn, sql).await?;
    }

    Ok(())
}

/// 数据库迁移备份统一放在库文件同级的 `backup/` 目录。
fn backup_dir(db_path: &Path) -> Option<PathBuf> {
    db_path.parent().map(|parent| parent.join("backup"))
}

/// 迁移前复制库文件与 WAL 侧文件到 `backup/`，返回备份路径；库文件尚未落盘时返回空路径。
fn backup_database(db_path: &Path, from: i64) -> Result<PathBuf, DbErr> {
    if !db_path.is_file() {
        return Ok(PathBuf::new());
    }
    let Some(dir) = backup_dir(db_path) else {
        return Ok(PathBuf::new());
    };
    let Some(name) = db_path.file_name() else {
        return Ok(PathBuf::new());
    };
    let Some(stem) = db_path.file_stem() else {
        return Ok(PathBuf::new());
    };
    std::fs::create_dir_all(&dir).map_err(|e| DbErr::Custom(format!("创建备份目录失败: {e}")))?;
    let suffix = format!("{}.bak-{}-{}", stem.to_string_lossy(), from, DB_VER);
    let backup = dir.join(format!("{suffix}.db"));

    // 上一次会话异常退出时数据可能仍留在 -wal 里，一起复制才能还原成完整备份。
    let wal = db_path.with_file_name(format!("{}-wal", name.to_string_lossy()));
    std::fs::copy(db_path, &backup).map_err(|e| DbErr::Custom(format!("迁移前备份失败: {e}")))?;
    if wal.is_file() {
        std::fs::copy(&wal, dir.join(format!("{suffix}.db-wal")))
            .map_err(|e| DbErr::Custom(format!("迁移前备份失败: {e}")))?;
    }

    Ok(backup)
}

/// 删除 `backup/` 下超过保留天数的数据库迁移备份（`{stem}.bak-*`，含配对的 `-wal`）。
/// 按文件修改时间判定，返回删除数量；目录或元数据读取失败时跳过，避免误删。
pub fn clean_backup_files(db_path: &Path, retain_days: u32) -> usize {
    let Some(dir) = backup_dir(db_path) else {
        return 0;
    };
    let Some(stem) = db_path.file_stem() else {
        return 0;
    };
    let prefix = format!("{}.bak-", stem.to_string_lossy());
    let retain = std::time::Duration::from_secs(u64::from(retain_days) * 86_400);
    let now = std::time::SystemTime::now();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(&prefix) {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(modified) = meta.modified() else {
            continue;
        };
        // 修改时间晚于当前时间（时钟回拨）时无法判定，保留不删。
        let Ok(elapsed) = now.duration_since(modified) else {
            continue;
        };
        if elapsed > retain && std::fs::remove_file(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// 删除测试库及其 WAL 与迁移备份文件。
#[cfg(test)]
pub(crate) fn remove_test_database(path: &Path) {
    let (Some(parent), Some(stem)) = (path.parent(), path.file_stem()) else {
        return;
    };
    let stem = stem.to_string_lossy().to_string();
    let entries = std::fs::read_dir(parent).ok().into_iter().flatten();
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&stem) {
            std::fs::remove_file(entry.path()).ok();
        }
    }
    let Some(dir) = backup_dir(path) else {
        return;
    };
    let entries = std::fs::read_dir(dir).ok().into_iter().flatten();
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with(&stem) {
            std::fs::remove_file(entry.path()).ok();
        }
    }
}

pub(super) async fn setup_schema(conn: &DatabaseConnection, db_path: &Path) -> Result<(), DbErr> {
    ensure_version_table(conn).await?;

    let version = read_db_version(conn).await?;
    let Some(from) = version.filter(|version| *version < DB_VER) else {
        ensure_schema(conn).await?;
        // 新库写入当前版本；已有版本高于当前程序时不回写，避免覆盖。
        if version.is_none() {
            write_db_version(conn, DB_VER, DB_VER_DATE).await?;
        }
        return Ok(());
    };

    let backup = backup_database(db_path, from)?;
    // 结构升级与版本写入放在同一事务里，中途失败整体回滚，不会留下半迁移的库。
    let txn = conn.begin().await?;
    if let Err(error) = upgrade_schema(&txn, from).await {
        let note = if backup.as_os_str().is_empty() {
            String::new()
        } else {
            format!("，备份 {}", backup.display())
        };
        crate::logger::error(
            "数据库",
            format!("结构升级 {from} -> {DB_VER} 失败，已回滚{note}：{error}"),
        );
        return Err(error);
    }
    write_db_version(&txn, DB_VER, DB_VER_DATE).await?;
    txn.commit().await?;

    ensure_schema(conn).await?;
    crate::logger::info("数据库", format!("结构升级 {from} -> {DB_VER} 完成"));

    Ok(())
}

/// 校准当前表结构：创建缺失的表、修复旧字段差异并迁移处理状态。
async fn ensure_schema(conn: &DatabaseConnection) -> Result<(), DbErr> {
    let backend = conn.get_database_backend();
    let schema = Schema::new(backend);
    let stmt = schema.create_table_from_entity(Entity);
    let folder_stmt = schema.create_table_from_entity(nas_cfg_config::Entity);
    let folder_map_stmt = schema.create_table_from_entity(nas_cfg_folder::Entity);
    let log_file_stmt = schema.create_table_from_entity(nas_log_file::Entity);
    let res_file_stmt = schema.create_table_from_entity(nas_res_file::Entity);
    let note_stmt = schema.create_table_from_entity(nas_app_notes::Entity);
    let note_cat_stmt = schema.create_table_from_entity(nas_app_notes_cat::Entity);
    let contact_stmt = schema.create_table_from_entity(nas_app_contacts::Entity);
    let sms_stmt = schema.create_table_from_entity(nas_app_sms::Entity);
    let otp_stmt = schema.create_table_from_entity(nas_app_otp::Entity);
    let gtd_header_stmt = schema.create_table_from_entity(nas_app_gtd_header::Entity);
    let gtd_detail_stmt = schema.create_table_from_entity(nas_app_gtd_detail::Entity);
    let access_history_stmt = schema.create_table_from_entity(nas_log_access::Entity);
    let search_history_stmt = schema.create_table_from_entity(nas_log_search::Entity);
    let media_cursor_stmt = schema.create_table_from_entity(nas_media_cursor::Entity);
    let media_item_stmt = schema.create_table_from_entity(nas_media_item::Entity);
    let sync_rule_stmt = schema.create_table_from_entity(nas_cfg_sync_rule::Entity);
    let music_header_stmt = schema.create_table_from_entity(nas_app_music_header::Entity);
    let music_detail_stmt = schema.create_table_from_entity(nas_app_music_detail::Entity);
    let quick_entry_stmt = schema.create_table_from_entity(nas_cfg_quick_entry::Entity);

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

    // 表已存在时忽略错误，后续可用迁移工具替代。
    conn.execute(backend.build(&stmt)).await.ok();
    conn.execute(backend.build(&folder_stmt)).await.ok();
    conn.execute(backend.build(&folder_map_stmt)).await.ok();
    conn.execute(backend.build(&log_file_stmt)).await.ok();
    conn.execute(backend.build(&res_file_stmt)).await.ok();
    conn.execute(backend.build(&note_stmt)).await.ok();
    conn.execute(backend.build(&note_cat_stmt)).await.ok();
    conn.execute(backend.build(&contact_stmt)).await.ok();
    conn.execute(backend.build(&sms_stmt)).await.ok();
    conn.execute(backend.build(&otp_stmt)).await.ok();
    conn.execute(backend.build(&gtd_header_stmt)).await.ok();
    conn.execute(backend.build(&gtd_detail_stmt)).await.ok();
    conn.execute(backend.build(&access_history_stmt)).await.ok();
    conn.execute(backend.build(&search_history_stmt)).await.ok();
    // 相册备份为纯本地新增表，旧库在这里直接补齐，无需递增版本做整库迁移。
    conn.execute(backend.build(&media_cursor_stmt)).await.ok();
    conn.execute(backend.build(&media_item_stmt)).await.ok();
    conn.execute(backend.build(&sync_rule_stmt)).await.ok();
    conn.execute(backend.build(&music_header_stmt)).await.ok();
    conn.execute(backend.build(&music_detail_stmt)).await.ok();
    conn.execute(backend.build(&quick_entry_stmt)).await.ok();

    // 已经到 22 但尚未迁移过旧字段的库（开发版本）在这里补齐，保持幂等。
    super::migrate_legacy_rules(conn).await?;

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

    // 索引属于稳态结构：新库在这里建，旧库同样在这里补齐，不依赖升级分支。
    ensure_indexes(conn).await?;

    Ok(())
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

    /// 列出库中所有 IDX_ 前缀的索引名。
    async fn index_names(conn: &DatabaseConnection) -> Vec<String> {
        let rows = conn
            .query_all(Statement::from_string(
                conn.get_database_backend(),
                "SELECT name FROM sqlite_master WHERE type = 'index' AND name LIKE 'IDX_%'"
                    .to_string(),
            ))
            .await
            .expect("query indexes");

        rows.into_iter()
            .filter_map(|row| row.try_get::<String>("", "name").ok())
            .collect()
    }

    #[tokio::test]
    async fn creates_version_for_new_database() {
        let path = std::env::temp_dir().join(format!("nas-ver-new-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        let (ver, date) = stored_version(&conn).await;
        assert_eq!(ver, DB_VER);
        assert_eq!(date, DB_VER_DATE);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn opens_in_wal_mode_with_busy_timeout() {
        let path = std::env::temp_dir().join(format!("nas-ver-wal-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        let mode = conn
            .query_one(Statement::from_string(
                conn.get_database_backend(),
                "PRAGMA journal_mode".to_string(),
            ))
            .await
            .expect("read journal mode")
            .expect("journal mode row");
        let mode: String = mode.try_get("", "journal_mode").expect("mode value");
        assert_eq!(mode.to_lowercase(), "wal");

        let timeout = conn
            .query_one(Statement::from_string(
                conn.get_database_backend(),
                "PRAGMA busy_timeout".to_string(),
            ))
            .await
            .expect("read busy timeout")
            .expect("busy timeout row");
        assert!(
            timeout
                .try_get::<i64>("", "timeout")
                .expect("timeout value")
                > 0
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn creates_sync_indexes_for_new_database() {
        let path = std::env::temp_dir().join(format!("nas-ver-index-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        let names = index_names(&conn).await;
        assert!(
            names
                .iter()
                .any(|name| name == "IDX_nas_res_file_folder_path")
        );
        assert!(
            names
                .iter()
                .any(|name| name == "IDX_nas_log_file_folder_dir_handle")
        );
        assert!(!names.iter().any(|name| name == "IDX_nas_res_file_path"));

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn drops_legacy_indexes_and_keeps_backup_on_upgrade() {
        let path = std::env::temp_dir().join(format!("nas-ver-legacy-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        // 模拟版本 14：仍带着早期建立的冗余索引（本例只建一条，from < 15 会清理两条）。
        exec_sql(
            &conn,
            "CREATE INDEX IF NOT EXISTS IDX_nas_res_file_path ON nas_res_file (path)",
        )
        .await
        .expect("create legacy index");
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ? WHERE [key] = ?",
            [14i64.into(), DB_KEY.into()],
        ))
        .await
        .expect("set version");
        conn.close().await.ok();

        let conn = init(&path).await.expect("upgrade database");

        let names = index_names(&conn).await;
        assert!(!names.iter().any(|name| name == "IDX_nas_res_file_path"));
        assert!(
            names
                .iter()
                .any(|name| name == "IDX_nas_res_file_folder_path")
        );

        let backup = path.parent().expect("parent").join("backup").join(format!(
            "{}.bak-14-{}.db",
            path.file_stem().expect("file stem").to_string_lossy(),
            DB_VER
        ));
        assert!(backup.is_file(), "迁移前应留下备份文件");

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn upgrades_database_by_creating_sms_table() {
        let path = std::env::temp_dir().join(format!("nas-ver-sms-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        // 模拟版本 16：还没有短信表。
        drop_table(&conn, "nas_app_sms").await;
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ? WHERE [key] = ?",
            [16i64.into(), DB_KEY.into()],
        ))
        .await
        .expect("set version");
        conn.close().await.ok();

        let conn = init(&path).await.expect("upgrade database");
        assert!(has_table(&conn, "nas_app_sms").await.expect("check sms"));

        let columns = table_columns(&conn, "nas_app_sms")
            .await
            .expect("read sms columns");
        for column in [
            "source_id",
            "address",
            "body",
            "type",
            "thread_id",
            "locked_as",
            "source",
            "nas_id",
            "sync_handle",
        ] {
            assert!(
                columns.iter().any(|name| name == column),
                "缺少字段 {column}"
            );
        }

        let (ver, date) = stored_version(&conn).await;
        assert_eq!(ver, DB_VER);
        assert_eq!(date, DB_VER_DATE);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn upgrades_database_by_creating_otp_table() {
        let path = std::env::temp_dir().join(format!("nas-ver-otp-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        // 模拟版本 17：还没有令牌表。
        drop_table(&conn, "nas_app_otp").await;
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ? WHERE [key] = ?",
            [17i64.into(), DB_KEY.into()],
        ))
        .await
        .expect("set version");
        conn.close().await.ok();

        let conn = init(&path).await.expect("upgrade database");
        assert!(has_table(&conn, "nas_app_otp").await.expect("check otp"));

        let columns = table_columns(&conn, "nas_app_otp")
            .await
            .expect("read otp columns");
        for column in [
            "issuer",
            "account",
            "secret",
            "secret_alg",
            "algorithm",
            "digits",
            "period",
            "nas_id",
            "sync_handle",
        ] {
            assert!(
                columns.iter().any(|name| name == column),
                "缺少字段 {column}"
            );
        }

        let (ver, date) = stored_version(&conn).await;
        assert_eq!(ver, DB_VER);
        assert_eq!(date, DB_VER_DATE);

        conn.close().await.ok();
        remove_test_database(&path);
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
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn renames_source_id_columns_from_version_32() {
        let path = std::env::temp_dir().join(format!("nas-ver-source-id-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        // 模拟版本 32：三张表的来源编号仍叫 res_id。
        for table in ["nas_app_notes", "nas_app_contacts", "nas_app_sms"] {
            rename_column(&conn, table, "source_id", "res_id")
                .await
                .expect("restore legacy column");
        }
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ? WHERE [key] = ?",
            [32i64.into(), DB_KEY.into()],
        ))
        .await
        .expect("set version");
        conn.close().await.ok();

        let conn = init(&path).await.expect("upgrade database");
        for table in ["nas_app_notes", "nas_app_contacts", "nas_app_sms"] {
            let columns = table_columns(&conn, table)
                .await
                .expect("read columns");
            assert!(columns.iter().any(|name| name == "source_id"), "{table}");
            assert!(!columns.iter().any(|name| name == "res_id"), "{table}");
        }
        let (ver, _) = stored_version(&conn).await;
        assert_eq!(ver, DB_VER);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn migrates_settings_to_config_table() {
        let path = std::env::temp_dir().join(format!("nas-ver-config-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        // 模拟版本 13：配置表仍叫 settings，时间为 datetime。
        drop_table(&conn, "scm_config").await;
        conn.execute(Statement::from_string(
            conn.get_database_backend(),
            "CREATE TABLE settings (
                [key] varchar(64) NOT NULL PRIMARY KEY,
                [value] varchar(512) NOT NULL,
                [updated_at] timestamp NOT NULL
            )",
        ))
        .await
        .expect("create settings");
        conn.execute(Statement::from_string(
            conn.get_database_backend(),
            "INSERT INTO settings ([key], [value], [updated_at]) \
             VALUES ('logs.columns', '[1]', '2026-11-20 10:00:00')",
        ))
        .await
        .expect("insert setting");
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ? WHERE [key] = ?",
            [13i64.into(), DB_KEY.into()],
        ))
        .await
        .expect("set version");
        conn.close().await.ok();

        let conn = init(&path).await.expect("upgrade database");
        assert!(!has_table(&conn, "settings").await.expect("check settings"));
        assert!(has_table(&conn, "scm_config").await.expect("check config"));

        let value = crate::db::get_setting(&conn, "logs.columns")
            .await
            .expect("read setting");
        assert_eq!(value.as_deref(), Some("[1]"));

        let row = conn
            .query_one(Statement::from_string(
                conn.get_database_backend(),
                "SELECT [update_time], [create_time] FROM scm_config WHERE [key] = 'logs.columns'",
            ))
            .await
            .expect("query config")
            .expect("config exists");
        assert!(row.try_get::<i64>("", "update_time").unwrap_or(0) > 0);
        assert!(row.try_get::<i64>("", "create_time").unwrap_or(0) > 0);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    /// 只删除 `backup/` 下本库匹配 `{stem}.bak-` 前缀且超期的文件，其他文件与未超期备份保留。
    #[test]
    fn cleans_only_expired_database_backup_files() {
        let root = std::env::temp_dir().join(format!("nas-bak-clean-{}", std::process::id()));
        let dir = root.join("backup");
        std::fs::create_dir_all(&dir).expect("create dir");
        let db_path = root.join("nas.db");
        let backup = dir.join("nas.bak-15-16.db");
        let backup_wal = dir.join("nas.bak-15-16.db-wal");
        let keep = dir.join("nas.bak-16-17.db");
        let other = dir.join("other.bak-15-16.db");
        for path in [&backup, &backup_wal, &keep, &other] {
            std::fs::write(path, b"x").expect("write file");
        }

        // 保留 1 天时刚写入的文件全部保留。
        assert_eq!(clean_backup_files(&db_path, 1), 0);
        assert!(keep.is_file());

        // 保留 0 天时视为全部超期，只清理本库备份及其 WAL 副本。
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(clean_backup_files(&db_path, 0), 3);
        assert!(!backup.exists());
        assert!(!backup_wal.exists());
        assert!(!keep.exists());
        // 其他库的备份不受影响。
        assert!(other.is_file());

        std::fs::remove_dir_all(&root).ok();
    }

    #[tokio::test]
    async fn renames_folder_frequency_columns_on_upgrade() {
        use sea_orm::EntityTrait;

        let path = std::env::temp_dir().join(format!("nas-ver-feq-{}.db", next_id()));
        let conn = init(&path).await.expect("create database");

        // 模拟版本 28：同步目录频次列仍为旧名 feq / feq_uom。
        exec_sql(&conn, "ALTER TABLE nas_cfg_folder RENAME COLUMN feq_type TO feq")
            .await
            .expect("rename feq_type to feq");
        exec_sql(&conn, "ALTER TABLE nas_cfg_folder RENAME COLUMN feq_unit TO feq_uom")
            .await
            .expect("rename feq_unit to feq_uom");
        conn.execute(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "UPDATE [scm_ver] SET [ver] = ? WHERE [key] = ?",
            [28i64.into(), DB_KEY.into()],
        ))
        .await
        .expect("set version");
        conn.close().await.ok();

        let conn = init(&path).await.expect("upgrade database");
        let columns = table_columns(&conn, "nas_cfg_folder")
            .await
            .expect("read folder columns");
        for column in ["feq_type", "feq_qty", "feq_unit"] {
            assert!(columns.iter().any(|name| name == column), "缺少字段 {column}");
        }
        assert!(!columns.iter().any(|name| name == "feq"));
        assert!(!columns.iter().any(|name| name == "feq_uom"));

        // 迁移后的实体可以按新列名正常读写三元组。
        let id = crate::db::save_sync_folder(
            &conn,
            1,
            crate::db::SyncFolderInput {
                id: None,
                watch: None,
                res_id: 0,
                name: "周期目录".to_string(),
                local_path: "D:/Sync".to_string(),
                remote_node: 7,
                remote_path: "/Public/Sync".to_string(),
                sync: 3,
                inc: 2,
                css: 4,
                dss: 1,
                feq_type: 2,
                feq_qty: 15,
                feq_unit: 5,
                auto_clean: 0,
                keep_days: 0,
                include_all: 1,
                include_cats: None,
                include_exts: None,
                include_docs: None,
                include_dirs: None,
                exclude_cats: None,
                exclude_exts: None,
                exclude_docs: None,
                exclude_dirs: None,
                min_size: 0,
                max_size: 0,
            },
        )
        .await
        .expect("insert folder");
        let model = nas_cfg_folder::Entity::find_by_id(id)
            .one(&conn)
            .await
            .expect("query folder")
            .expect("folder exists");
        assert_eq!(model.feq_type, 2);
        assert_eq!(model.feq_qty, 15);
        assert_eq!(model.feq_unit, 5);

        let (ver, _) = stored_version(&conn).await;
        assert_eq!(ver, DB_VER);

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
