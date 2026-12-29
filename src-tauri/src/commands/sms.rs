use crate::api;
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::state::AppState;
use crate::sync::model::row_delete;
use serde::{Deserialize, Serialize};
use std::collections::HashMap as Map;

use super::{parse_id, parse_ids, require_terminal};

// =================== Sms ===================

/// 短信视图对象，id / nasId 以字符串返回，避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmsItem {
    pub id: String,
    pub nas_id: String,
    /// 来源系统真实 ID（IPC 字段 sourceId），用于恢复时更新指定系统记录。
    pub source_id: String,
    pub address: String,
    pub body: String,
    pub date: i64,
    /// 短信类型：1 收件箱 2 已发送 3 草稿 4 发件箱 5 发送失败 6 待发送。
    #[serde(rename = "type")]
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
    pub sync_handle: i32,
    pub sync_result: i32,
    pub sync_message: String,
    pub row_status: i32,
    pub update_time: i64,
    pub create_time: i64,
}

impl From<crate::db::nas_app_sms::Model> for SmsItem {
    fn from(model: crate::db::nas_app_sms::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            source_id: model.source_id,
            address: model.address,
            body: model.body,
            date: model.date,
            sms_type: model.sms_type,
            person: model.person,
            thread_id: model.thread_id,
            protocol: model.protocol,
            read: model.read,
            status: model.status,
            seen: model.seen,
            subject: model.subject,
            service_center: model.service_center,
            locked: model.locked,
            error_code: model.error_code,
            date_sent: model.date_sent,
            creator: model.creator,
            priority: model.priority,
            reply_path_present: model.reply_path_present,
            delivery_date: model.delivery_date,
            locked_as: model.locked_as,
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

/// 前端短信输入，保留系统短信来源编号和来源应用。
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SmsInput {
    pub id: Option<String>,
    pub nas_id: String,
    pub sync_time: i64,
    #[serde(alias = "resId")]
    pub source_id: Option<String>,
    pub address: String,
    pub body: String,
    pub date: i64,
    #[serde(rename = "type", alias = "smsType")]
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

fn into_db_input(input: SmsInput) -> AppResult<crate::db::SmsInput> {
    let id = match input.id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_id(value)?),
        _ => None,
    };
    let nas_id = match input.nas_id.trim() {
        "" => 0,
        value => parse_id(value)?,
    };
    Ok(crate::db::SmsInput {
        id,
        nas_id,
        sync_time: input.sync_time,
        source_id: input.source_id,
        address: input.address,
        body: input.body,
        date: input.date,
        sms_type: input.sms_type,
        person: input.person,
        thread_id: input.thread_id,
        protocol: input.protocol,
        read: input.read,
        status: input.status,
        seen: input.seen,
        subject: input.subject,
        service_center: input.service_center,
        locked: input.locked,
        error_code: input.error_code,
        date_sent: input.date_sent,
        creator: input.creator,
        priority: input.priority,
        reply_path_present: input.reply_path_present,
        delivery_date: input.delivery_date,
        locked_as: input.locked_as,
        source: input.source,
    })
}

#[tauri::command]
pub async fn sms_list(state: tauri::State<'_, AppState>) -> AppResult<Vec<SmsItem>> {
    let rows = crate::db::list_sms(&state.db).await?;
    Ok(rows.into_iter().map(SmsItem::from).collect())
}

#[tauri::command]
pub async fn sms_get(state: tauri::State<'_, AppState>, id: String) -> AppResult<Option<SmsItem>> {
    Ok(crate::db::get_sms(&state.db, parse_id(&id)?)
        .await?
        .map(SmsItem::from))
}

/// 新增或更新短信，返回保存后的完整记录。
#[tauri::command]
pub async fn sms_save(state: tauri::State<'_, AppState>, input: SmsInput) -> AppResult<SmsItem> {
    let input = into_db_input(input)?;
    let address = input.address.trim().to_string();
    if address.is_empty() {
        return Err(AppError::Api("电话号码不能为空".to_string()));
    }
    let body = input.body.trim().to_string();
    if body.is_empty() {
        return Err(AppError::Api("短信内容不能为空".to_string()));
    }

    let model = crate::db::save_sms(
        &state.db,
        crate::db::SmsInput {
            address,
            body,
            ..input
        },
    )
    .await?;
    Ok(model.into())
}

#[tauri::command]
pub async fn sms_delete(state: tauri::State<'_, AppState>, ids: Vec<String>) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的短信".to_string()));
    }
    Ok(crate::db::delete_sms(&state.db, &ids).await? as u32)
}

