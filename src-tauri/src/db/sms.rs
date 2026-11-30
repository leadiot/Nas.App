use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder,
    Set,
};
use std::collections::{HashMap as Map, HashSet};

use crate::sync::model::{note_handle, result, row_delete, row_status};

use super::entities::nas_app_sms;
use super::{next_id, now_millis};

// =================== Sms ===================

/// 新建短信未指定类型时的默认值：已发送。
const DEFAULT_SMS_TYPE: i32 = 2;
/// 短信类型取值范围，见 ScmSmsTypeEnum。
const MIN_SMS_TYPE: i32 = 1;
const MAX_SMS_TYPE: i32 = 6;

/// 短信的可编辑字段；nas_id / sync_time 仅供旧缓存导入恢复远端身份。
#[derive(Clone, Debug, Default)]
pub struct SmsInput {
    pub id: Option<i64>,
    /// 仅供旧缓存导入恢复远端身份，普通保存忽略。
    pub nas_id: i64,
    /// 仅供旧缓存导入恢复同步基线，普通保存忽略。
    pub sync_time: i64,
    pub res_id: Option<String>,
    pub address: String,
    pub body: String,
    pub date: i64,
    pub sms_type: i32,
    pub person: String,
    pub thread_id: String,
    pub protocol: i32,
    pub read: i32,
    pub status: i32,
    pub seen: i32,
    pub subject: String,
    pub service_center: String,
    pub locked: i32,
    pub error_code: i32,
    pub date_sent: i64,
    pub creator: String,
    pub priority: i32,
    pub reply_path_present: String,
    pub delivery_date: i64,
    pub locked_as: i32,
    pub source: Option<String>,
}

/// 远端短信落库所需的字段。
#[derive(Clone, Debug, Default)]
pub struct RemoteSms {
    pub nas_id: i64,
    pub res_id: String,
    pub address: String,
    pub body: String,
    pub date: i64,
    pub sms_type: i32,
    pub person: String,
    pub thread_id: String,
    pub protocol: i32,
    pub read: i32,
    pub status: i32,
    pub seen: i32,
    pub subject: String,
    pub service_center: String,
    pub locked: i32,
    pub error_code: i32,
    pub date_sent: i64,
    pub creator: String,
    pub priority: i32,
    pub reply_path_present: String,
    pub delivery_date: i64,
    pub locked_as: i32,
    pub source: String,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

fn sms_source(value: Option<&str>) -> String {
    let source = value.unwrap_or_default().trim();
    if source.is_empty() {
        "nas".to_string()
    } else {
        source.to_string()
    }
}

fn sms_res_id(value: Option<&str>) -> String {
    value.unwrap_or_default().trim().to_string()
}

fn clamp_sms_type(value: i32) -> i32 {
    if (MIN_SMS_TYPE..=MAX_SMS_TYPE).contains(&value) {
        value
    } else {
        DEFAULT_SMS_TYPE
    }
}

/// 与 Java String.hashCode 一致的稳定散列，用于生成本地记录编号。
fn java_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(unit as i32)
    })
}

/// 本地新增短信缺少来源编号时按时间和内容生成，保证同一设备内稳定唯一。
fn local_res_id(date: i64, address: &str, body: &str) -> String {
    format!("local_{date}_{}", java_hash(&format!("{address}{body}")))
}

/// 写入全部可编辑字段；新增、编辑和远端覆盖共用同一套取值规则。
fn set_sms_fields(
    model: &mut nas_app_sms::ActiveModel,
    input: &SmsInput,
    res_id: String,
    source: String,
) {
    model.res_id = Set(res_id);
    model.address = Set(input.address.clone());
    model.body = Set(input.body.clone());
    model.date = Set(input.date);
    model.sms_type = Set(clamp_sms_type(input.sms_type));
    model.person = Set(input.person.clone());
    model.thread_id = Set(input.thread_id.clone());
    model.protocol = Set(input.protocol);
    model.read = Set(input.read);
    model.status = Set(input.status);
    model.seen = Set(input.seen);
    model.subject = Set(input.subject.clone());
    model.service_center = Set(input.service_center.clone());
    model.locked = Set(input.locked);
    model.error_code = Set(input.error_code);
    model.date_sent = Set(input.date_sent);
    model.creator = Set(input.creator.clone());
    model.priority = Set(input.priority);
    model.reply_path_present = Set(input.reply_path_present.clone());
    model.delivery_date = Set(input.delivery_date);
    model.locked_as = Set(input.locked_as);
    model.source = Set(Some(source));
}

