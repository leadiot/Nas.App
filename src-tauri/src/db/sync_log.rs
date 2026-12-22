use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbErr,
    EntityTrait, PaginatorTrait, QueryFilter, QueryOrder, QuerySelect, Set, Statement,
};
use std::collections::{HashMap, HashSet};
use crate::sync::model::{
    direction, file_type, handle, is_transient_error, kind, opt, result, retry_backoff_millis,
    row_status, scan, source, DEFAULT_VER, MAX_RETRY, NETWORK_RETRY_MILLIS, NORMAL_ID,
    STALE_LOG_MILLIS, VIRTUAL_TAG,
};
use crate::sync::rules::RuleSet;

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

/// 终态记录即 handle = DONE（处理成功或重试耗尽后的最终失败）。
/// 重新同步只针对终态行，待处理 / 退避重排 / 进行中的行不参与。
fn done_condition() -> Condition {
    Condition::all().add(nas_log_file::Column::Handle.eq(handle::DONE))
}

/// 可清理条件：除「同步中」（handle = RUNNING）外都可删除，
/// 待处理 / 暂停中 / 已完成及其它的历史状态一并允许清理。
fn not_running_condition() -> Condition {
    Condition::all().add(nas_log_file::Column::Handle.ne(handle::RUNNING))
}

pub async fn delete_sync_logs(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    if ids.is_empty() {
        return Ok(0);
    }

    let result = nas_log_file::Entity::delete_many()
        .filter(nas_log_file::Column::Id.is_in(ids.to_vec()))
        .filter(not_running_condition())
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

/// 清理同步日志：keep_days 为空时清空全部，否则清理指定天数之前的记录。
/// 同步中（handle = RUNNING）的记录始终保留，其余状态按时间清理。
pub async fn clear_sync_logs(
    conn: &DatabaseConnection,
    keep_days: Option<i32>,
) -> Result<u64, DbErr> {
    let mut query = nas_log_file::Entity::delete_many()
        .filter(not_running_condition());

    if let Some(days) = keep_days {
        let days = days.clamp(1, 3650) as i64;
        let before = now_millis() - days * 86_400_000;
        query = query.filter(nas_log_file::Column::CreateTime.lt(before));
    }

    let result = query.exec(conn).await?;

    Ok(result.rows_affected)
}

/// 将选中日志重置为待处理，供同步引擎重新消费；终态（handle = DONE）的记录都可重试。
pub async fn retry_sync_logs(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut updated = 0;
    let time = now_millis();

    for id in ids {
        let Some(existing) = nas_log_file::Entity::find_by_id(*id)
            .filter(done_condition())
            .one(conn)
            .await?
        else {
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
        .filter(nas_res_file::Column::IsDelete.eq(0))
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
        update_time: Set(time),
    };

    model.insert(conn).await
}

#[cfg(test)]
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
        .filter(nas_res_file::Column::IsDelete.eq(0))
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
        .filter(nas_res_file::Column::IsDelete.eq(0))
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

pub async fn list_res_all(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Vec<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::IsDelete.eq(0))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await
}

/// 查询已成功上传且当前无本地变更的文件台账，供定期清理本地原始文件使用。
pub async fn list_uploaded_normal_docs(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Vec<nas_res_file::Model>, DbErr> {
    nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::FileType.eq(file_type::DOC))
        .filter(nas_res_file::Column::IsDelete.eq(0))
        .filter(nas_res_file::Column::NasId.gt(0))
        .filter(nas_res_file::Column::Scan.eq(scan::NORMAL))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await
}

#[cfg(test)]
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

pub async fn insert_res_file<C>(
    conn: &C,
    input: NewResFile,
) -> Result<nas_res_file::Model, DbErr>
where
    C: ConnectionTrait,
{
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
        update_time: Set(time),
    };

    model.insert(conn).await
}

