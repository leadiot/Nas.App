use crate::api;
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::state::AppState;
use crate::sync::model::row_delete;
use serde::{Deserialize, Serialize};
use std::collections::HashMap as Map;

use super::{parse_id, parse_ids, require_terminal};

// =================== Contacts ===================

/// 联系人视图对象，id / nasId 以字符串返回，列表字段返回 JSON 数组。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactItem {
    pub id: String,
    pub nas_id: String,
    pub res_id: String,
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
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_handle: i32,
    pub sync_result: i32,
    pub sync_message: String,
    pub row_status: i32,
    pub update_time: i64,
    pub create_time: i64,
}

fn parse_json_list(text: &str) -> Vec<Map<String, String>> {
    if text.trim().is_empty() {
        return Vec::new();
    }
    serde_json::from_str(text).unwrap_or_default()
}

impl From<crate::db::nas_app_contacts::Model> for ContactItem {
    fn from(model: crate::db::nas_app_contacts::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            res_id: model.res_id,
            name: model.name,
            first_name: model.first_name,
            middle_name: model.middle_name,
            last_name: model.last_name,
            name_prefix: model.name_prefix,
            name_suffix: model.name_suffix,
            nickname: model.nickname,
            company: model.company,
            title: model.title,
            department: model.department,
            website: model.website,
            note: model.note,
            photo_uri: model.photo_uri,
            photo_thumb_uri: model.photo_thumb_uri,
            phones: parse_json_list(&model.phones),
            emails: parse_json_list(&model.emails),
            addresses: parse_json_list(&model.addresses),
            im_addresses: parse_json_list(&model.im_addresses),
            dates: parse_json_list(&model.dates),
            source: model.source.unwrap_or_default(),
            row_delete: model.row_delete,
            modify_time: model.modify_time,
            sync_time: model.sync_time,
            sync_handle: model.sync_handle,
            sync_result: model.sync_result,
            sync_message: model.sync_message,
            row_status: model.row_status,
            update_time: model.update_time,
            create_time: model.create_time,
        }
    }
}

/// 前端联系人输入，保留系统通讯录来源编号和来源应用。
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ContactInput {
    pub id: Option<String>,
    pub nas_id: String,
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

fn into_db_input(input: ContactInput) -> AppResult<crate::db::ContactInput> {
    let id = match input.id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_id(value)?),
        _ => None,
    };
    let nas_id = match input.nas_id.trim() {
        "" => 0,
        value => parse_id(value)?,
    };
    Ok(crate::db::ContactInput {
        id,
        nas_id,
        sync_time: input.sync_time,
        name: input.name,
        first_name: input.first_name,
        middle_name: input.middle_name,
        last_name: input.last_name,
        name_prefix: input.name_prefix,
        name_suffix: input.name_suffix,
        nickname: input.nickname,
        company: input.company,
        title: input.title,
        department: input.department,
        website: input.website,
        note: input.note,
        photo_uri: input.photo_uri,
        photo_thumb_uri: input.photo_thumb_uri,
        phones: input.phones,
        emails: input.emails,
        addresses: input.addresses,
        im_addresses: input.im_addresses,
        dates: input.dates,
        source: input.source,
        res_id: input.res_id,
    })
}

#[tauri::command]
pub async fn contact_list(state: tauri::State<'_, AppState>) -> AppResult<Vec<ContactItem>> {
    let rows = crate::db::list_contacts(&state.db).await?;
    Ok(rows.into_iter().map(ContactItem::from).collect())
}

#[tauri::command]
pub async fn contact_get(
    state: tauri::State<'_, AppState>,
    id: String,
) -> AppResult<Option<ContactItem>> {
    Ok(crate::db::get_contact(&state.db, parse_id(&id)?)
        .await?
        .map(ContactItem::from))
}

/// 新增或更新联系人，返回保存后的完整记录。
#[tauri::command]
pub async fn contact_save(
    state: tauri::State<'_, AppState>,
    input: ContactInput,
) -> AppResult<ContactItem> {
    let model = crate::db::save_contact(&state.db, into_db_input(input)?).await?;
    Ok(model.into())
}

#[tauri::command]
pub async fn contact_delete(state: tauri::State<'_, AppState>, ids: Vec<String>) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的联系人".to_string()));
    }
    Ok(crate::db::delete_contacts(&state.db, &ids).await? as u32)
}