fn remote_input(remote: &RemoteSms) -> SmsInput {
    SmsInput {
        id: None,
        nas_id: 0,
        sync_time: 0,
        res_id: Some(remote.res_id.clone()),
        address: remote.address.clone(),
        body: remote.body.clone(),
        date: remote.date,
        sms_type: remote.sms_type,
        person: remote.person.clone(),
        thread_id: remote.thread_id.clone(),
        protocol: remote.protocol,
        read: remote.read,
        status: remote.status,
        seen: remote.seen,
        subject: remote.subject.clone(),
        service_center: remote.service_center.clone(),
        locked: remote.locked,
        error_code: remote.error_code,
        date_sent: remote.date_sent,
        creator: remote.creator.clone(),
        priority: remote.priority,
        reply_path_present: remote.reply_path_present.clone(),
        delivery_date: remote.delivery_date,
        locked_as: remote.locked_as,
        source: Some(remote.source.clone()),
    }
}

/// 本地短信列表，按接收时间倒序，与原生 NasAppSmsManager 一致。
pub async fn list_sms(conn: &DatabaseConnection) -> Result<Vec<nas_app_sms::Model>, DbErr> {
    nas_app_sms::Entity::find()
        .filter(nas_app_sms::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_sms::Column::RowDelete.ne(row_delete::YES))
        .order_by_desc(nas_app_sms::Column::Date)
        .order_by_desc(nas_app_sms::Column::Id)
        .all(conn)
        .await
}

pub async fn get_sms(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<nas_app_sms::Model>, DbErr> {
    nas_app_sms::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新短信；更新后重置为待同步状态。
pub async fn save_sms(
    conn: &DatabaseConnection,
    input: SmsInput,
) -> Result<nas_app_sms::Model, DbErr> {
    save_sms_inner(conn, input, true).await
}

/// `touch_date` 为 false 时保留传入的接收/送达时间，供旧缓存导入刷新字段使用。
async fn save_sms_inner(
    conn: &DatabaseConnection,
    input: SmsInput,
    touch_date: bool,
) -> Result<nas_app_sms::Model, DbErr> {
    let source = sms_source(input.source.as_deref());
    let supplied_res_id = sms_res_id(input.res_id.as_deref());
    let time = now_millis();

    if let Some(id) = input.id {
        if let Some(existing) = nas_app_sms::Entity::find_by_id(id).one(conn).await? {
            let existing_res_id = existing.res_id.clone();
            let mut model: nas_app_sms::ActiveModel = existing.into();
            let res_id = if supplied_res_id.is_empty() {
                if existing_res_id.is_empty() {
                    id.to_string()
                } else {
                    existing_res_id
                }
            } else {
                supplied_res_id
            };
            set_sms_fields(&mut model, &input, res_id, source);
            // 用户编辑后按当前时间重新计算接收与送达时间，与原生编辑页一致。
            if touch_date {
                model.date = Set(time);
                model.delivery_date = Set(time);
            }
            model.modify_time = Set(time);
            model.update_time = Set(time);
            model.sync_handle = Set(note_handle::TODO);
            model.sync_result = Set(result::NONE);
            model.sync_message = Set(String::new());
            model.update(conn).await?;

            return get_sms(conn, id)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("短信 {id} 不存在")));
        }
    }

    let id = next_id();
    let date = if input.date > 0 { input.date } else { time };
    let res_id = if supplied_res_id.is_empty() {
        local_res_id(date, &input.address, &input.body)
    } else {
        supplied_res_id
    };
    let mut model = nas_app_sms::ActiveModel {
        id: Set(id),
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
        ..Default::default()
    };
    set_sms_fields(&mut model, &input, res_id, source);
    model.date = Set(date);
    model.insert(conn).await
}