pub async fn set_res_scan_one<C>(conn: &C, id: i64, scan: i32) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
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
/// 避免被删除判定误判为本地删除而触发远端删除。
/// `dir_path` 为该目录的虚拟路径（如根目录为 `nas:/`）。
pub async fn set_res_scan_subtree<C>(
    conn: &C,
    folder_id: i64,
    dir_path: &str,
    scan: i32,
) -> Result<u64, DbErr>
where
    C: ConnectionTrait,
{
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
        .filter(nas_res_file::Column::IsDelete.eq(0))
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

/// 把目录内所有非 NORMAL 的扫描状态复位为 NORMAL。
///
/// 全量扫描改为「快照差集」判定后不再依赖 TODO 标记，这里只负责清理上一轮中断
/// 留下的 CREATE / CHANGE / DELETE / ERROR / DOWNLOAD 残留。
pub async fn normalize_res_scan<C>(conn: &C, folder_id: i64) -> Result<u64, DbErr>
where
    C: ConnectionTrait,
{
    let result = nas_res_file::Entity::update_many()
        .col_expr(nas_res_file::Column::Scan, sea_orm::sea_query::Expr::value(scan::NORMAL))
        .col_expr(
            nas_res_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now_millis()),
        )
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::Scan.ne(scan::NORMAL))
        .filter(nas_res_file::Column::IsDelete.eq(0))
        .filter(nas_res_file::Column::RowStatus.ne(row_status::DELETED))
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

pub async fn set_res_meta<C>(
    conn: &C,
    id: i64,
    size: i64,
    modify_time: i64,
    scan: i32,
) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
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

pub async fn set_res_nas_id<C>(conn: &C, id: i64, nas_id: i64) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
    let model = nas_res_file::ActiveModel {
        id: Set(id),
        nas_id: Set(nas_id),
        update_time: Set(now_millis()),
        ..Default::default()
    };
    model.update(conn).await?;

    Ok(())
}

pub async fn set_res_parent<C>(
    conn: &C,
    id: i64,
    parent_id: i64,
    name: &str,
    path: &str,
) -> Result<(), DbErr>
where
    C: ConnectionTrait,
{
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

/// 当前记录是否被删除：`is_delete = p_delete || s_delete`。
/// 抽成纯函数便于单测，也避免恢复时把「上级已删除」的子记录误判为活跃。
pub fn is_deleted(p_delete: i32, s_delete: i32) -> i32 {
    if p_delete != 0 || s_delete != 0 {
        1
    } else {
        0
    }
}

/// 进回收站：设 `s_delete` / `is_delete`，`row_status` 保持 ENABLED 不动。
/// `update_time = now_millis()` 即删除发生时刻，是回收站清理的唯一时间依据；
/// `modify_time`（文件最后修改时间）不修改、不参与清理。
/// `deleted=false` 用于 move 失败时回滚，必须先读回 `p_delete` 再计算 `is_delete`。
pub async fn set_res_deleted(
    conn: &DatabaseConnection,
    id: i64,
    deleted: bool,
) -> Result<(), DbErr> {
    let Some(existing) = nas_res_file::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };
    let p_delete = existing.p_delete;
    let s_delete = if deleted { 1 } else { 0 };
    let mut model: nas_res_file::ActiveModel = existing.into();
    model.s_delete = Set(s_delete);
    model.is_delete = Set(is_deleted(p_delete, s_delete));
    model.scan = Set(scan::NORMAL);
    model.update_time = Set(now_millis());
    model.update(conn).await?;

    Ok(())
}

/// 目录被逻辑删除时，子记录标记「上级被删」（`p_delete=1`），不覆盖自身 `s_delete`。
/// `deleted=false` 用于 move 失败时回滚。
pub async fn set_res_parent_deleted(
    conn: &DatabaseConnection,
    id: i64,
    deleted: bool,
) -> Result<(), DbErr> {
    let Some(existing) = nas_res_file::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };
    let s_delete = existing.s_delete;
    let p_delete = if deleted { 1 } else { 0 };
    let mut model: nas_res_file::ActiveModel = existing.into();
    model.p_delete = Set(p_delete);
    model.is_delete = Set(is_deleted(p_delete, s_delete));
    model.update_time = Set(now_millis());
    model.update(conn).await?;

    Ok(())
}

