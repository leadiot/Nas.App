use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder,
    Set,
};
use crate::sync::model::{
    gtd_handle, gtd_notice, gtd_priority, gtd_remind, gtd_sync, result, row_delete, row_status,
};

use super::entities::{nas_app_gtd_detail, nas_app_gtd_header};
use super::{next_id, now_millis};

// =================== GTD ===================

/// 待办头档的可编辑字段。
pub struct GtdHeaderInput {
    pub id: Option<i64>,
    pub title: String,
    pub remark: Option<String>,
    pub criticality: i32,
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

fn clamp_criticality(value: i32) -> i32 {
    value.clamp(gtd_priority::LEVEL_1, gtd_priority::LEVEL_4)
}

fn clamp_priority(value: i32) -> i32 {
    value.clamp(1, 3)
}

fn clamp_remind(value: i32) -> i32 {
    value.clamp(gtd_remind::CLOSE, gtd_remind::OPEN)
}

fn clamp_notice(value: i32) -> i32 {
    value.clamp(gtd_notice::NONE, gtd_notice::ALERT)
}

/// 查询待办头档，按状态、紧要性、最新修改时间排列。
pub async fn list_gtd_headers(
    conn: &DatabaseConnection,
    handle: Option<i32>,
) -> Result<Vec<nas_app_gtd_header::Model>, DbErr> {
    let mut query = nas_app_gtd_header::Entity::find()
        .filter(nas_app_gtd_header::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_gtd_header::Column::RowDelete.ne(row_delete::YES));

    if let Some(handle) =
        handle.filter(|value| (gtd_handle::TODO..=gtd_handle::DONE).contains(value))
    {
        query = query.filter(nas_app_gtd_header::Column::Handle.eq(handle));
    }

    query
        .order_by_asc(nas_app_gtd_header::Column::Handle)
        .order_by_asc(nas_app_gtd_header::Column::Criticality)
        .order_by_asc(nas_app_gtd_header::Column::ModifyTime)
        .order_by_desc(nas_app_gtd_header::Column::Id)
        .all(conn)
        .await
}

pub async fn get_gtd_header(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<nas_app_gtd_header::Model>, DbErr> {
    nas_app_gtd_header::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新待办头档，改动后重新进入待同步状态。
pub async fn save_gtd_header(
    conn: &DatabaseConnection,
    input: GtdHeaderInput,
) -> Result<nas_app_gtd_header::Model, DbErr> {
    let title = input.title.trim();
    if title.is_empty() {
        return Err(DbErr::Custom("任务标题不能为空".to_string()));
    }

    let title: String = title.chars().take(256).collect();
    let remark = optional_text(input.remark, 1024);
    let cron = optional_text(input.cron, 128);
    let criticality = clamp_criticality(input.criticality);
    let priority = clamp_priority(input.priority);
    let remind = clamp_remind(input.remind);
    let notice = clamp_notice(input.notice);
    let handle = input.handle.clamp(0, gtd_handle::DONE);
    let last_time = input.last_time.max(0);
    let next_time = input.next_time.max(0);
    let time = now_millis();

    if let Some(id) = input.id {
        if nas_app_gtd_header::Entity::find_by_id(id).one(conn).await?.is_some() {
            let model = nas_app_gtd_header::ActiveModel {
                id: Set(id),
                title: Set(title),
                remark: Set(remark),
                criticality: Set(criticality),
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
    nas_app_gtd_header::ActiveModel {
        id: Set(id),
        cat_id: Set(0),
        title: Set(title),
        remark: Set(remark),
        criticality: Set(criticality),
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
        let Some(existing) = nas_app_gtd_header::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            nas_app_gtd_detail::Entity::delete_many()
                .filter(nas_app_gtd_detail::Column::HeaderId.eq(*id))
                .exec(conn)
                .await?;
            affected += nas_app_gtd_header::Entity::delete_by_id(*id).exec(conn).await?.rows_affected;
            continue;
        }

        let time = now_millis();
        let mut model: nas_app_gtd_header::ActiveModel = existing.into();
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

/// 复选框语义：未完成（待处理/进行中）→ 已完成，已完成 → 待处理。
/// 需要指定进行中等具体状态时，走编辑保存接口。
pub async fn toggle_gtd_handle(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<nas_app_gtd_header::Model, DbErr> {
    let existing = nas_app_gtd_header::Entity::find_by_id(id)
        .one(conn)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("任务 {id} 不存在")))?;

    let next = if existing.handle == gtd_handle::DONE {
        gtd_handle::TODO
    } else {
        gtd_handle::DONE
    };

    let time = now_millis();
    nas_app_gtd_header::ActiveModel {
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
pub async fn list_gtd_todo(conn: &DatabaseConnection) -> Result<Vec<nas_app_gtd_header::Model>, DbErr> {
    nas_app_gtd_header::Entity::find()
        .filter(nas_app_gtd_header::Column::SyncHandle.eq(gtd_sync::TODO))
        .filter(nas_app_gtd_header::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_gtd_header::Column::UpdateTime)
        .all(conn)
        .await
}

sync_mark_fns!(
    entity: nas_app_gtd_header,
    failure: mark_gtd_sync_failure,
    done: mark_gtd_sync_done,
    handle: gtd_sync::DONE,
);

/// 远端待办落库数据结构。
pub struct RemoteGtd {
    pub nas_id: i64,
    pub cat_id: i64,
    pub title: String,
    pub remark: Option<String>,
    pub criticality: i32,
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
    let criticality = clamp_criticality(remote.criticality);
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

    let existing = nas_app_gtd_header::Entity::find()
        .filter(nas_app_gtd_header::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        nas_app_gtd_header::ActiveModel {
            id: Set(next_id()),
            cat_id: Set(remote.cat_id),
            title: Set(title),
            remark: Set(remark),
            criticality: Set(criticality),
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

    if !force && remote.sync_time == local.sync_time {
        return Ok(false);
    }
    if remote.sync_time < local.sync_time && local.sync_handle == gtd_sync::TODO && !force {
        return Ok(false);
    }

    let mut model: nas_app_gtd_header::ActiveModel = local.into();
    model.cat_id = Set(remote.cat_id);
    model.title = Set(title);
    model.remark = Set(remark);
    model.criticality = Set(criticality);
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
) -> Result<Vec<nas_app_gtd_detail::Model>, DbErr> {
    nas_app_gtd_detail::Entity::find()
        .filter(nas_app_gtd_detail::Column::HeaderId.eq(header_id))
        .filter(nas_app_gtd_detail::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_gtd_detail::Column::Time)
        .order_by_asc(nas_app_gtd_detail::Column::Id)
        .all(conn)
        .await
}

pub async fn get_gtd_detail(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<nas_app_gtd_detail::Model>, DbErr> {
    nas_app_gtd_detail::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新待办明细，明细仅本地保存。
pub async fn save_gtd_detail(
    conn: &DatabaseConnection,
    input: GtdDetailInput,
) -> Result<nas_app_gtd_detail::Model, DbErr> {
    let title = optional_text(input.title, 256);
    let remark = optional_text(input.remark, 1024);
    if title.is_none() && remark.is_none() {
        return Err(DbErr::Custom("子任务内容不能为空".to_string()));
    }

    let priority = clamp_criticality(input.priority);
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
        if nas_app_gtd_detail::Entity::find_by_id(id).one(conn).await?.is_some() {
            nas_app_gtd_detail::ActiveModel {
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
    nas_app_gtd_detail::ActiveModel {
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

    let result = nas_app_gtd_detail::Entity::delete_many()
        .filter(nas_app_gtd_detail::Column::Id.is_in(ids.to_vec()))
        .exec(conn)
        .await?;

    Ok(result.rows_affected)
}

#[cfg(test)]
mod gtd_task_tests {
    use super::*;

    use sea_orm::Database;

    use super::super::schema::{
        ensure_version_table, exec_sql, has_table, init, remove_test_database, setup_schema,
        write_db_version,
    };

    fn header_input(title: &str, criticality: i32, next_time: i64) -> GtdHeaderInput {
        GtdHeaderInput {
            id: None,
            title: title.to_string(),
            remark: Some("备注".to_string()),
            criticality,
            priority: 2,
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
            criticality: gtd_priority::LEVEL_2,
            priority: 2,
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

        // 复选框：未完成 → 已完成 → 待处理（不再经过进行中）。
        let toggled = toggle_gtd_handle(&conn, low.id).await.expect("toggle");
        assert_eq!(toggled.handle, gtd_handle::DONE);
        let toggled = toggle_gtd_handle(&conn, low.id).await.expect("toggle");
        assert_eq!(toggled.handle, gtd_handle::TODO);

        // 进行中同样按“未完成”处理，一次点击直接完成；随后恢复待处理以免干扰后续断言。
        let doing = save_gtd_header(
            &conn,
            GtdHeaderInput {
                id: Some(low.id),
                title: low.title.clone(),
                remark: low.remark.clone(),
                criticality: low.criticality,
                priority: low.priority,
                remind: low.remind,
                notice: low.notice,
                cron: low.cron.clone(),
                last_time: low.last_time,
                next_time: low.next_time,
                handle: gtd_handle::DOING,
            },
        )
        .await
        .expect("set doing task");
        let toggled = toggle_gtd_handle(&conn, doing.id).await.expect("toggle doing");
        assert_eq!(toggled.handle, gtd_handle::DONE);
        let toggled = toggle_gtd_handle(&conn, low.id).await.expect("toggle back");
        assert_eq!(toggled.handle, gtd_handle::TODO);

        let updated = save_gtd_header(
            &conn,
            GtdHeaderInput {
                id: Some(medium.id),
                title: "  改期任务  ".to_string(),
                remark: Some("   ".to_string()),
                criticality: 9,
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
        assert_eq!(updated.criticality, gtd_priority::LEVEL_4);
        assert_eq!(updated.priority, 3);
        assert_eq!(updated.remind, gtd_remind::OPEN);
        assert_eq!(updated.notice, gtd_notice::ALERT);
        assert_eq!(updated.handle, gtd_handle::DONE);
        assert_eq!(updated.next_time, 0);
        assert_eq!(updated.sync_handle, gtd_sync::TODO);

        let empty = GtdHeaderInput {
            id: None,
            title: "   ".to_string(),
            remark: None,
            criticality: gtd_priority::LEVEL_1,
            priority: 2,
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
    async fn migrates_gtd_task_to_nas_app_gtd_header() {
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

        setup_schema(&conn, &path).await.expect("upgrade schema");

        assert!(has_table(&conn, "nas_app_gtd_header").await.expect("new header"));
        assert!(has_table(&conn, "nas_app_gtd_detail").await.expect("new detail"));
        assert!(!has_table(&conn, "gtd_task").await.expect("old table dropped"));

        let row = get_gtd_header(&conn, 5)
            .await
            .expect("read header")
            .expect("migrated");
        assert_eq!(row.title, "旧任务");
        assert_eq!(row.remark.as_deref(), Some("旧备注"));
        assert_eq!(row.criticality, gtd_priority::LEVEL_1);
        assert_eq!(row.priority, 2);
        assert_eq!(row.handle, gtd_handle::DONE);
        assert_eq!(row.next_time, 100000);
        assert_eq!(row.remind, gtd_remind::CLOSE);
        assert_eq!(row.notice, gtd_notice::NONE);
        assert_eq!(row.source.as_deref(), Some("nas"));
        assert_eq!(row.row_delete, row_delete::NO);
        assert_eq!(row.sync_handle, gtd_sync::TODO);
        assert_eq!(row.modify_time, 1700000000000);

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
