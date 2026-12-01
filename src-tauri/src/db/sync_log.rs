use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, DatabaseConnection, DbErr, EntityTrait,
    PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set,
};
use crate::sync::model::{
    file_type, handle, is_transient_error, kind, result, retry_backoff_millis, row_status, scan,
    DEFAULT_VER, MAX_RETRY, NORMAL_ID, STALE_LOG_MILLIS, VIRTUAL_TAG,
};

use super::entities::{nas_cfg_folder, nas_log_file, nas_res_file};
use super::{next_id, now_millis};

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
) -> Result<(Vec<nas_log_file::Model>, u64), DbErr> {
    let mut query = nas_log_file::Entity::find();

    if let Some(folder_id) = filter.folder_id {
        query = query.filter(nas_log_file::Column::FolderId.eq(folder_id));
    }
    if let Some(dir) = filter.dir {
        query = query.filter(nas_log_file::Column::Dir.eq(dir));
    }
    if let Some(opt) = filter.opt {
        query = query.filter(nas_log_file::Column::Opt.eq(opt));
    }
    if let Some(handle) = filter.handle {
        query = query.filter(nas_log_file::Column::Handle.eq(handle));
    }
    if let Some(result) = filter.result {
        query = query.filter(nas_log_file::Column::Result.eq(result));
    }
    if let Some(keyword) = &filter.keyword {
        let keyword = keyword.trim();
        if !keyword.is_empty() {
            query = query.filter(nas_log_file::Column::Name.contains(keyword));
        }
    }

    let total = query.clone().count(conn).await?;
    let page = page.max(1);
    let limit = limit.clamp(1, 200);
    let items = query
        .order_by_desc(nas_log_file::Column::Id)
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

    let result = nas_log_file::Entity::delete_many()
        .filter(nas_log_file::Column::Id.is_in(ids.to_vec()))
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

/// 清理同步日志：keep_days 为空时清空全部，否则清理指定天数之前的记录。
pub async fn clear_sync_logs(
    conn: &DatabaseConnection,
    keep_days: Option<i32>,
) -> Result<u64, DbErr> {
    let mut query = nas_log_file::Entity::delete_many();

    if let Some(days) = keep_days {
        let days = days.clamp(1, 3650) as i64;
        let before = now_millis() - days * 86_400_000;
        query = query.filter(nas_log_file::Column::CreateTime.lt(before));
    }

    let result = query.exec(conn).await?;

    Ok(result.rows_affected)
}

/// 将选中日志重置为待处理，供同步引擎重新消费。
pub async fn retry_sync_logs(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut updated = 0;
    let time = now_millis();

    for id in ids {
        let Some(existing) = nas_log_file::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        let mut model: nas_log_file::ActiveModel = existing.into();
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
) -> Result<Option<nas_cfg_folder::Model>, DbErr> {
    nas_cfg_folder::Entity::find_by_id(id).one(conn).await
}

/// 查询目录配置的虚拟根目录记录（path = nas:/）。
pub async fn get_root_res(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Option<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::Path.eq(VIRTUAL_TAG))
        .filter(nas_res_file::Column::FileType.eq(file_type::DIR))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

/// 确保根目录记录存在，nas_id 为远端根目录编号。
pub async fn ensure_root_res(
    conn: &DatabaseConnection,
    folder_id: i64,
    name: &str,
    nas_id: i64,
) -> Result<nas_res_file::Model, DbErr> {
    if let Some(model) = get_root_res(conn, folder_id).await? {
        if model.nas_id != nas_id && nas_id > 0 {
            set_res_nas_id(conn, model.id, nas_id).await?;
            return Ok(nas_res_file::Model { nas_id, ..model });
        }
        return Ok(model);
    }

    let time = now_millis();
    let model = nas_res_file::ActiveModel {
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
) -> Result<Option<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::DirId.eq(dir_id))
        .filter(nas_res_file::Column::FileType.eq(file_type))
        .filter(nas_res_file::Column::Name.eq(name))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

pub async fn find_res_by_path(
    conn: &DatabaseConnection,
    folder_id: i64,
    path: &str,
) -> Result<Option<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::Path.eq(path))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

pub async fn find_res_by_hash(
    conn: &DatabaseConnection,
    folder_id: i64,
    hash: &str,
) -> Result<Option<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::FileType.eq(file_type::DOC))
        .filter(nas_res_file::Column::Hash.eq(hash))
        .filter(nas_res_file::Column::IsDelete.eq(0))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .one(conn)
        .await
}