/// 按 `nas_id` 查已删除台账，返回删除发生时刻（毫秒）。
/// 多条已删记录按 `update_time` 取最新；不按 `row_status` 过滤以兼容历史数据。
#[cfg(test)]
pub async fn find_deleted_res_by_nas_id(
    conn: &DatabaseConnection,
    nas_id: i64,
) -> Result<Option<i64>, DbErr> {
    let model = nas_res_file::Entity::find()
        .filter(nas_res_file::Column::NasId.eq(nas_id))
        .filter(nas_res_file::Column::IsDelete.eq(1))
        .filter(nas_res_file::Column::SDelete.eq(1))
        .order_by_desc(nas_res_file::Column::UpdateTime)
        .one(conn)
        .await?;
    Ok(model.map(|item| item.update_time))
}

/// 一次性载入指定同步目录的已删除台账：`(folder_id, nas_id) -> 最新的 update_time（毫秒）`。
/// 供跨天清理遍历副本目录时直接查 Map，避免每个副本一次 DB 查询。
/// 必须带目录维度：多同步目录并行清理时，A 目录的清理不能清掉 B 目录副本的保底台账。
pub async fn deleted_res_times(
    conn: &DatabaseConnection,
    folder_ids: &[i64],
) -> Result<HashMap<(i64, i64), i64>, DbErr> {
    if folder_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.is_in(folder_ids.to_vec()))
        .filter(nas_res_file::Column::IsDelete.eq(1))
        .filter(nas_res_file::Column::SDelete.eq(1))
        .all(conn)
        .await?;
    let mut times: HashMap<(i64, i64), i64> = HashMap::new();
    for row in rows {
        if row.nas_id <= 0 {
            continue;
        }
        times
            .entry((row.folder_id, row.nas_id))
            .and_modify(|time| *time = (*time).max(row.update_time))
            .or_insert(row.update_time);
    }
    Ok(times)
}

/// 物理清理指定同步目录的已删除台账行（含目录级联的 `p_delete=1` 子行）。
/// cutoff 必须与副本清理同源同单位（毫秒）。
pub async fn purge_deleted_res(
    conn: &DatabaseConnection,
    folder_ids: &[i64],
    cutoff_ms: i64,
) -> Result<u64, DbErr> {
    if folder_ids.is_empty() {
        return Ok(0);
    }
    let result = nas_res_file::Entity::delete_many()
        .filter(nas_res_file::Column::FolderId.is_in(folder_ids.to_vec()))
        .filter(nas_res_file::Column::IsDelete.eq(1))
        .filter(nas_res_file::Column::UpdateTime.lt(cutoff_ms))
        .exec(conn)
        .await?;
    Ok(result.rows_affected)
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
    /// 日志来源，见 sync::model::source。
    pub source: i32,
    /// 来源备注，文件系统事件为空。
    pub remark: Option<String>,
    pub ver: i64,
}

