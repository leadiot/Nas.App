use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder,
    Set,
};
use std::collections::{HashMap as Map, HashSet};

use crate::sync::model::{note_handle, result, row_delete, row_status};

use super::entities::nas_app_contacts;
use super::{next_id, now_millis};

// =================== Contacts ===================

/// 联系人的可编辑字段，JSON 列表仅在数据库中保存为字符串。
#[derive(Clone, Debug, Default)]
pub struct ContactInput {
    pub id: Option<i64>,
    /// 仅供旧缓存导入恢复远端身份，普通保存忽略。
    pub nas_id: i64,
    /// 仅供旧缓存导入恢复同步基线，普通保存忽略。
    pub sync_time: i64,
    pub name: String,
    pub first_name: String,
    pub middle_name: String,
    pub last_name: String,
    pub name_prefix: String,
    pub name_suffix: String,
    pub nickname: String,
    pub company: String,
    pub title: String,
    pub department: String,
    pub website: String,
    pub note: String,
    pub photo_uri: String,
    pub photo_thumb_uri: String,
    pub phones: Vec<Map<String, String>>,
    pub emails: Vec<Map<String, String>>,
    pub addresses: Vec<Map<String, String>>,
    pub im_addresses: Vec<Map<String, String>>,
    pub dates: Vec<Map<String, String>>,
    pub source: Option<String>,
    pub res_id: Option<String>,
}

