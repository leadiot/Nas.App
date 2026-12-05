use crate::api;
use crate::error::{AppError, AppResult};
use crate::logger;
use crate::state::AppState;
use crate::sync::model::row_delete;
use sea_orm::DbErr;
use serde::{Deserialize, Serialize};

use super::{parse_id, parse_ids, require_terminal};

// =================== Otp ===================

/// 令牌视图对象，id / nasId 以字符串返回，避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpItem {
    pub id: String,
    pub nas_id: String,
    pub issuer: String,
    pub account: String,
    pub secret: String,
    pub secret_alg: i32,
    /// 算法：1 SHA1 / 2 SHA256 / 3 SHA512。
    pub algorithm: i32,
    /// 验证码位数：4 / 6 / 8。
    pub digits: i32,
    /// 周期（秒）。
    pub period: i32,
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

impl From<crate::db::nas_app_otp::Model> for OtpItem {
    fn from(model: crate::db::nas_app_otp::Model) -> Self {
        Self {
            id: model.id.to_string(),
            nas_id: model.nas_id.to_string(),
            issuer: model.issuer.unwrap_or_default(),
            account: model.account,
            secret: model.secret,
            secret_alg: model.secret_alg,
            algorithm: model.algorithm,
            digits: model.digits,
            period: model.period,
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

/// 前端可能把数值写成字符串或非数字文本，解析失败时取 0，由保存逻辑回落默认值。
fn deserialize_number<'de, D>(deserializer: D) -> Result<i32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Loose {
        Int(i64),
        Float(f64),
        Text(String),
    }

    Ok(match Option::<Loose>::deserialize(deserializer)? {
        Some(Loose::Int(value)) => value as i32,
        Some(Loose::Float(value)) => value as i32,
        Some(Loose::Text(text)) => text.trim().parse::<i32>().unwrap_or(0),
        None => 0,
    })
}

/// 前端令牌输入，保留旧缓存迁移用的 nasId 与 syncTime。
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct OtpInput {
    pub id: Option<String>,
    pub nas_id: String,
    pub sync_time: i64,
    pub issuer: String,
    pub account: String,
    pub secret: String,
    #[serde(deserialize_with = "deserialize_number")]
    pub algorithm: i32,
    #[serde(deserialize_with = "deserialize_number")]
    pub digits: i32,
    #[serde(deserialize_with = "deserialize_number")]
    pub period: i32,
}

fn into_db_input(input: OtpInput) -> AppResult<crate::db::OtpInput> {
    let id = match input.id.as_deref().map(str::trim) {
        Some(value) if !value.is_empty() => Some(parse_id(value)?),
        _ => None,
    };
    let nas_id = match input.nas_id.trim() {
        "" => 0,
        value => parse_id(value)?,
    };
    Ok(crate::db::OtpInput {
        id,
        nas_id,
        sync_time: input.sync_time,
        issuer: input.issuer,
        account: input.account,
        secret: input.secret,
        algorithm: input.algorithm,
        digits: input.digits,
        period: input.period,
    })
}

/// 重复密钥属于业务提示，转成可直接展示的接口错误。
fn otp_error(error: DbErr) -> AppError {
    match error {
        DbErr::Custom(message) if message == crate::db::SECRET_EXISTS => AppError::Api(message),
        other => other.into(),
    }
}

#[tauri::command]
pub async fn otp_list(state: tauri::State<'_, AppState>) -> AppResult<Vec<OtpItem>> {
    let rows = crate::db::list_otp(&state.db).await?;
    Ok(rows.into_iter().map(OtpItem::from).collect())
}

#[tauri::command]
pub async fn otp_get(state: tauri::State<'_, AppState>, id: String) -> AppResult<Option<OtpItem>> {
    Ok(crate::db::get_otp(&state.db, parse_id(&id)?)
        .await?
        .map(OtpItem::from))
}

/// 新增或更新令牌，校验规则对齐原生 AppTotpEditActivity.save。
#[tauri::command]
pub async fn otp_save(state: tauri::State<'_, AppState>, input: OtpInput) -> AppResult<OtpItem> {
    let input = into_db_input(input)?;
    let account = input.account.trim().to_string();
    if account.is_empty() {
        return Err(AppError::Api("账号不能为空".to_string()));
    }
    let secret = crate::db::normalize_secret(&input.secret);
    if secret.is_empty() {
        return Err(AppError::Api("密钥不能为空".to_string()));
    }
    if crate::db::decode_base32(&secret).is_none() {
        return Err(AppError::Api("密钥格式不正确".to_string()));
    }

    let saved = crate::db::save_otp(
        &state.db,
        crate::db::OtpInput {
            account,
            secret,
            ..input
        },
    )
    .await
    .map_err(otp_error)?;
    Ok(saved.into())
}

#[tauri::command]
pub async fn otp_delete(state: tauri::State<'_, AppState>, ids: Vec<String>) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的令牌".to_string()));
    }
    Ok(crate::db::delete_otp(&state.db, &ids).await? as u32)
}