/// 导入已读取的联系人数据；系统通讯录访问由对应平台桥接层负责。
#[tauri::command]
pub async fn contact_import(
    state: tauri::State<'_, AppState>,
    inputs: Vec<ContactInput>,
) -> AppResult<u32> {
    let inputs = inputs
        .into_iter()
        .map(into_db_input)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(crate::db::import_contacts(&state.db, &inputs).await?)
}

/// 请求系统通讯录授权，读取后按来源编号导入或刷新本地记录。
#[tauri::command]
pub async fn contact_system_import(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> AppResult<u32> {
    let inputs = crate::plugins::contacts_plugin::import_contacts(&app)
        .await?
        .into_iter()
        .map(|value| {
            serde_json::from_value::<ContactInput>(value)
                .map_err(|error| AppError::Api(format!("系统联系人格式无效：{error}")))
        })
        .collect::<AppResult<Vec<_>>>()?
        .into_iter()
        .map(into_db_input)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(crate::db::import_contacts(&state.db, &inputs).await?)
}

/// 将选中的本地联系人写入系统通讯录，返回实际写入数量。
#[tauri::command]
pub async fn contact_system_export(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要导出的联系人".to_string()));
    }
    let mut items = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(contact) = crate::db::get_contact(&state.db, id).await? {
            items.push(ContactItem::from(contact));
        }
    }
    let items = serde_json::to_value(items)?;
    crate::plugins::contacts_plugin::export_contacts(&app, &items).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContactSyncResult {
    pub uploaded: u32,
    pub downloaded: u32,
    pub failed: u32,
}

const CONTACTS_REMOTE_TIME_KEY: &str = "contacts.remote_time";
const CONTACTS_PULL_LIMIT: u32 = 50;