/// 远端联系人落库所需的字段。
#[derive(Clone, Debug, Default)]
pub struct RemoteContact {
    pub nas_id: i64,
    pub name: String,
    pub first_name: String,
    pub middle_name: String,
    pub last_name: String,
    pub name_prefix: String,
    pub name_suffix: String,
    pub nickname: String,
    pub company: String,
    pub title: String,
    pub department: String,
    pub website: String,
    pub note: String,
    pub photo_uri: String,
    pub photo_thumb_uri: String,
    pub phones: Vec<Map<String, String>>,
    pub emails: Vec<Map<String, String>>,
    pub addresses: Vec<Map<String, String>>,
    pub im_addresses: Vec<Map<String, String>>,
    pub dates: Vec<Map<String, String>>,
    pub source: String,
    pub res_id: String,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

fn contact_source(value: Option<&str>) -> String {
    let source = value.unwrap_or_default().trim();
    if source.is_empty() {
        "nas".to_string()
    } else {
        source.to_string()
    }
}

fn contact_res_id(value: Option<&str>) -> String {
    value.unwrap_or_default().trim().to_string()
}

fn json_list(value: &[Map<String, String>]) -> Result<String, DbErr> {
    serde_json::to_string(value).map_err(|error| DbErr::Custom(error.to_string()))
}

/// 写入全部可编辑字段；新增、编辑和远端覆盖共用同一套 JSON 序列化规则。
fn set_contact_fields(
    model: &mut nas_app_contacts::ActiveModel,
    input: &ContactInput,
    res_id: String,
    source: String,
) -> Result<(), DbErr> {
    model.res_id = Set(res_id);
    model.name = Set(input.name.clone());
    model.first_name = Set(input.first_name.clone());
    model.middle_name = Set(input.middle_name.clone());
    model.last_name = Set(input.last_name.clone());
    model.name_prefix = Set(input.name_prefix.clone());
    model.name_suffix = Set(input.name_suffix.clone());
    model.nickname = Set(input.nickname.clone());
    model.company = Set(input.company.clone());
    model.title = Set(input.title.clone());
    model.department = Set(input.department.clone());
    model.website = Set(input.website.clone());
    model.note = Set(input.note.clone());
    model.photo_uri = Set(input.photo_uri.clone());
    model.photo_thumb_uri = Set(input.photo_thumb_uri.clone());
    model.phones = Set(json_list(&input.phones)?);
    model.emails = Set(json_list(&input.emails)?);
    model.addresses = Set(json_list(&input.addresses)?);
    model.im_addresses = Set(json_list(&input.im_addresses)?);
    model.dates = Set(json_list(&input.dates)?);
    model.source = Set(Some(source));
    Ok(())
}

fn remote_input(remote: &RemoteContact) -> ContactInput {
    ContactInput {
        id: None,
        nas_id: 0,
        sync_time: 0,
        name: remote.name.clone(),
        first_name: remote.first_name.clone(),
        middle_name: remote.middle_name.clone(),
        last_name: remote.last_name.clone(),
        name_prefix: remote.name_prefix.clone(),
        name_suffix: remote.name_suffix.clone(),
        nickname: remote.nickname.clone(),
        company: remote.company.clone(),
        title: remote.title.clone(),
        department: remote.department.clone(),
        website: remote.website.clone(),
        note: remote.note.clone(),
        photo_uri: remote.photo_uri.clone(),
        photo_thumb_uri: remote.photo_thumb_uri.clone(),
        phones: remote.phones.clone(),
        emails: remote.emails.clone(),
        addresses: remote.addresses.clone(),
        im_addresses: remote.im_addresses.clone(),
        dates: remote.dates.clone(),
        source: Some(remote.source.clone()),
        res_id: Some(remote.res_id.clone()),
    }
}

pub async fn list_contacts(
    conn: &DatabaseConnection,
) -> Result<Vec<nas_app_contacts::Model>, DbErr> {
    nas_app_contacts::Entity::find()
        .filter(nas_app_contacts::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_contacts::Column::RowDelete.ne(row_delete::YES))
        .order_by_asc(nas_app_contacts::Column::Name)
        .order_by_desc(nas_app_contacts::Column::Id)
        .all(conn)
        .await
}

pub async fn get_contact(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<nas_app_contacts::Model>, DbErr> {
    nas_app_contacts::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新联系人；更新后重置为待同步状态。
pub async fn save_contact(
    conn: &DatabaseConnection,
    input: ContactInput,
) -> Result<nas_app_contacts::Model, DbErr> {
    let source = contact_source(input.source.as_deref());
    let supplied_res_id = contact_res_id(input.res_id.as_deref());
    let time = now_millis();

    if let Some(id) = input.id {
        if let Some(existing) = nas_app_contacts::Entity::find_by_id(id).one(conn).await? {
            let existing_res_id = existing.res_id.clone();
            let mut model: nas_app_contacts::ActiveModel = existing.into();
            let res_id = if supplied_res_id.is_empty() {
                if existing_res_id.is_empty() {
                    id.to_string()
                } else {
                    existing_res_id
                }
            } else {
                supplied_res_id
            };
            set_contact_fields(&mut model, &input, res_id, source)?;
            model.modify_time = Set(time);
            model.update_time = Set(time);
            model.sync_handle = Set(note_handle::TODO);
            model.sync_result = Set(result::NONE);
            model.sync_message = Set(String::new());
            model.update(conn).await?;

            return get_contact(conn, id)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("联系人 {id} 不存在")));
        }
    }

    let id = next_id();
    let res_id = if supplied_res_id.is_empty() {
        id.to_string()
    } else {
        supplied_res_id
    };
    let mut model = nas_app_contacts::ActiveModel {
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
    set_contact_fields(&mut model, &input, res_id, source)?;
    model.insert(conn).await
}

/// 删除联系人：未上传的物理删除，已上传的标记为待同步的逻辑删除。
pub async fn delete_contacts(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut affected = 0u64;

    for id in ids {
        let Some(existing) = nas_app_contacts::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            affected += nas_app_contacts::Entity::delete_by_id(*id)
                .exec(conn)
                .await?
                .rows_affected;
            continue;
        }

        let time = now_millis();
        let mut model: nas_app_contacts::ActiveModel = existing.into();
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
pub async fn import_contacts(
    conn: &DatabaseConnection,
    inputs: &[ContactInput],
) -> Result<u32, DbErr> {
    let existing = nas_app_contacts::Entity::find()
        .filter(nas_app_contacts::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await?;
    let mut existing_by_key = Map::new();
    let mut nas_ids = HashSet::new();
    for item in existing {
        if item.nas_id > 0 {
            nas_ids.insert(item.nas_id);
        }
        let key = (
            contact_source(item.source.as_deref()).to_lowercase(),
            item.res_id.trim().to_lowercase(),
        );
        existing_by_key.insert(key, item);
    }

    let mut affected = 0u32;
    for input in inputs {
        let res_id = contact_res_id(input.res_id.as_deref());
        // 系统通讯录记录没有原始编号时无法稳定去重，与原生端一样跳过。
        if res_id.is_empty() {
            continue;
        }
        let source = contact_source(input.source.as_deref());
        let key = (source.to_lowercase(), res_id.to_lowercase());
        let existing_id = existing_by_key
            .get(&key)
            .map(|item: &nas_app_contacts::Model| item.id);

        let cache_nas_id = input.nas_id;
        let cache_sync_time = input.sync_time;
        // 数据库已存在相同服务端记录时，旧缓存不能再生成一条待上传副本。
        if existing_id.is_none() && cache_nas_id > 0 && nas_ids.contains(&cache_nas_id) {
            continue;
        }
        let mut input = input.clone();
        input.id = existing_id;
        input.source = Some(source);
        input.res_id = Some(res_id);
        let saved = save_contact(conn, input).await?;

        // 旧缓存只在新插入且 nasId 尚未绑定其他本地记录时恢复同步基线。
        let saved = if existing_id.is_none() && cache_nas_id > 0 && !nas_ids.contains(&cache_nas_id)
        {
            let mut model: nas_app_contacts::ActiveModel = saved.into();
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

/// 需要上传的联系人（含逻辑删除的记录）。
pub async fn list_contacts_todo(
    conn: &DatabaseConnection,
) -> Result<Vec<nas_app_contacts::Model>, DbErr> {
    nas_app_contacts::Entity::find()
        .filter(nas_app_contacts::Column::SyncHandle.eq(note_handle::TODO))
        .filter(nas_app_contacts::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_contacts::Column::UpdateTime)
        .all(conn)
        .await
}

/// 网络或未知结果失败时保留 TODO，等待下次重试。
pub async fn mark_contact_sync_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_contacts::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_contacts::ActiveModel = existing.into();
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

/// NOT_FOUND 不再重试，与原生端一样结束待同步状态。
pub async fn mark_contact_sync_terminal_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_contacts::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_contacts::ActiveModel = existing.into();
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

pub async fn mark_contact_sync_done(
    conn: &DatabaseConnection,
    id: i64,
    nas_id: i64,
    sync_time: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_contacts::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_contacts::ActiveModel = existing.into();
    model.nas_id = Set(nas_id);
    model.sync_time = Set(sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

/// 落库远端联系人：普通拉取保留本地 TODO，REJECTED 通过 force 强制覆盖。
pub async fn apply_remote_contact(
    conn: &DatabaseConnection,
    remote: &RemoteContact,
    force: bool,
) -> Result<bool, DbErr> {
    let input = remote_input(remote);
    let source = contact_source(Some(&remote.source));
    let supplied_res_id = contact_res_id(Some(&remote.res_id));
    let now = now_millis();

    let existing = nas_app_contacts::Entity::find()
        .filter(nas_app_contacts::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        let id = next_id();
        let res_id = if supplied_res_id.is_empty() {
            id.to_string()
        } else {
            supplied_res_id
        };
        let mut model = nas_app_contacts::ActiveModel {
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
        set_contact_fields(&mut model, &input, res_id, source)?;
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
    let mut model: nas_app_contacts::ActiveModel = local.into();
    let res_id = if supplied_res_id.is_empty() {
        local_res_id
    } else {
        supplied_res_id
    };
    set_contact_fields(&mut model, &input, res_id, source)?;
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
mod contact_tests {
    use super::super::schema::{init, remove_test_database};
    use super::*;

    fn input(name: &str) -> ContactInput {
        ContactInput {
            name: name.to_string(),
            ..Default::default()
        }
    }

    fn remote(nas_id: i64, sync_time: i64, name: &str) -> RemoteContact {
        RemoteContact {
            nas_id,
            name: name.to_string(),
            source: "nas".to_string(),
            res_id: format!("remote-{nas_id}"),
            row_delete: row_delete::NO,
            modify_time: sync_time,
            sync_time,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn saves_edits_and_sorts_contacts() {
        let path = std::env::temp_dir().join(format!("nas-contact-save-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut first = input("张三");
        first.nas_id = 1234;
        first.sync_time = 5678;
        first.phones.push(Map::from([(
            "mobile".to_string(),
            "13800000000".to_string(),
        )]));
        let saved = save_contact(&conn, first).await.expect("insert contact");
        assert_eq!(saved.source.as_deref(), Some("nas"));
        assert_eq!(saved.res_id, saved.id.to_string());
        assert_eq!(saved.sync_handle, note_handle::TODO);
        assert_eq!(saved.nas_id, 0);
        assert_eq!(saved.sync_time, 0);
        assert!(saved.phones.contains("13800000000"));

        let mut edited_input = input("李四");
        edited_input.id = Some(saved.id);
        edited_input.company = "示例公司".to_string();
        let edited = save_contact(&conn, edited_input)
            .await
            .expect("edit contact");
        assert_eq!(edited.id, saved.id);
        assert_eq!(edited.res_id, saved.res_id);
        assert_eq!(edited.name, "李四");
        assert_eq!(edited.company, "示例公司");
        assert_eq!(edited.sync_handle, note_handle::TODO);
        assert_eq!(edited.sync_result, result::NONE);

        save_contact(&conn, input("阿一"))
            .await
            .expect("insert sorted contact");
        let names: Vec<String> = list_contacts(&conn)
            .await
            .expect("list contacts")
            .into_iter()
            .map(|item| item.name)
            .collect();
        assert_eq!(names, vec!["李四".to_string(), "阿一".to_string()]);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn uploaded_contact_delete_is_logical() {
        let path = std::env::temp_dir().join(format!("nas-contact-delete-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_contact(&conn, input("待删除"))
            .await
            .expect("insert contact");
        mark_contact_sync_done(&conn, saved.id, 7001, 1000, "数据同步完成！")
            .await
            .expect("mark done");
        assert_eq!(
            delete_contacts(&conn, &[saved.id]).await.expect("delete"),
            1
        );

        let row = get_contact(&conn, saved.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.row_delete, row_delete::YES);
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert!(list_contacts(&conn).await.expect("list").is_empty());

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn pull_preserves_todo_and_rejected_force_overwrites() {
        let path = std::env::temp_dir().join(format!("nas-contact-remote-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_contact(&conn, input("初始"))
            .await
            .expect("insert contact");
        mark_contact_sync_done(&conn, saved.id, 9001, 1000, "数据同步完成！")
            .await
            .expect("mark done");
        let mut edit = input("本地修改");
        edit.id = Some(saved.id);
        save_contact(&conn, edit).await.expect("local edit");

        assert!(
            !apply_remote_contact(&conn, &remote(9001, 2000, "远端较新"), false)
                .await
                .expect("protect todo")
        );
        let local = get_contact(&conn, saved.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(local.name, "本地修改");
        assert_eq!(local.sync_handle, note_handle::TODO);

        assert!(
            apply_remote_contact(&conn, &remote(9001, 1000, "服务端版本"), true)
                .await
                .expect("force rejected version")
        );
        let overwritten = get_contact(&conn, saved.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(overwritten.name, "服务端版本");
        assert_eq!(overwritten.sync_handle, note_handle::DONE);
        assert_eq!(overwritten.sync_result, result::SUCCESS);

        assert!(
            !apply_remote_contact(&conn, &remote(9001, 1000, "重复数据"), false)
                .await
                .expect("same baseline")
        );
        assert_eq!(list_contacts(&conn).await.expect("list").len(), 1);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn import_upserts_source_and_res_id() {
        let path = std::env::temp_dir().join(format!("nas-contact-import-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut first = input("系统联系人");
        first.source = Some("System Contacts".to_string());
        first.res_id = Some("42".to_string());
        let mut same = input("重复联系人");
        same.source = Some("system contacts".to_string());
        same.res_id = Some("42".to_string());
        let mut other_source = input("另一来源");
        other_source.source = Some("other".to_string());
        other_source.res_id = Some("42".to_string());

        assert_eq!(
            import_contacts(&conn, &[first.clone(), same, other_source])
                .await
                .expect("import"),
            3
        );
        assert_eq!(list_contacts(&conn).await.expect("list").len(), 2);
        let refreshed = list_contacts(&conn)
            .await
            .expect("list")
            .into_iter()
            .find(|row| row.res_id == "42" && row.name == "重复联系人")
            .expect("upserted row");
        assert_eq!(refreshed.name, "重复联系人");

        assert_eq!(import_contacts(&conn, &[first]).await.expect("reimport"), 1);
        let rows = list_contacts(&conn).await.expect("list");
        assert_eq!(rows.len(), 2);
        let refreshed = rows
            .iter()
            .find(|row| row.id == refreshed.id)
            .expect("same local id");
        assert_eq!(refreshed.name, "系统联系人");
        assert_eq!(refreshed.sync_handle, note_handle::TODO);
        assert_eq!(refreshed.sync_result, result::NONE);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn import_restores_legacy_sync_identity_only_for_uploaded_rows() {
        let path = std::env::temp_dir().join(format!("nas-contact-cache-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut cached = input("已同步缓存");
        cached.res_id = Some("legacy-synced".to_string());
        cached.nas_id = 9001;
        cached.sync_time = 12345;
        let mut fresh = input("未上传缓存");
        fresh.res_id = Some("legacy-fresh".to_string());
        fresh.sync_time = 23456;
        let mut duplicate_remote = input("重复远端身份");
        duplicate_remote.res_id = Some("legacy-duplicate".to_string());
        duplicate_remote.nas_id = 9001;
        duplicate_remote.sync_time = 34567;

        assert_eq!(
            import_contacts(&conn, &[cached, fresh, duplicate_remote])
                .await
                .expect("import"),
            2
        );
        let rows = list_contacts(&conn).await.expect("list");
        assert_eq!(rows.len(), 2);
        let cached = rows
            .iter()
            .find(|row| row.name == "已同步缓存")
            .expect("cached row");
        assert_eq!(cached.nas_id, 9001);
        assert_eq!(cached.sync_time, 12345);
        assert_eq!(cached.sync_handle, note_handle::DONE);
        assert_eq!(cached.sync_result, result::SUCCESS);

        let fresh = rows
            .iter()
            .find(|row| row.name == "未上传缓存")
            .expect("fresh row");
        assert_eq!(fresh.nas_id, 0);
        assert_eq!(fresh.sync_time, 0);
        assert_eq!(fresh.sync_handle, note_handle::TODO);
        assert!(!rows.iter().any(|row| row.name == "重复远端身份"));
        let todo = list_contacts_todo(&conn).await.expect("todo");
        assert_eq!(todo.len(), 1);
        assert!(todo.iter().any(|row| row.id == fresh.id));

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn network_failure_keeps_todo_but_not_found_finishes_it() {
        let path = std::env::temp_dir().join(format!("nas-contact-failure-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let network = save_contact(&conn, input("网络失败"))
            .await
            .expect("insert contact");
        mark_contact_sync_failure(&conn, network.id, "网络错误")
            .await
            .expect("network failure");
        let row = get_contact(&conn, network.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert_eq!(row.sync_result, result::FAILURE);
        assert_eq!(row.sync_message, "网络错误");

        mark_contact_sync_terminal_failure(&conn, network.id, "服务端返回找不到数据！")
            .await
            .expect("terminal failure");
        let row = get_contact(&conn, network.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.sync_handle, note_handle::DONE);
        assert!(list_contacts_todo(&conn).await.expect("todo").is_empty());

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