/// 导入旧缓存中的令牌：按密钥去重 upsert，并恢复已同步记录的远端身份。
#[tauri::command]
pub async fn otp_import(
    state: tauri::State<'_, AppState>,
    inputs: Vec<OtpInput>,
) -> AppResult<u32> {
    let inputs = inputs
        .into_iter()
        .map(into_db_input)
        .collect::<AppResult<Vec<_>>>()?;
    Ok(crate::db::import_otp(&state.db, &inputs).await?)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OtpSyncResult {
    pub uploaded: u32,
    pub downloaded: u32,
    pub failed: u32,
}

const OTP_REMOTE_TIME_KEY: &str = "otp.remote_time";
const OTP_PULL_LIMIT: u32 = 50;

fn remote_otp(dto: &api::SyncOtpDto) -> crate::db::RemoteOtp {
    crate::db::RemoteOtp {
        nas_id: dto.nas_id,
        issuer: dto.issuer.clone().unwrap_or_default(),
        account: dto.account.clone().unwrap_or_default(),
        secret: dto.secret.clone().unwrap_or_default(),
        algorithm: dto.algorithm as i32,
        digits: dto.digits as i32,
        period: dto.period as i32,
        row_delete: if dto.row_delete as i32 == row_delete::YES {
            row_delete::YES
        } else {
            row_delete::NO
        },
        modify_time: dto.modify_time,
        sync_time: dto.sync_time,
    }
}

fn push_otp(model: &crate::db::nas_app_otp::Model) -> api::OtpPushDto {
    api::OtpPushDto {
        // 与原生 NasTotpSync.savePushDao 一致：上传时把本地编号换成服务端编号。
        id: model.nas_id,
        nas_id: model.nas_id,
        row_delete: model.row_delete,
        modify_time: model.modify_time,
        sync_time: model.sync_time,
        sync_result: model.sync_result,
        row_status: model.row_status,
        create_time: model.create_time,
        update_time: model.update_time,
        issuer: model.issuer.clone().unwrap_or_default(),
        account: model.account.clone(),
        secret: model.secret.clone(),
        secret_alg: model.secret_alg,
        algorithm: model.algorithm,
        digits: model.digits,
        period: model.period,
    }
}

/// 手动同步令牌：与原生 NasTotpSync 一致，先上传 TODO，再按基线时间以 50 条分页增量拉取。
#[tauri::command]
pub async fn otp_sync(state: tauri::State<'_, AppState>) -> AppResult<OtpSyncResult> {
    let info = require_terminal(state.inner())?;
    let mut uploaded = 0u32;
    let mut downloaded = 0u32;
    let mut failed = 0u32;

    for otp in crate::db::list_otp_todo(&state.db).await? {
        let payload = push_otp(&otp);
        match api::otp_push(&state.http, &info, &payload).await {
            Ok(result) => {
                if result.sync_result as i32 == api::otp_result::NOT_FOUND {
                    crate::db::mark_otp_sync_terminal_failure(
                        &state.db,
                        otp.id,
                        "服务端返回找不到数据！",
                    )
                    .await?;
                    failed += 1;
                    continue;
                }

                if result.sync_result as i32 == api::otp_result::REJECTED {
                    crate::db::apply_remote_otp(&state.db, &remote_otp(&result), true).await?;
                    crate::db::mark_otp_sync_done(
                        &state.db,
                        otp.id,
                        result.nas_id,
                        result.sync_time,
                        "已使用服务端数据！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                if result.sync_result as i32 == api::otp_result::ACCEPTED {
                    crate::db::mark_otp_sync_done(
                        &state.db,
                        otp.id,
                        result.nas_id,
                        result.sync_time,
                        "数据同步完成！",
                    )
                    .await?;
                    uploaded += 1;
                    continue;
                }

                let message = format!("服务端返回未知同步结果 {}", result.sync_result);
                crate::db::mark_otp_sync_failure(&state.db, otp.id, &message).await?;
                logger::warn("令牌", format!("上传令牌 {}：{message}", otp.id));
                failed += 1;
            }
            Err(error) => {
                crate::db::mark_otp_sync_failure(&state.db, otp.id, &error.to_string()).await?;
                logger::warn("令牌", format!("上传令牌 {} 失败：{error}", otp.id));
                failed += 1;
            }
        }
    }

    let anchor_time = crate::db::get_setting(&state.db, OTP_REMOTE_TIME_KEY)
        .await?
        .and_then(|value| value.trim().parse::<i64>().ok())
        .unwrap_or(0);

    // 固定时间锚点分页拉全，全部应用后再推进游标：同一 sync_time 记录超过一页时不会漏拉。
    let mut remote_time = anchor_time;
    let mut page = 1;
    loop {
        let result = api::otp_pull(&state.http, &info, anchor_time, page, OTP_PULL_LIMIT).await?;
        let count = result.items.len();

        for item in &result.items {
            if item.sync_time > remote_time {
                remote_time = item.sync_time;
            }
            if crate::db::apply_remote_otp(&state.db, &remote_otp(item), false).await? {
                downloaded += 1;
            }
        }

        if count < OTP_PULL_LIMIT as usize {
            break;
        }
        page += 1;
        if page > super::PULL_MAX_PAGES {
            logger::warn("令牌", format!("增量拉取超过 {} 页，本次提前结束", super::PULL_MAX_PAGES));
            break;
        }
    }

    if remote_time > anchor_time {
        crate::db::set_setting(&state.db, OTP_REMOTE_TIME_KEY, &remote_time.to_string()).await?;
    }

    Ok(OtpSyncResult {
        uploaded,
        downloaded,
        failed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_uses_camel_case_and_friendly_defaults() {
        let input: OtpInput = serde_json::from_str(
            r#"{
                "id":"123",
                "nasId":"9001",
                "syncTime":12345,
                "issuer":"GitHub",
                "account":"user@example.com",
                "secret":"jbswy3dp ehpk3pxp",
                "algorithm":2,
                "digits":8,
                "period":60
            }"#,
        )
        .expect("deserialize camel input");

        assert_eq!(input.id.as_deref(), Some("123"));
        assert_eq!(input.nas_id, "9001");
        assert_eq!(input.sync_time, 12345);
        assert_eq!(input.algorithm, 2);
        assert_eq!(input.digits, 8);
        assert_eq!(input.period, 60);

        let input: OtpInput =
            serde_json::from_str(r#"{"account":"user@example.com"}"#).expect("minimal input");
        assert!(input.id.is_none());
        assert_eq!(input.nas_id, "");
        assert_eq!(input.sync_time, 0);
        assert_eq!(input.secret, "");
        assert_eq!(input.algorithm, 0);
        assert_eq!(input.period, 0);
    }

    #[test]
    fn input_tolerates_text_and_invalid_numbers() {
        let input: OtpInput = serde_json::from_str(
            r#"{"account":"user","secret":"JBSWY3DPEHPK3PXP","algorithm":"abc","digits":"8","period":"45"}"#,
        )
        .expect("deserialize loose numbers");

        assert_eq!(input.algorithm, 0);
        assert_eq!(input.digits, 8);
        assert_eq!(input.period, 45);
    }

    #[test]
    fn parses_ids_and_nas_id_from_strings() {
        let input: OtpInput =
            serde_json::from_str(r#"{"id":"42","nasId":"9001"}"#).expect("deserialize ids");
        let converted = into_db_input(input).expect("convert input");
        assert_eq!(converted.id, Some(42));
        assert_eq!(converted.nas_id, 9001);

        let input: OtpInput =
            serde_json::from_str(r#"{"id":" ","nasId":""}"#).expect("deserialize blank ids");
        let converted = into_db_input(input).expect("convert blank input");
        assert_eq!(converted.id, None);
        assert_eq!(converted.nas_id, 0);
    }

    #[test]
    fn item_serializes_camel_case_with_string_ids() {
        let model = crate::db::nas_app_otp::Model {
            id: 11,
            issuer: Some("GitHub".to_string()),
            account: "user@example.com".to_string(),
            secret: "JBSWY3DPEHPK3PXP".to_string(),
            secret_alg: 1,
            algorithm: 2,
            digits: 8,
            period: 60,
            nas_id: 22,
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
        let value = serde_json::to_value(OtpItem::from(model)).expect("serialize item");
        assert_eq!(value["id"], "11");
        assert_eq!(value["nasId"], "22");
        assert_eq!(value["secretAlg"], 1);
        assert_eq!(value["algorithm"], 2);
        assert_eq!(value["digits"], 8);
        assert_eq!(value["period"], 60);
        assert!(value.get("nas_id").is_none());
        assert!(value.get("rowDelete").is_some());
    }

    #[test]
    fn duplicate_secret_error_is_user_facing() {
        let error = otp_error(DbErr::Custom(crate::db::SECRET_EXISTS.to_string()));
        assert!(matches!(error, AppError::Api(ref message) if message == "该令牌已存在"));
        assert!(matches!(
            otp_error(DbErr::RecordNotFound("x".to_string())),
            AppError::Database(_)
        ));
    }

    #[test]
    fn remote_dto_maps_to_db_fields() {
        let dto: api::SyncOtpDto = serde_json::from_str(
            r#"{
                "nas_id":"9001",
                "sync_time":"2000",
                "row_delete":"2",
                "modify_time":"1500",
                "issuer":"GitHub",
                "account":"user@example.com",
                "secret":"jbswy3dp ehpk3pxp",
                "algorithm":"2",
                "digits":"8",
                "period":"60"
            }"#,
        )
        .expect("deserialize remote otp");

        let remote = remote_otp(&dto);
        assert_eq!(remote.nas_id, 9001);
        assert_eq!(remote.sync_time, 2000);
        assert_eq!(remote.row_delete, row_delete::YES);
        assert_eq!(remote.secret, "jbswy3dp ehpk3pxp");
        assert_eq!(remote.algorithm, 2);
        assert_eq!(remote.digits, 8);
        assert_eq!(remote.period, 60);
    }
}