/// 导入已读取的短信数据；系统短信访问由对应平台桥接层负责。
#[tauri::command]
pub async fn sms_import(
    state: tauri::State<'_, AppState>,
    inputs: Vec<SmsInput>,
) -> AppResult<u32> {
    let inputs = inputs
        .into_iter()
        .map(into_db_input)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(crate::db::import_sms(&state.db, &inputs).await?)
}

/// 请求系统短信授权，读取后按来源编号导入或刷新本地记录。
#[tauri::command]
pub async fn sms_system_import(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> AppResult<u32> {
    let inputs = crate::plugins::sms_plugin::import_messages(&app)
        .await?
        .into_iter()
        .map(|value| {
            serde_json::from_value::<SmsInput>(value)
                .map_err(|error| AppError::Api(format!("系统短信格式无效：{error}")))
        })
        .collect::<AppResult<Vec<_>>>()?
        .into_iter()
        .map(into_db_input)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(crate::db::import_sms(&state.db, &inputs).await?)
}

/// 将选中的本地短信写入系统短信库，返回实际写入数量。
#[tauri::command]
pub async fn sms_system_export(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要导出的短信".to_string()));
    }
    let mut items = Vec::with_capacity(ids.len());
    for id in ids {
        if let Some(sms) = crate::db::get_sms(&state.db, id).await? {
            items.push(SmsItem::from(sms));
        }
    }
    let items = serde_json::to_value(items)?;
    crate::plugins::sms_plugin::export_messages(&app, &items).await
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SmsSyncResult {
    pub uploaded: u32,
    pub downloaded: u32,
    pub failed: u32,
}

const SMS_REMOTE_TIME_KEY: &str = "sms.remote_time";
const SMS_PULL_LIMIT: u32 = 50;

fn remote_sms(dto: &api::SyncSmsDto) -> crate::db::RemoteSms {
    crate::db::RemoteSms {
        nas_id: dto.nas_id,
        source_id: dto.effective_top_text(dto.source_id.as_deref(), "sourceId"),
        address: dto.address.clone().unwrap_or_default(),
        body: dto.body.clone().unwrap_or_default(),
        date: dto.date,
        sms_type: dto.sms_type as i32,
        person: dto.effective_text("person", ""),
        thread_id: dto.effective_text("thread_id", &dto.thread_id),
        protocol: dto.effective_i64("protocol", dto.protocol) as i32,
        read: dto.effective_i64("read", dto.read) as i32,
        status: dto.effective_i64("status", 0) as i32,
        seen: dto.effective_i64("seen", 0) as i32,
        subject: dto.effective_text("subject", dto.subject.as_deref().unwrap_or_default()),
        service_center: dto.effective_text("serviceCenter", ""),
        locked: dto.effective_i64("locked", 0) as i32,
        error_code: dto.effective_i64("errorCode", 0) as i32,
        date_sent: dto.effective_i64("dateSent", 0),
        creator: dto.effective_text("creator", ""),
        priority: dto.effective_i64("priority", 0) as i32,
        reply_path_present: dto.effective_text("replyPathPresent", ""),
        delivery_date: dto.effective_i64("deliveryDate", dto.delivery_date),
        locked_as: dto.effective_i64("lockedAs", 0) as i32,
        source: crate::api::app_source::normalize(Some(
            &dto.effective_top_text(dto.source.as_deref(), "source"),
        )),
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

/// 原生端把扩展字段写在 os_params 里，这里按同一套键名回传。
/// `source` / `resId` 已恢复顶层，不再双写。
fn sms_os_params(model: &crate::db::nas_app_sms::Model) -> Map<String, String> {
    Map::from([
        ("person".to_string(), model.person.clone()),
        ("thread_id".to_string(), model.thread_id.clone()),
        ("protocol".to_string(), model.protocol.to_string()),
        ("read".to_string(), model.read.to_string()),
        ("status".to_string(), model.status.to_string()),
        ("seen".to_string(), model.seen.to_string()),
        ("subject".to_string(), model.subject.clone()),
        ("serviceCenter".to_string(), model.service_center.clone()),
        ("locked".to_string(), model.locked.to_string()),
        ("errorCode".to_string(), model.error_code.to_string()),
        ("dateSent".to_string(), model.date_sent.to_string()),
        ("creator".to_string(), model.creator.clone()),
        ("priority".to_string(), model.priority.to_string()),
        (
            "replyPathPresent".to_string(),
            model.reply_path_present.clone(),
        ),
        ("lockedAs".to_string(), model.locked_as.to_string()),
        ("deliveryDate".to_string(), model.delivery_date.to_string()),
    ])
}

fn push_sms(model: &crate::db::nas_app_sms::Model) -> api::SmsPushDto {
    api::SmsPushDto {
        id: model.id,
        nas_id: model.nas_id,
        row_delete: model.row_delete,
        modify_time: model.modify_time,
        sync_time: model.sync_time,
        sync_result: model.sync_result,
        row_status: model.row_status,
        create_time: model.create_time,
        update_time: model.update_time,
            sms_type: model.sms_type,
            source_id: model.source_id.clone(),
            address: model.address.clone(),
            body: model.body.clone(),
            date: model.date,
            source: api::app_source::normalize(model.source.as_deref()),
            os_params: sms_os_params(model),
        }
}

/// 手动同步短信：与原生 NasSmsSync 一致，先上传 TODO，再按基线时间以 50 条分页增量拉取。
#[tauri::command]
pub async fn sms_sync(state: tauri::State<'_, AppState>) -> AppResult<SmsSyncResult> {
    let info = require_terminal(state.inner())?;
    let mut uploaded = 0u32;
    let mut downloaded = 0u32;
    let mut failed = 0u32;

    for sms in crate::db::list_sms_todo(&state.db).await? {
        let payload = push_sms(&sms);
        match api::sms_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::sms_result::NOT_FOUND {
                    crate::db::mark_sms_sync_terminal_failure(
                        &state.db,
                        sms.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sms_result::REJECTED {
                    crate::db::apply_remote_sms(&state.db, &remote_sms(&result), true).await?;
                    crate::db::mark_sms_sync_done(
                        &state.db,
                        sms.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                if result.sync_result as i32 == api::sms_result::ACCEPTED {
                    crate::db::mark_sms_sync_done(
                        &state.db,
                        sms.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                let message = format!("服务端返回未知同步结果 {}", result.sync_result);
                crate::db::mark_sms_sync_failure(&state.db, sms.id, &message).await?;
                logger::warn("短信", format!("上传短信 {}：{message}", sms.id));
                failed += 1;
            }
            Err(error) => {
                crate::db::mark_sms_sync_failure(&state.db, sms.id, &error.to_string()).await?;
                logger::warn("短信", format!("上传短信 {} 失败：{error}", sms.id));
                failed += 1;
            }
        }
    }

    let anchor_time = crate::db::get_setting(&state.db, SMS_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    let app = state.inner();
    let info = &info;
    // 固定时间锚点分页拉全，全部应用后再推进游标：同一 sync_time 记录超过一页时不会漏拉。
    let (remote_time, pulled) = super::pull_all(
        anchor_time,
        SMS_PULL_LIMIT,
        |page| api::sms_pull(&app.http, info, anchor_time, page, SMS_PULL_LIMIT),
        |item: api::SyncSmsDto| async move {
            crate::db::apply_remote_sms(&app.db, &remote_sms(&item), false)
                .await
                .map_err(Into::into)
        },
        |item: &api::SyncSmsDto| item.sync_time,
        "短信",
    )
    .await?;
    downloaded += pulled;

    if remote_time > anchor_time {
        crate::db::set_setting(&state.db, SMS_REMOTE_TIME_KEY, &remote_time.to_string()).await?;
    }

    Ok(SmsSyncResult {
        uploaded,
        downloaded,
        failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_uses_camel_case_and_type_key() {
        let input: SmsInput = serde_json::from_str(
            r#"{
                "id":"123",
                "nasId":"9001",
                "syncTime":12345,
                "address":"10086",
                "body":"内容",
                "date":1700000000000,
                "type":1,
                "person":"7",
                "threadId":"9",
                "serviceCenter":"+8613800000000",
                "replyPathPresent":"0",
                "deliveryDate":1700000001000,
                "lockedAs":1,
                "sourceId":"local-1",
                "source":"nas"
            }"#,
        )
        .expect("deserialize camel input");

        assert_eq!(input.id.as_deref(), Some("123"));
        assert_eq!(input.nas_id, "9001");
        assert_eq!(input.sync_time, 12345);
        assert_eq!(input.sms_type, 1);
        assert_eq!(input.thread_id, "9");
        assert_eq!(input.service_center, "+8613800000000");
        assert_eq!(input.delivery_date, 1_700_000_001_000);
        assert_eq!(input.source_id.as_deref(), Some("local-1"));
        assert_eq!(input.protocol, 0);
    }

    #[test]
    fn input_defaults_are_friendly() {
        let input: SmsInput =
            serde_json::from_str(r#"{"address":"10086"}"#).expect("deserialize minimal input");

        assert!(input.id.is_none());
        assert_eq!(input.nas_id, "");
        assert_eq!(input.sync_time, 0);
        assert_eq!(input.sms_type, 0);
        assert!(input.source_id.is_none());
    }

    #[test]
    fn item_serializes_camel_case_with_type_and_string_ids() {
        let model = crate::db::nas_app_sms::Model {
            id: 11,
            nas_id: 22,
            source_id: "res".to_string(),
            address: "10086".to_string(),
            body: "内容".to_string(),
            date: 1,
            sms_type: 2,
            person: String::new(),
            thread_id: String::new(),
            protocol: 0,
            read: 1,
            status: 0,
            seen: 1,
            subject: String::new(),
            service_center: String::new(),
            locked: 0,
            error_code: 0,
            date_sent: 0,
            creator: String::new(),
            priority: 0,
            reply_path_present: String::new(),
            delivery_date: 2,
            locked_as: 0,
            source: None,
            modify_time: 3,
            row_delete: 1,
            sync_time: 4,
            sync_handle: 3,
            sync_result: 2,
            sync_message: String::new(),
            row_status: 1,
            create_time: 5,
            update_time: 6,
        };
        let value = serde_json::to_value(SmsItem::from(model)).expect("serialize item");
        assert_eq!(value["id"], "11");
        assert_eq!(value["nasId"], "22");
        assert_eq!(value["type"], 2);
        assert_eq!(value["deliveryDate"], 2);
        assert_eq!(value["serviceCenter"], "");
        assert!(value.get("smsType").is_none());
    }

    #[test]
    fn parses_ids_and_nas_id_from_strings() {
        let input: SmsInput =
            serde_json::from_str(r#"{"id":"42","nasId":"9001"}"#).expect("deserialize ids");
        let converted = into_db_input(input).expect("convert input");
        assert_eq!(converted.id, Some(42));
        assert_eq!(converted.nas_id, 9001);

        let input: SmsInput =
            serde_json::from_str(r#"{"id":" ","nasId":""}"#).expect("deserialize blank ids");
        let converted = into_db_input(input).expect("convert blank input");
        assert_eq!(converted.id, None);
        assert_eq!(converted.nas_id, 0);
    }

    #[test]
    fn remote_dto_prefers_os_params_over_top_level_fields() {
        let dto: api::SyncSmsDto = serde_json::from_str(
            r#"{
                "nas_id":"9001",
                "sync_time":"2000",
                "address":"10086",
                "body":"远端",
                "type":2,
                "protocol":1,
                "read":0,
                "thread_id":"88",
                "os_params":{
                    "person":"7",
                    "thread_id":"9",
                    "protocol":"0",
                    "read":"1",
                    "status":"3",
                    "seen":"1",
                    "serviceCenter":"+8613800000000"
                }
            }"#,
        )
        .expect("deserialize remote sms");
        let remote = remote_sms(&dto);
        assert_eq!(remote.nas_id, 9001);
        assert_eq!(remote.sms_type, 2);
        assert_eq!(remote.person, "7");
        assert_eq!(remote.thread_id, "9");
        assert_eq!(remote.protocol, 0);
        assert_eq!(remote.read, 1);
        assert_eq!(remote.status, 3);
        assert_eq!(remote.seen, 1);
        assert_eq!(remote.service_center, "+8613800000000");
        assert_eq!(remote.row_delete, row_delete::NO);
    }
}