pub async fn insert_log_file<C>(
    conn: &C,
    input: NewLogFile,
) -> Result<nas_log_file::Model, DbErr>
where
    C: ConnectionTrait,
{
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
        source: Set(input.source),
        remark: Set(input.remark),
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

/// 为「加规则时删除」入队一条上传方向的删除日志：只删远端，不碰本地文件。
/// 台账行按 id + folder_id 双重校验归属；返回日志 id，台账缺失时返回 None。
/// 上传阶段据此拿 nas_id 调远端删除并清理台账（见 sync/upload.rs 的 DELETE 分支）。
pub async fn enqueue_rule_delete<C>(
    conn: &C,
    folder_id: i64,
    res_id: i64,
    source: i32,
    remark: &str,
) -> Result<Option<i64>, DbErr>
where
    C: ConnectionTrait,
{
    let Some(model) = nas_res_file::Entity::find_by_id(res_id)
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .one(conn)
        .await?
    else {
        return Ok(None);
    };

    let log = insert_log_file(
        conn,
        NewLogFile {
            folder_id: model.folder_id,
            dir_id: model.dir_id,
            res_id: model.id,
            name: model.name,
            path: model.path,
            hash: model.hash,
            size: model.size,
            modify_time: model.modify_time,
            file_type: model.file_type,
            kind: model.kind,
            opt: opt::DELETE,
            dir: direction::UPLOAD,
            src: None,
            source,
            remark: Some(remark.to_string()),
            ver: model.ver,
        },
    )
    .await?;
    Ok(Some(log.id))
}

/// 按规则命中的待删除台账项；目录命中时只保留顶层目录，子孙项不再单独入队。
#[derive(Debug, Clone)]
pub struct RuleDeleteTarget {
    pub res_id: i64,
    pub path: String,
    pub is_dir: bool,
    pub nas_id: i64,
}

/// 遍历目录台账，按给定规则筛出可删除项（仅本次生成的规则）。
pub async fn list_rule_delete_targets<C>(
    conn: &C,
    folder_id: i64,
    rules: &RuleSet,
) -> Result<Vec<RuleDeleteTarget>, DbErr>
where
    C: ConnectionTrait,
{
    let models = nas_res_file::Entity::find()
        .filter(nas_res_file::Column::FolderId.eq(folder_id))
        .filter(nas_res_file::Column::IsDelete.eq(0))
        .filter(nas_res_file::Column::RowStatus.eq(row_status::ENABLED))
        .all(conn)
        .await?;
    let mut targets = Vec::new();
    for model in models {
        if model.nas_id <= 0 {
            continue;
        }
        let relative = model
            .path
            .trim_start_matches(VIRTUAL_TAG)
            .trim_start_matches('/')
            .replace('\\', "/");
        if relative.is_empty() {
            continue;
        }
        let is_dir = model.file_type == file_type::DIR;
        if rules.is_ignored(&relative, is_dir) {
            targets.push(RuleDeleteTarget {
                res_id: model.id,
                path: relative,
                is_dir,
                nas_id: model.nas_id,
            });
        }
    }

    // 路径短的先判定：命中目录后，其下所有台账项（含嵌套目录）都归到该顶层目录。
    targets.sort_by(|a, b| a.path.len().cmp(&b.path.len()).then_with(|| a.path.cmp(&b.path)));
    let mut kept = Vec::new();
    let mut dirs: Vec<String> = Vec::new();
    for target in targets {
        if dirs.iter().any(|dir| target.path.starts_with(&format!("{dir}/"))) {
            continue;
        }
        if target.is_dir {
            dirs.push(target.path.clone());
        }
        kept.push(target);
    }
    Ok(kept)
}

/// 批量入队规则删除日志，返回（入队数，跳过数）。
pub async fn enqueue_rule_delete_batch<C>(
    conn: &C,
    folder_id: i64,
    targets: &[RuleDeleteTarget],
    remark: &str,
) -> Result<(i64, i64), DbErr>
where
    C: ConnectionTrait,
{
    let mut queued = 0;
    let mut skipped = 0;
    for target in targets {
        if target.nas_id <= 0
            || has_pending_log(conn, folder_id, direction::UPLOAD, target.res_id, opt::DELETE)
                .await?
        {
            skipped += 1;
            continue;
        }
        if enqueue_rule_delete(conn, folder_id, target.res_id, source::USER, remark)
            .await?
            .is_some()
        {
            queued += 1;
        } else {
            skipped += 1;
        }
    }
    Ok((queued, skipped))
}

pub async fn has_pending_log<C>(
    conn: &C,
    folder_id: i64,
    dir: i32,
    res_id: i64,
    opt: i32,
) -> Result<bool, DbErr>
where
    C: ConnectionTrait,
{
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

/// 预载目录内未完成日志的 `(res_id, opt)` 键，批量入队前在内存判重。
pub async fn pending_log_keys(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir: i32,
) -> Result<HashSet<(i64, i32)>, DbErr> {
    let rows = nas_log_file::Entity::find()
        .select_only()
        .column(nas_log_file::Column::ResId)
        .column(nas_log_file::Column::Opt)
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Dir.eq(dir))
        .filter(nas_log_file::Column::Handle.ne(handle::DONE))
        .into_tuple::<(i64, i32)>()
        .all(conn)
        .await?;

    Ok(rows.into_iter().collect())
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

/// 与 pending_logs 相同，但只取 id 不大于 cutoff 的日志：手动同步只排空触发前的队列。
pub async fn pending_logs_upto(
    conn: &DatabaseConnection,
    folder_id: i64,
    dir: i32,
    limit: u64,
    cutoff: i64,
) -> Result<Vec<nas_log_file::Model>, DbErr> {
    nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Dir.eq(dir))
        .filter(nas_log_file::Column::Id.lte(cutoff))
        .filter(claimable(now_millis()))
        .order_by_asc(nas_log_file::Column::Id)
        .limit(limit.clamp(1, 200))
        .all(conn)
        .await
}

/// 目录当前最新的日志 id（id 为单调递增的时间戳），手动同步用作队列上限。
pub async fn max_log_id(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<Option<i64>, DbErr> {
    let row = nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .order_by_desc(nas_log_file::Column::Id)
        .one(conn)
        .await?;
    Ok(row.map(|item| item.id))
}

/// 截止 cutoff 内尚未终态的日志数量（含退避等待中的），用于手动同步判断是否排空。
pub async fn unfinished_logs(
    conn: &DatabaseConnection,
    folder_id: i64,
    cutoff: i64,
) -> Result<u64, DbErr> {
    nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Id.lte(cutoff))
        .filter(nas_log_file::Column::Handle.ne(handle::DONE))
        .count(conn)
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

/// 网络恢复后按需复活：只重新排队可自愈的失败（网络、鉴权、IO 等），
/// 协议级永久错误（摘要校验、参数错误等）保持终态，避免每恢复一次就重试一遍。
pub async fn revive_transient_failed_logs(
    conn: &DatabaseConnection,
    folder_id: i64,
) -> Result<u64, DbErr> {
    let rows = nas_log_file::Entity::find()
        .filter(nas_log_file::Column::FolderId.eq(folder_id))
        .filter(nas_log_file::Column::Handle.eq(handle::DONE))
        .filter(nas_log_file::Column::Result.eq(result::FAILURE))
        .all(conn)
        .await?;
    let ids: Vec<i64> = rows
        .into_iter()
        .filter(|row| {
            row.message
                .as_deref()
                .map(is_transient_error)
                .unwrap_or(true)
        })
        .map(|row| row.id)
        .collect();
    if ids.is_empty() {
        return Ok(0);
    }

    retry_sync_logs(conn, &ids).await
}

/// 一次 GROUP BY 统计全部目录的待处理日志数，返回 `(folder_id, dir) -> count`。
pub async fn folder_pending_counts(
    conn: &DatabaseConnection,
) -> Result<HashMap<(i64, i32), u64>, DbErr> {
    let rows = conn
        .query_all(Statement::from_sql_and_values(
            conn.get_database_backend(),
            "SELECT folder_id, dir, COUNT(*) AS qty FROM nas_log_file \
             WHERE handle <> ? GROUP BY folder_id, dir",
            [handle::DONE.into()],
        ))
        .await?;

    let mut counts = HashMap::new();
    for row in rows {
        let folder_id: i64 = row.try_get("", "folder_id")?;
        let dir: i32 = row.try_get("", "dir")?;
        let qty: i64 = row.try_get("", "qty")?;
        counts.insert((folder_id, dir), qty as u64);
    }

    Ok(counts)
}

/// CAS 领取日志：只有仍处于可领取状态（待处理且退避到期，或处理中已超时）才置为 RUNNING。
/// 返回是否领取成功；未领取到说明别的执行体已抢走，调用方必须跳过。
pub async fn mark_log_doing(conn: &DatabaseConnection, id: i64) -> Result<bool, DbErr> {
    let now = now_millis();
    let result = nas_log_file::Entity::update_many()
        .col_expr(
            nas_log_file::Column::Handle,
            sea_orm::sea_query::Expr::value(handle::RUNNING),
        )
        .col_expr(
            nas_log_file::Column::UpdateTime,
            sea_orm::sea_query::Expr::value(now),
        )
        .filter(nas_log_file::Column::Id.eq(id))
        .filter(claimable(now))
        .exec(conn)
        .await?;

    Ok(result.rows_affected == 1)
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

/// 失败类别：网络不可达不计入重试次数，避免长时间断网把任务判死。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FailureKind {
    Normal,
    Network,
}

/// 失败计数：临时故障按指数退避重新排队，永久错误或次数耗尽才判最终失败。
///
/// 退避不新增数据库列，而是复用 update_time 作为「下次可领取时间」；
/// `claimable` 会跳过 PENDING 且 update_time 仍在未来的日志。
/// 判死后的日志仍可由 `revive_failed_logs` 在令牌/网络恢复时重新排队。
/// 网络类失败（`FailureKind::Network`）只做固定间隔延后，既不涨重试次数也不判死。
pub async fn failure_log_file(
    conn: &DatabaseConnection,
    id: i64,
    tag: &str,
    message: &str,
    kind: FailureKind,
) -> Result<(), DbErr> {
    let Some(existing) = nas_log_file::Entity::find_by_id(id).one(conn).await? else {
        return Err(DbErr::RecordNotFound(format!("同步日志不存在: {id}")));
    };

    let now = now_millis();
    let network = kind == FailureKind::Network;
    let retry = if network {
        existing.retry_qty
    } else {
        existing.retry_qty + 1
    };
    let transient = is_transient_error(message);
    let final_failure = !network && (!transient || retry >= MAX_RETRY);
    let delay = if final_failure {
        0
    } else if network {
        NETWORK_RETRY_MILLIS
    } else {
        retry_backoff_millis(retry, id)
    };
    let text = if network {
        format!(
            "【{tag}】{message}（网络不可用，{} 秒后重试）",
            (delay + 999) / 1000
        )
    } else if !transient {
        format!("【{tag}】{message}（不可重试，直接结束）")
    } else if final_failure {
        format!("【{tag}】{message}（重试{retry}次后失败，可由恢复机制重新排队）")
    } else {
        format!(
            "【{tag}】{message}（第{retry}次重试，{} 秒后继续）",
            (delay + 999) / 1000
        )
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
            source: source::SYSTEM,
            remark: None,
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

        assert!(mark_log_doing(&conn, log.id).await.expect("mark doing"));
        assert!(
            !mark_log_doing(&conn, log.id).await.expect("second claim"),
            "同一日志不能被重复领取"
        );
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
    async fn log_maintenance_deletes_every_status_except_running() {
        let path = std::env::temp_dir().join(format!("nas-log-terminal-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        let running = insert_log_file(&conn, new_log(direction::UPLOAD))
            .await
            .expect("insert running log");
        let pending = insert_log_file(&conn, NewLogFile {
            res_id: 3,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert pending log");
        let done = insert_log_file(&conn, NewLogFile {
            res_id: 4,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert done log");
        let failed = insert_log_file(&conn, NewLogFile {
            res_id: 5,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert failed log");
        let paused = insert_log_file(&conn, NewLogFile {
            res_id: 6,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert paused log");
        let paused_row = nas_log_file::Entity::find_by_id(paused.id)
            .one(&conn)
            .await
            .expect("query paused log")
            .expect("paused log exists");
        let mut paused_model: nas_log_file::ActiveModel = paused_row.into();
        paused_model.handle = Set(handle::PAUSED);
        paused_model.update(&conn).await.expect("pause log");
        assert!(mark_log_doing(&conn, running.id).await.expect("claim"));
        success_log_file(&conn, done.id).await.expect("done");
        failure_log_file(&conn, failed.id, "上传", "参数错误", FailureKind::Normal)
            .await
            .expect("failed");

        assert_eq!(
            delete_sync_logs(&conn, &[running.id, pending.id, done.id, failed.id, paused.id])
                .await
                .expect("delete non-running logs"),
            4,
            "除同步中外，待处理 / 暂停中 / 已完成（含失败）都允许删除"
        );
        assert_eq!(
            retry_sync_logs(&conn, &[running.id, pending.id])
                .await
                .expect("retry finished only"),
            0,
            "进行中与待处理的日志不参与重新同步"
        );

        let retried = insert_log_file(&conn, NewLogFile {
            res_id: 6,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert retry log");
        success_log_file(&conn, retried.id).await.expect("retried done");
        assert_eq!(
            retry_sync_logs(&conn, &[retried.id])
                .await
                .expect("retry successful log"),
            1,
            "处理成功的日志同样允许重新同步"
        );

        let saved = nas_log_file::Entity::find_by_id(running.id)
            .one(&conn)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(saved.handle, handle::RUNNING);
        assert_eq!(saved.retry_qty, 0);

        let missing = failure_log_file(&conn, 999_999, "上传", "网络错误", FailureKind::Normal)
            .await
            .expect_err("缺失日志必须报错而非静默成功");
        assert!(matches!(missing, DbErr::RecordNotFound(_)));

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn clear_logs_keeps_running_rows() {
        let path = std::env::temp_dir().join(format!("nas-log-clear-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        let running = insert_log_file(&conn, new_log(direction::UPLOAD))
            .await
            .expect("insert running log");
        assert!(mark_log_doing(&conn, running.id).await.expect("claim"));
        let pending = insert_log_file(&conn, NewLogFile {
            res_id: 7,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert pending log");

        assert_eq!(
            clear_sync_logs(&conn, None).await.expect("clear all logs"),
            1,
            "清空全部时只跳过同步中的记录"
        );
        assert!(
            nas_log_file::Entity::find_by_id(running.id)
                .one(&conn).await.expect("query running log").is_some(),
            "同步中的记录必须保留"
        );
        assert!(
            nas_log_file::Entity::find_by_id(pending.id)
                .one(&conn).await.expect("query pending log").is_none(),
            "待处理记录应被清理"
        );

        // 按天数清理同样跳过同步中，且只删过期记录。
        let old = insert_log_file(&conn, NewLogFile {
            res_id: 8,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert old log");
        let old_row = nas_log_file::Entity::find_by_id(old.id)
            .one(&conn).await.expect("query old log").expect("old log exists");
        let mut old_model: nas_log_file::ActiveModel = old_row.into();
        old_model.create_time = Set(now_millis() - 40 * 86_400_000);
        old_model.update(&conn).await.expect("age old log");
        let recent = insert_log_file(&conn, NewLogFile {
            res_id: 9,
            ..new_log(direction::UPLOAD)
        })
        .await
        .expect("insert recent log");

        assert_eq!(
            clear_sync_logs(&conn, Some(30)).await.expect("clear old logs"),
            1,
            "按天数清理只删除过期且非同步中的记录"
        );
        assert!(
            nas_log_file::Entity::find_by_id(running.id)
                .one(&conn).await.expect("query running log").is_some(),
            "同步中的记录仍须保留"
        );
        assert!(
            nas_log_file::Entity::find_by_id(recent.id)
                .one(&conn).await.expect("query recent log").is_some(),
            "未过期的记录不应清理"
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
            failure_log_file(&conn, failed.id, "上传", "令牌已过期", FailureKind::Normal)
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
        failure_log_file(&conn, log.id, "上传", "网络错误: 连接超时", FailureKind::Normal)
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
    async fn network_failure_never_exhausts_retry_budget() {
        let path = std::env::temp_dir().join(format!("nas-log-network-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let log = insert_log_file(&conn, new_log(direction::UPLOAD))
            .await
            .expect("insert log");
        // 连续断网超过重试上限：既不涨重试次数，也不判死。
        for _ in 0..(MAX_RETRY + 2) {
            set_log_time(&conn, log.id, now_millis() - 1).await;
            failure_log_file(&conn, log.id, "上传", "网络错误: 连接失败", FailureKind::Network)
                .await
                .expect("record network failure");
        }

        let saved = nas_log_file::Entity::find_by_id(log.id)
            .one(&conn)
            .await
            .expect("query log")
            .expect("log exists");
        assert_eq!(saved.handle, handle::PENDING, "断网不应把任务判死");
        assert_eq!(saved.result, result::NONE);
        assert_eq!(saved.retry_qty, 0, "网络类失败不占用重试次数");
        assert!(saved.message.unwrap_or_default().contains("网络不可用"));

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
        failure_log_file(&conn, log.id, "下载", "分片下载摘要校验失败：hash 不匹配", FailureKind::Normal)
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

    fn new_res(nas_id: i64) -> NewResFile {
        NewResFile {
            folder_id: 1,
            dir_id: NORMAL_ID,
            file_type: file_type::DOC,
            kind: kind::NONE,
            name: format!("r{nas_id}.txt"),
            path: format!("nas:/r{nas_id}.txt"),
            hash: None,
            size: 3,
            modify_time: 111,
            scan: scan::NORMAL,
            nas_id,
            ver: DEFAULT_VER,
        }
    }

    #[test]
    fn is_delete_follows_parent_or_self() {
        assert_eq!(is_deleted(0, 0), 0);
        assert_eq!(is_deleted(1, 0), 1);
        assert_eq!(is_deleted(0, 1), 1);
        assert_eq!(is_deleted(1, 1), 1);
    }

    #[tokio::test]
    async fn logical_delete_keeps_row_freezes_modify_time_and_can_rollback() {
        let path = std::env::temp_dir().join(format!("nas-res-delete-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        let row = insert_res_file(&conn, new_res(9001))
            .await
            .expect("insert res");

        set_res_deleted(&conn, row.id, true).await.expect("mark deleted");
        let saved = nas_res_file::Entity::find_by_id(row.id)
            .one(&conn)
            .await
            .expect("query")
            .expect("row exists");
        assert_eq!(saved.s_delete, 1);
        assert_eq!(saved.is_delete, 1);
        assert_eq!(saved.row_status, row_status::ENABLED, "row_status 仅表示记录是否有效");
        assert_eq!(saved.modify_time, row.modify_time, "删除不改 modify_time");
        assert!(saved.update_time > row.modify_time, "update_time 写为删除时刻");
        assert!(
            find_res_by_path(&conn, 1, &row.path).await.unwrap().is_none(),
            "常规查询不再命中已删记录，update_time 不会被续期"
        );
        assert_eq!(
            find_deleted_res_by_nas_id(&conn, 9001).await.unwrap(),
            Some(saved.update_time),
            "台账按 nas_id 可读到删除时刻"
        );

        // move 失败回滚后记录重新可查，文件不会被当新文件重新上传。
        set_res_deleted(&conn, row.id, false).await.expect("rollback");
        assert!(find_res_by_path(&conn, 1, &row.path).await.unwrap().is_some());

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn parent_delete_keeps_self_flag_and_purges_expired_rows() {
        let path = std::env::temp_dir().join(format!("nas-res-parent-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        let parent = insert_res_file(&conn, new_res(9100)).await.expect("insert parent");
        let child = insert_res_file(&conn, new_res(9101)).await.expect("insert child");

        set_res_parent_deleted(&conn, child.id, true).await.expect("mark parent deleted");
        let saved = nas_res_file::Entity::find_by_id(child.id)
            .one(&conn)
            .await
            .expect("query")
            .expect("row exists");
        assert_eq!(saved.p_delete, 1);
        assert_eq!(saved.s_delete, 0, "不覆盖自身删除标记");
        assert_eq!(saved.is_delete, 1);

        // 自身删除后再恢复，is_delete 仍为 1（上级已删）。
        set_res_deleted(&conn, child.id, true).await.unwrap();
        set_res_deleted(&conn, child.id, false).await.unwrap();
        let restored = nas_res_file::Entity::find_by_id(child.id)
            .one(&conn)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(restored.is_delete, 1);

        set_res_deleted(&conn, parent.id, true).await.unwrap();
        let parent_time = nas_res_file::Entity::find_by_id(parent.id)
            .one(&conn)
            .await
            .unwrap()
            .unwrap()
            .update_time;
        let times = deleted_res_times(&conn, &[1]).await.unwrap();
        assert_eq!(times.get(&(1, 9100)), Some(&parent_time));
        assert!(!times.contains_key(&(1, 9101)), "仅 p_delete=1 的子行不进台账");

        let purged = purge_deleted_res(&conn, &[1], now_millis() + 1).await.unwrap();
        assert_eq!(purged, 2, "目录自身与级联子行都被清理");

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn deleted_ledger_is_scoped_to_folder() {
        let path = std::env::temp_dir().join(format!("nas-res-folder-scope-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        let first = insert_res_file(&conn, new_res(9200)).await.unwrap();
        let mut input = new_res(9201);
        input.folder_id = 2;
        let second = insert_res_file(&conn, input).await.unwrap();
        set_res_deleted(&conn, first.id, true).await.unwrap();
        set_res_deleted(&conn, second.id, true).await.unwrap();

        let times = deleted_res_times(&conn, &[1]).await.unwrap();
        assert!(times.contains_key(&(1, 9200)));
        assert!(!times.contains_key(&(2, 9201)), "另一个目录的台账不参与本目录清理");

        let cutoff = now_millis() + 1;
        let purged = purge_deleted_res(&conn, &[1], cutoff).await.unwrap();
        assert_eq!(purged, 1, "只清理本目录的过期台账");
        let other = nas_res_file::Entity::find_by_id(second.id)
            .one(&conn)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(other.is_delete, 1, "其他目录台账仍在，副本保底窗口不归零");
        assert_eq!(deleted_res_times(&conn, &[2]).await.unwrap().len(), 1);

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