pub async fn list_res_children(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir_id: i64,
    file_type: i32,
) -> Result<Vec<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::DirId.eq(dir_id))
        .filter(nas_res_file::Column::FileType.eq(file_type))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await
}

pub async fn list_res_all(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Vec<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await
}

pub async fn list_res_by_scan(
    conn: &DatabaseConnection,
    folder_id: i64,
    scan: i32,
) -> Result<Vec<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::Scan.eq(scan))
        .filter(nas_res_file::Column::IsDelete.eq(0))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_res_file::Column::UpdateTime)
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
) -> Result<nas_res_file::Model, DbErr> {
    let time = now_millis();
    let model = nas_res_file::ActiveModel {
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
    let model = nas_res_file::ActiveModel {
        id: Set(id),
        scan: Set(scan),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

/// 将指定目录（含其全部子孙）的 scan 状态批量更新。
///
/// 用于目录读取失败等异常场景：读取不到时保持原记录、标记为 ERROR，
/// 避免被 `todo_to_delete` 误判为本地删除而触发远端删除。
/// `dir_path` 为该目录的虚拟路径（如根目录为 `nas:/`）。
pub async fn set_res_scan_subtree(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir_path: &str,
    scan: i32,
) -> Result<u64, DbErr> {
    let prefix = if dir_path.ends_with('/') {
        dir_path.to_string()
    } else {
        format!("{dir_path}/")
    };
    let result = nas_res_file::Entity::update_many()
        .col_expr(nas_res_file::Column::Scan, sea_orm::sea_query::Expr::value(scan))
        .col_expr(
            nas_res_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .filter(
            Condition::any()
                .add(nas_res_file::Column::Path.eq(dir_path))
                .add(nas_res_file::Column::Path.starts_with(prefix)),
        )
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

pub async fn reset_res_scan(
    conn: &DatabaseConnection,
    folder_id: i64,
    scan: i32,
) -> Result<(), DbErr> {
    nas_res_file::Entity::update_many()
        .col_expr(nas_res_file::Column::Scan, sea_orm::sea_query::Expr::value(scan))
        .col_expr(
            nas_res_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .exec(conn)
        .await?;

    Ok(())
}

/// 扫描结束后，仍为 Todo 的记录视为本地已删除。
pub async fn todo_to_delete(conn: &DatabaseConnection, folder_id: i64) -> Result<u64, DbErr> {
    let result = nas_res_file::Entity::update_many()
        .col_expr(nas_res_file::Column::Scan, sea_orm::sea_query::Expr::value(scan::DELETE))
        .col_expr(
            nas_res_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::Scan.eq(scan::TODO))
        .filter(nas_res_file::Column::DirId.ne(NORMAL_ID))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

/// 统计目录中的有效资源记录数，供删除比例熔断使用。
pub async fn count_res_by_folder(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<u64, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .count(conn)
        .await
}

/// 把指定扫描状态的记录改回目标状态。
///
/// 与 `reset_res_scan` 不同，这里只动 `from` 一种状态，
/// 不会抹掉同一轮扫描产生的 CREATE / CHANGE / ERROR 标记。
pub async fn reset_scan_state(
    conn: &DatabaseConnection,
    folder_id: i64,
    from: i32,
    to: i32,
) -> Result<u64, DbErr> {
    let result = nas_res_file::Entity::update_many()
        .col_expr(nas_res_file::Column::Scan, sea_orm::sea_query::Expr::value(to))
        .col_expr(
            nas_res_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::Scan.eq(from))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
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
    let model = nas_res_file::ActiveModel {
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
    let model = nas_res_file::ActiveModel {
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
    let model = nas_res_file::ActiveModel {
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
    let model = nas_res_file::ActiveModel {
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
    let model = nas_res_file::ActiveModel {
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
    nas_res_file::Entity::delete_by_id(id).exec(conn).await?;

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
) -> Result<nas_log_file::Model, DbErr> {
    let time = now_millis();
    let model = nas_log_file::ActiveModel {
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
    let count = nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Dir.eq(dir))
        .filter(nas_log_file::Column::ResId.eq(res_id))
        .filter(nas_log_file::Column::Opt.eq(opt))
        .filter(nas_log_file::Column::Handle.ne(handle::DONE))
        .count(conn)
        .await?;

    Ok(count > 0)
}

/// 可领取的日志：待处理且已到重试时间，或处理中但已超时（任务被中断留下的残留）。
///
/// 失败退避会把 PENDING 日志的 update_time 写成「下次可领取时间」，
/// 未到期的日志在这里被跳过，避免短暂断网时每轮 tick 都立刻重试。
fn claimable(now: i64) -> Condition {
    Condition::any()
        .add(
            Condition::all()
                .add(nas_log_file::Column::Handle.eq(handle::PENDING))
                .add(nas_log_file::Column::UpdateTime.lte(now)),
        )
        .add(
            Condition::all()
                .add(nas_log_file::Column::Handle.eq(handle::RUNNING))
                .add(nas_log_file::Column::UpdateTime.lt(now - STALE_LOG_MILLIS)),
        )
}

pub async fn pending_logs(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir: i32,
    limit: u64,
) -> Result<Vec<nas_log_file::Model>, DbErr> {
    nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Dir.eq(dir))
        .filter(claimable(now_millis()))
        .order_by_asc(nas_log_file::Column::Id)
        .limit(limit.clamp(1, 200))
        .all(conn)
        .await
}

/// 重试次数用尽的失败日志重新排队，令牌或网络恢复后由调度继续处理。
pub async fn revive_failed_logs(conn: &DatabaseConnection, folder_id: i64) -> Result<u64, DbErr> {
    let updated = nas_log_file::Entity::update_many()
        .col_expr(
            nas_log_file::Column::Handle,
            sea_orm::sea_query::Expr::value(handle::PENDING),
        )
        .col_expr(
            nas_log_file::Column::Result,
            sea_orm::sea_query::Expr::value(result::NONE),
        )
        .col_expr(
            nas_log_file::Column::RetryQty,
            sea_orm::sea_query::Expr::value(0),
        )
        .col_expr(
            nas_log_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Handle.eq(handle::DONE))
        .filter(nas_log_file::Column::Result.eq(result::FAILURE))
        .exec(conn)
        .await?;

    Ok(updated.rows_affected)
}

pub async fn folder_pending_count(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir: i32,
) -> Result<u64, DbErr> {
    nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Dir.eq(dir))
        .filter(nas_log_file::Column::Handle.ne(handle::DONE))
        .count(conn)
        .await
}

pub async fn mark_log_doing(conn: &DatabaseConnection, id: i64) -> Result<(), DbErr> {
    let model = nas_log_file::ActiveModel {
        id: Set(id),
        handle: Set(handle::RUNNING),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn success_log_file(conn: &DatabaseConnection, id: i64) -> Result<(), DbErr> {
    let model = nas_log_file::ActiveModel {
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
    let model = nas_log_file::ActiveModel {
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

/// 失败计数：临时故障按指数退避重新排队，永久错误或次数耗尽才判最终失败。
///
/// 退避不新增数据库列，而是复用 update_time 作为「下次可领取时间」；
/// `claimable` 会跳过 PENDING 且 update_time 仍在未来的日志。
/// 判死后的日志仍可由 `revive_failed_logs` 在令牌/网络恢复时重新排队。
pub async fn failure_log_file(
    conn: &DatabaseConnection,
    id: i64,
    tag: &str,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_log_file::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let now = now_millis();
    let retry = existing.retry_qty + 1;
    let transient = is_transient_error(message);
    let final_failure = !transient || retry >= MAX_RETRY;
    let delay = if final_failure {
        0
    } else {
        retry_backoff_millis(retry, id)
    };
    let text = if !transient {
        format!("【{tag}】{message}（不可重试，直接结束）")
    } else if final_failure {
        format!("【{tag}】{message}（重试{retry}次后失败，可由恢复机制重新排队）")
    } else {
        format!("【{tag}】{message}（第{retry}次重试，{delay} 毫秒后继续）")
    };

    let mut model: nas_log_file::ActiveModel = existing.into();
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
    model.update_time = Set(now.saturating_add(delay));
    model.update(conn).await?;

    Ok(())
}

#[cfg(test)]
mod log_tests {
    use super::*;

    use super::super::schema::{init, remove_test_database};
    use crate::sync::model::{direction, opt};

    fn new_log(dir: i32) -> NewLogFile {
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
            opt: opt::DELETE,
            dir,
            src: None,
            ver: DEFAULT_VER,
        }
    }

    async fn set_log_time(conn: &DatabaseConnection, id: i64, time: i64) {
        let row = nas_log_file::Entity::find_by_id(id)
            .one(conn)
            .await
            .expect("query log")
            .expect("log exists");
        let mut model: nas_log_file::ActiveModel = row.into();
        model.update_time = Set(time);
        model.update(conn).await.expect("update log time");
    }

    #[tokio::test]
    async fn completes_incremental_delete_log_with_message() {
        let path = std::env::temp_dir().join(format!("nas-log-test-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let log = insert_log_file(&conn, new_log(direction::UPLOAD))
            .await
            .expect("insert log");

        complete_log_file(&conn, log.id, "增量策略下不做同步")
            .await
            .expect("complete log");

        let saved = nas_log_file::Entity::find_by_id(log.id)
            .one(&conn)
            .await
            .expect("query log")
            .expect("log exists");
        assert_eq!(saved.handle, handle::DONE);
        assert_eq!(saved.result, result::SUCCESS);
        assert_eq!(saved.message.as_deref(), Some("增量策略下不做同步"));

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn reclaims_stale_running_log_only() {
        let path = std::env::temp_dir().join(format!("nas-log-claim-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let log = insert_log_file(&conn, new_log(direction::UPLOAD))
            .await
            .expect("insert log");
        assert_eq!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .len(),
            1
        );

        mark_log_doing(&conn, log.id).await.expect("mark doing");
        assert!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .is_empty(),
            "刚领取的日志不应被重复领取"
        );

        set_log_time(&conn, log.id, now_millis() - STALE_LOG_MILLIS - 1).await;
        assert_eq!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .len(),
            1,
            "超时的处理中日志应重新可领取"
        );

        success_log_file(&conn, log.id).await.expect("success log");
        assert!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .is_empty(),
            "已完成的日志不应再领取"
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn revives_final_failure_logs() {
        let path = std::env::temp_dir().join(format!("nas-log-revive-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let failed = insert_log_file(&conn, new_log(direction::UPLOAD))
            .await
            .expect("insert failed log");
        let done = insert_log_file(&conn, NewLogFile {
            res_id: 3,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert done log");

        for _ in 0..MAX_RETRY {
            failure_log_file(&conn, failed.id, "上传", "令牌已过期")
                .await
                .expect("failure log");
        }
        success_log_file(&conn, done.id).await.expect("success log");

        assert_eq!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .len(),
            0,
            "重试耗尽后没有可领取日志"
        );

        let revived = revive_failed_logs(&conn, 1).await.expect("revive logs");
        assert_eq!(revived, 1, "只复活最终失败的日志");

        let saved = nas_log_file::Entity::find_by_id(failed.id)
            .one(&conn)
            .await
            .expect("query log")
            .expect("log exists");
        assert_eq!(saved.handle, handle::PENDING);
        assert_eq!(saved.result, result::NONE);
        assert_eq!(saved.retry_qty, 0);

        assert_eq!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .len(),
            1,
            "复活后应重新进入待处理队列"
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn transient_failure_waits_for_backoff_before_requeue() {
        let path = std::env::temp_dir().join(format!("nas-log-backoff-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let log = insert_log_file(&conn, new_log(direction::UPLOAD))
            .await
            .expect("insert log");
        let before = now_millis();
        failure_log_file(&conn, log.id, "上传", "网络错误: 连接超时")
            .await
            .expect("record failure");

        let saved = nas_log_file::Entity::find_by_id(log.id)
            .one(&conn)
            .await
            .expect("query log")
            .expect("log exists");
        assert_eq!(saved.handle, handle::PENDING, "临时故障应保留待处理");
        assert_eq!(saved.result, result::NONE);
        assert_eq!(saved.retry_qty, 1);
        assert!(saved.update_time > before, "应写入未来的可领取时间");
        assert_eq!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .len(),
            0,
            "退避未到期不应被领取"
        );

        // 时间流转后可重新领取，不会永久卡住。
        set_log_time(&conn, log.id, now_millis() - 1).await;
        assert_eq!(
            pending_logs(&conn, 1, direction::UPLOAD, 10)
                .await
                .expect("pending logs")
                .len(),
            1,
            "退避到期后应重新进入队列"
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn permanent_failure_is_final_immediately() {
        let path = std::env::temp_dir().join(format!("nas-log-permanent-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let log = insert_log_file(&conn, new_log(direction::DOWNLOAD))
            .await
            .expect("insert log");
        failure_log_file(&conn, log.id, "下载", "分片下载摘要校验失败：hash 不匹配")
            .await
            .expect("record failure");

        let saved = nas_log_file::Entity::find_by_id(log.id)
            .one(&conn)
            .await
            .expect("query log")
            .expect("log exists");
        assert_eq!(saved.handle, handle::DONE);
        assert_eq!(saved.result, result::FAILURE);
        assert_eq!(
            pending_logs(&conn, 1, direction::DOWNLOAD, 10)
                .await
                .expect("pending logs")
                .len(),
            0
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