/// 删除短信：未上传的物理删除，已上传的标记为待同步的逻辑删除。
pub async fn delete_sms(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut affected = 0u64;

    for id in ids {
        let Some(existing) = nas_app_sms::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            affected += nas_app_sms::Entity::delete_by_id(*id)
                .exec(conn)
                .await?
                .rows_affected;
            continue;
        }

        let time = now_millis();
        let mut model: nas_app_sms::ActiveModel = existing.into();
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

/// 批量导入按 source + res_id upsert，返回实际处理数量。
pub async fn import_sms(conn: &DatabaseConnection, inputs: &[SmsInput]) -> Result<u32, DbErr> {
    let existing = nas_app_sms::Entity::find()
        .filter(nas_app_sms::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await?;
    let mut existing_by_key: Map<(String, String), nas_app_sms::Model> = Map::new();
    let mut nas_ids = HashSet::new();
    for item in existing {
        if item.nas_id > 0 {
            nas_ids.insert(item.nas_id);
        }
        let key = (
            sms_source(item.source.as_deref()).to_lowercase(),
            item.res_id.trim().to_lowercase(),
        );
        existing_by_key.insert(key, item);
    }

    let mut affected = 0u32;
    for input in inputs {
        let res_id = sms_res_id(input.res_id.as_deref());
        // 系统短信记录没有原始编号时无法稳定去重，跳过。
        if res_id.is_empty() {
            continue;
        }
        let source = sms_source(input.source.as_deref());
        let key = (source.to_lowercase(), res_id.to_lowercase());
        let existing_id = existing_by_key
            .get(&key)
            .map(|item: &nas_app_sms::Model| item.id);

        let cache_nas_id = input.nas_id;
        let cache_sync_time = input.sync_time;
        // 旧缓存只有在新插入且 nasId 尚未绑定其他本地记录时才恢复同步基线。
        let restore = existing_id.is_none() && cache_nas_id > 0 && !nas_ids.contains(&cache_nas_id);

        let mut item_input = input.clone();
        item_input.id = existing_id;
        item_input.source = Some(source);
        item_input.res_id = Some(res_id);
        let saved = save_sms_inner(conn, item_input, false).await?;

        let saved = if restore {
            let mut model: nas_app_sms::ActiveModel = saved.into();
            model.nas_id = Set(cache_nas_id);
            model.sync_time = Set(cache_sync_time);
            model.sync_handle = Set(note_handle::DONE);
            model.sync_result = Set(result::SUCCESS);
            model.sync_message = Set(String::new());
            model.update(conn).await?
        } else {
            saved
        };
        if saved.nas_id > 0 {
            nas_ids.insert(saved.nas_id);
        }
        existing_by_key.insert(key, saved);
        affected += 1;
    }

    Ok(affected)
}

/// 需要上传的短信（含逻辑删除的记录），按本地编号升序与原生一致。
pub async fn list_sms_todo(conn: &DatabaseConnection) -> Result<Vec<nas_app_sms::Model>, DbErr> {
    nas_app_sms::Entity::find()
        .filter(nas_app_sms::Column::SyncHandle.eq(note_handle::TODO))
        .filter(nas_app_sms::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_sms::Column::Id)
        .all(conn)
        .await
}

/// 网络或未知结果失败时保留 TODO，等待下次重试。
pub async fn mark_sms_sync_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_sms::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_sms::ActiveModel = existing.into();
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

/// NOT_FOUND 不再重试，与原生端一样结束待同步状态。
pub async fn mark_sms_sync_terminal_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_sms::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_sms::ActiveModel = existing.into();
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

pub async fn mark_sms_sync_done(
    conn: &DatabaseConnection,
    id: i64,
    nas_id: i64,
    sync_time: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_sms::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_sms::ActiveModel = existing.into();
    model.nas_id = Set(nas_id);
    model.sync_time = Set(sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

/// 落库远端短信：普通拉取保留本地 TODO，REJECTED 通过 force 强制覆盖。
pub async fn apply_remote_sms(
    conn: &DatabaseConnection,
    remote: &RemoteSms,
    force: bool,
) -> Result<bool, DbErr> {
    let input = remote_input(remote);
    let source = sms_source(Some(&remote.source));
    let supplied_res_id = sms_res_id(Some(&remote.res_id));
    let now = now_millis();

    let existing = nas_app_sms::Entity::find()
        .filter(nas_app_sms::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        let id = next_id();
        let res_id = if supplied_res_id.is_empty() {
            local_res_id(remote.date, &remote.address, &remote.body)
        } else {
            supplied_res_id
        };
        let mut model = nas_app_sms::ActiveModel {
            id: Set(id),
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
            ..Default::default()
        };
        set_sms_fields(&mut model, &input, res_id, source);
        model.insert(conn).await?;
        return Ok(true);
    };

    if !force && local.sync_handle == note_handle::TODO {
        return Ok(false);
    }
    if !force && remote.sync_time == local.sync_time {
        return Ok(false);
    }

    let local_res_id = local.res_id.clone();
    let mut model: nas_app_sms::ActiveModel = local.into();
    let res_id = if supplied_res_id.is_empty() {
        local_res_id
    } else {
        supplied_res_id
    };
    set_sms_fields(&mut model, &input, res_id, source);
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
mod sms_tests {
    use super::super::schema::{init, remove_test_database};
    use super::*;

    fn input(address: &str, body: &str) -> SmsInput {
        SmsInput {
            address: address.to_string(),
            body: body.to_string(),
            ..Default::default()
        }
    }

    fn remote(nas_id: i64, sync_time: i64, body: &str) -> RemoteSms {
        RemoteSms {
            nas_id,
            res_id: format!("remote-{nas_id}"),
            address: "10086".to_string(),
            body: body.to_string(),
            date: sync_time,
            sms_type: 1,
            source: "nas".to_string(),
            row_delete: row_delete::NO,
            modify_time: sync_time,
            sync_time,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn saves_edits_and_sorts_sms() {
        let path = std::env::temp_dir().join(format!("nas-sms-save-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut first = input("13800000000", "第一条");
        first.date = 1000;
        let saved = save_sms(&conn, first).await.expect("insert sms");
        assert_eq!(saved.source.as_deref(), Some("nas"));
        assert_eq!(saved.sms_type, DEFAULT_SMS_TYPE);
        assert_eq!(saved.sync_handle, note_handle::TODO);
        assert_eq!(saved.sync_result, result::NONE);
        assert_eq!(saved.nas_id, 0);
        assert_eq!(saved.sync_time, 0);
        assert_eq!(saved.row_delete, row_delete::NO);
        assert_eq!(saved.date, 1000);
        assert!(saved.res_id.starts_with("local_1000_"));

        let mut edited_input = input("13900000000", "改后的内容");
        edited_input.id = Some(saved.id);
        edited_input.sms_type = 1;
        let edited = save_sms(&conn, edited_input).await.expect("edit sms");
        assert_eq!(edited.id, saved.id);
        assert_eq!(edited.res_id, saved.res_id);
        assert_eq!(edited.address, "13900000000");
        assert_eq!(edited.sms_type, 1);
        assert!(edited.date > 1000);
        assert_eq!(edited.date, edited.delivery_date);
        assert_eq!(edited.modify_time, edited.date);
        assert_eq!(edited.sync_handle, note_handle::TODO);
        assert_eq!(edited.sync_result, result::NONE);

        let mut later = input("10086", "较新的短信");
        later.date = 9_000;
        let later = save_sms(&conn, later).await.expect("insert later sms");
        let ids: Vec<i64> = list_sms(&conn)
            .await
            .expect("list sms")
            .into_iter()
            .map(|item| item.id)
            .collect();
        assert_eq!(ids, vec![edited.id, later.id]);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn local_sms_delete_is_physical_and_uploaded_is_logical() {
        let path = std::env::temp_dir().join(format!("nas-sms-delete-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let local = save_sms(&conn, input("10010", "未上传"))
            .await
            .expect("insert sms");
        assert_eq!(
            delete_sms(&conn, &[local.id])
                .await
                .expect("physical delete"),
            1
        );
        assert!(get_sms(&conn, local.id).await.expect("read").is_none());

        let uploaded = save_sms(&conn, input("10086", "已上传"))
            .await
            .expect("insert sms");
        mark_sms_sync_done(&conn, uploaded.id, 7001, 1000, "数据同步完成！")
            .await
            .expect("mark done");
        assert_eq!(delete_sms(&conn, &[uploaded.id]).await.expect("delete"), 1);

        let row = get_sms(&conn, uploaded.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.row_delete, row_delete::YES);
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert_eq!(row.sync_result, result::NONE);
        assert!(list_sms(&conn).await.expect("list").is_empty());

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn import_upserts_source_and_res_id() {
        let path = std::env::temp_dir().join(format!("nas-sms-import-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut first = input("95588", "系统短信");
        first.source = Some("System Sms".to_string());
        first.res_id = Some("42".to_string());
        let mut same = input("95588", "重复短信");
        same.source = Some("system sms".to_string());
        same.res_id = Some("42".to_string());
        let mut other_source = input("95588", "另一来源");
        other_source.source = Some("other".to_string());
        other_source.res_id = Some("42".to_string());
        let mut no_res_id = input("95588", "没有来源编号");
        no_res_id.source = Some("System Sms".to_string());

        assert_eq!(
            import_sms(&conn, &[first.clone(), same, other_source, no_res_id])
                .await
                .expect("import"),
            3
        );
        assert_eq!(list_sms(&conn).await.expect("list").len(), 2);
        let refreshed = list_sms(&conn)
            .await
            .expect("list")
            .into_iter()
            .find(|row| row.res_id == "42" && row.source.as_deref() == Some("system sms"))
            .expect("upserted row");
        assert_eq!(refreshed.body, "重复短信");
        assert_eq!(refreshed.sync_handle, note_handle::TODO);

        assert_eq!(import_sms(&conn, &[first]).await.expect("reimport"), 1);
        let rows = list_sms(&conn).await.expect("list");
        assert_eq!(rows.len(), 2);
        let refreshed = rows
            .iter()
            .find(|row| row.id == refreshed.id)
            .expect("same local id");
        assert_eq!(refreshed.body, "系统短信");
        assert_eq!(refreshed.sync_result, result::NONE);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn import_restores_legacy_sync_identity_and_drops_duplicate_nas_id() {
        let path = std::env::temp_dir().join(format!("nas-sms-cache-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut cached = input("10086", "已同步缓存");
        cached.res_id = Some("legacy-synced".to_string());
        cached.nas_id = 9001;
        cached.sync_time = 12345;
        let mut fresh = input("10086", "未上传缓存");
        fresh.res_id = Some("legacy-fresh".to_string());
        fresh.sync_time = 23456;
        let mut duplicate_remote = input("10086", "重复远端身份");
        duplicate_remote.res_id = Some("legacy-duplicate".to_string());
        duplicate_remote.nas_id = 9001;
        duplicate_remote.sync_time = 34567;

        assert_eq!(
            import_sms(&conn, &[cached, fresh, duplicate_remote])
                .await
                .expect("import"),
            3
        );
        let rows = list_sms(&conn).await.expect("list");
        assert_eq!(rows.len(), 3);
        let cached = rows
            .iter()
            .find(|row| row.res_id == "legacy-synced")
            .expect("cached row");
        assert_eq!(cached.nas_id, 9001);
        assert_eq!(cached.sync_time, 12345);
        assert_eq!(cached.sync_handle, note_handle::DONE);
        assert_eq!(cached.sync_result, result::SUCCESS);

        let fresh = rows
            .iter()
            .find(|row| row.res_id == "legacy-fresh")
            .expect("fresh row");
        assert_eq!(fresh.nas_id, 0);
        assert_eq!(fresh.sync_time, 0);
        assert_eq!(fresh.sync_handle, note_handle::TODO);

        // 重复的服务端编号不能再挂到第二条本地记录上，只保留业务字段。
        let duplicate = rows
            .iter()
            .find(|row| row.res_id == "legacy-duplicate")
            .expect("duplicate row");
        assert_eq!(duplicate.nas_id, 0);
        assert_eq!(duplicate.sync_time, 0);
        assert_eq!(duplicate.sync_handle, note_handle::TODO);

        let todo = list_sms_todo(&conn).await.expect("todo");
        assert_eq!(todo.len(), 2);
        assert!(!todo.iter().any(|row| row.id == cached.id));

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn pull_preserves_todo_and_rejected_force_overwrites() {
        let path = std::env::temp_dir().join(format!("nas-sms-remote-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_sms(&conn, input("10086", "初始"))
            .await
            .expect("insert sms");
        mark_sms_sync_done(&conn, saved.id, 9001, 1000, "数据同步完成！")
            .await
            .expect("mark done");
        let mut edit = input("10086", "本地修改");
        edit.id = Some(saved.id);
        save_sms(&conn, edit).await.expect("local edit");

        assert!(
            !apply_remote_sms(&conn, &remote(9001, 2000, "远端较新"), false)
                .await
                .expect("protect todo")
        );
        let local = get_sms(&conn, saved.id).await.expect("read").expect("kept");
        assert_eq!(local.body, "本地修改");
        assert_eq!(local.sync_handle, note_handle::TODO);

        assert!(
            apply_remote_sms(&conn, &remote(9001, 1000, "服务端版本"), true)
                .await
                .expect("force rejected version")
        );
        let overwritten = get_sms(&conn, saved.id).await.expect("read").expect("kept");
        assert_eq!(overwritten.body, "服务端版本");
        assert_eq!(overwritten.sync_handle, note_handle::DONE);
        assert_eq!(overwritten.sync_result, result::SUCCESS);
        assert_eq!(overwritten.sync_time, 1000);

        assert!(
            !apply_remote_sms(&conn, &remote(9001, 1000, "重复数据"), false)
                .await
                .expect("same baseline")
        );
        assert_eq!(list_sms(&conn).await.expect("list").len(), 1);

        // 新远端记录直接落库，不需要本地待上传记录。
        assert!(
            apply_remote_sms(&conn, &remote(9002, 3000, "远端新增"), false)
                .await
                .expect("insert remote")
        );
        let rows = list_sms(&conn).await.expect("list");
        assert_eq!(rows.len(), 2);
        let inserted = rows
            .iter()
            .find(|row| row.nas_id == 9002)
            .expect("remote row");
        assert_eq!(inserted.body, "远端新增");
        assert_eq!(inserted.sync_handle, note_handle::DONE);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn network_failure_keeps_todo_but_not_found_finishes_it() {
        let path = std::env::temp_dir().join(format!("nas-sms-failure-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let network = save_sms(&conn, input("10086", "网络失败"))
            .await
            .expect("insert sms");
        mark_sms_sync_failure(&conn, network.id, "网络错误")
            .await
            .expect("network failure");
        let row = get_sms(&conn, network.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert_eq!(row.sync_result, result::FAILURE);
        assert_eq!(row.sync_message, "网络错误");

        mark_sms_sync_terminal_failure(&conn, network.id, "服务端返回找不到数据！")
            .await
            .expect("terminal failure");
        let row = get_sms(&conn, network.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.sync_handle, note_handle::DONE);
        assert!(list_sms_todo(&conn).await.expect("todo").is_empty());

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