fn remote_contact(dto: &api::SyncContactDto) -> crate::db::RemoteContact {
    crate::db::RemoteContact {
        nas_id: dto.nas_id,
        name: dto.name.clone(),
        first_name: dto.first_name.clone().unwrap_or_default(),
        middle_name: dto.middle_name.clone().unwrap_or_default(),
        last_name: dto.last_name.clone().unwrap_or_default(),
        name_prefix: dto.name_prefix.clone().unwrap_or_default(),
        name_suffix: dto.name_suffix.clone().unwrap_or_default(),
        nickname: dto.nickname.clone().unwrap_or_default(),
        company: dto.company.clone().unwrap_or_default(),
        title: dto.title.clone().unwrap_or_default(),
        department: dto.department.clone().unwrap_or_default(),
        website: dto.website.clone().unwrap_or_default(),
        note: dto.note.clone().unwrap_or_default(),
        photo_uri: dto.photo_uri.clone().unwrap_or_default(),
        photo_thumb_uri: dto.photo_thumb_uri.clone().unwrap_or_default(),
        phones: dto.phones.clone(),
        emails: dto.emails.clone(),
        addresses: dto.addresses.clone(),
        im_addresses: dto.im_addresses.clone(),
        dates: dto.dates.clone(),
        source: dto.source.clone().unwrap_or_default(),
        res_id: dto.res_id.clone().unwrap_or_default(),
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

fn push_contact(model: &crate::db::nas_app_contacts::Model) -> api::ContactPushDto {
    api::ContactPushDto {
        id: model.id,
        nas_id: model.nas_id,
        row_delete: model.row_delete,
        modify_time: model.modify_time,
        sync_time: model.sync_time,
        sync_result: model.sync_result,
        row_status: model.row_status,
        create_time: model.create_time,
        update_time: model.update_time,
        res_id: model.res_id.clone(),
        name: model.name.clone(),
        first_name: model.first_name.clone(),
        middle_name: model.middle_name.clone(),
        last_name: model.last_name.clone(),
        name_prefix: model.name_prefix.clone(),
        name_suffix: model.name_suffix.clone(),
        nickname: model.nickname.clone(),
        company: model.company.clone(),
        title: model.title.clone(),
        department: model.department.clone(),
        website: model.website.clone(),
        note: model.note.clone(),
        photo_uri: model.photo_uri.clone(),
        photo_thumb_uri: model.photo_thumb_uri.clone(),
        phones: parse_json_list(&model.phones),
        emails: parse_json_list(&model.emails),
        addresses: parse_json_list(&model.addresses),
        im_addresses: parse_json_list(&model.im_addresses),
        dates: parse_json_list(&model.dates),
        source: model.source.clone().unwrap_or_else(|| "nas".to_string()),
    }
}

/// 手动同步联系人：先逐条上传 TODO，再按基线时间以 50 条分页增量拉取。
#[tauri::command]
pub async fn contact_sync(state: tauri::State<'_, AppState>) -> AppResult<ContactSyncResult> {
    let info = require_terminal(state.inner())?;
    let mut uploaded = 0u32;
    let mut downloaded = 0u32;
    let mut failed = 0u32;

    for contact in crate::db::list_contacts_todo(&state.db).await? {
        let payload = push_contact(&contact);
        match api::contact_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::sync_result::NOT_FOUND {
                    crate::db::mark_contact_sync_terminal_failure(
                        &state.db,
                        contact.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::REJECTED {
                    crate::db::apply_remote_contact(&state.db, &remote_contact(&result), true)
                        .await?;
                    crate::db::mark_contact_sync_done(
                        &state.db,
                        contact.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sync_result::ACCEPTED {
                    crate::db::mark_contact_sync_done(
                        &state.db,
                        contact.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                let message = format!("服务端返回未知同步结果 {}", result.sync_result);
                crate::db::mark_contact_sync_failure(&state.db, contact.id, &message).await?;
                logger::warn("联系人", format!("上传联系人 {}：{message}", contact.id));
                failed += 1;
            }
            Err(error) => {
                crate::db::mark_contact_sync_failure(&state.db, contact.id, &error.to_string())
                    .await?;
                logger::warn("联系人", format!("上传联系人 {} 失败：{error}", contact.id));
                failed += 1;
            }
        }
    }

    let anchor_time = crate::db::get_setting(&state.db, CONTACTS_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    // 固定时间锚点分页拉全，全部应用后再推进游标：同一 sync_time 记录超过一页时不会漏拉。
    let mut remote_time = anchor_time;
    let mut page = 1;
    loop {
        let result =
            api::contact_pull(&state.http, &info, anchor_time, page, CONTACTS_PULL_LIMIT).await?;
        let count = result.items.len();

        for item in &result.items {
            if item.sync_time > remote_time {
                remote_time = item.sync_time;
            }
            if crate::db::apply_remote_contact(&state.db, &remote_contact(item), false).await? {
                downloaded += 1;
            }
        }

        if count < CONTACTS_PULL_LIMIT as usize {
            break;
        }
        page += 1;
        if page > super::PULL_MAX_PAGES {
            logger::warn(
                "联系人",
                format!("增量拉取超过 {} 页，本次提前结束", super::PULL_MAX_PAGES),
            );
            break;
        }
    }

    if remote_time > anchor_time {
        crate::db::set_setting(
            &state.db,
            CONTACTS_REMOTE_TIME_KEY,
            &remote_time.to_string(),
        )
        .await?;
    }

    Ok(ContactSyncResult {
        uploaded,
        downloaded,
        failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_uses_camel_case_and_defaults_json_lists() {
        let input: ContactInput = serde_json::from_str(
            r#"{
                "id":"123",
                "nasId":"9001",
                "syncTime":12345,
                "name":"联系人",
                "firstName":"名",
                "middleName":"中",
                "lastName":"姓",
                "namePrefix":"Dr",
                "nameSuffix":"Jr",
                "photoUri":"content://photo/1",
                "photoThumbUri":"content://thumb/1",
                "imAddresses":[{"custom":"account"}],
                "resId":"system-1",
                "source":"System Contacts"
            }"#,
        )
        .expect("deserialize camel input");

        assert_eq!(input.id.as_deref(), Some("123"));
        assert_eq!(input.nas_id, "9001");
        assert_eq!(input.sync_time, 12345);
        assert_eq!(input.first_name, "名");
        assert_eq!(input.photo_thumb_uri, "content://thumb/1");
        assert_eq!(input.im_addresses.len(), 1);
        assert_eq!(input.res_id.as_deref(), Some("system-1"));
        assert!(input.phones.is_empty());
        assert!(input.emails.is_empty());
        assert!(input.addresses.is_empty());
        assert!(input.dates.is_empty());
    }

    #[test]
    fn parses_database_json_lists_without_exposing_raw_strings() {
        let list = parse_json_list(r#"[{"mobile":"13800000000"},{"home":"01012345678"}]"#);
        assert_eq!(list.len(), 2);
        assert_eq!(
            list[0].get("mobile").map(String::as_str),
            Some("13800000000")
        );
        assert!(parse_json_list("").is_empty());
        assert!(parse_json_list("not-json").is_empty());
    }
}
