use super::{AppResult, PageResult, api_url, get_query, post_json};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 服务端 Push 返回的同步结果，见 NasSyncResultEnum。
pub mod otp_result {
    pub const ACCEPTED: i32 = 1;
    pub const REJECTED: i32 = 2;
    pub const NOT_FOUND: i32 = 3;
}

/// 上传令牌，字段遵循 NasAppOtpDto 与 NasSyncDataDto 的线协议。
/// 原生 DTO 只有 issuer / account / secret / secret_alg / algorithm / digits / period，
/// 没有 os_params 之类的扩展字段。
#[derive(Debug, Serialize)]
pub struct OtpPushDto {
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    pub issuer: String,
    pub account: String,
    pub secret: String,
    pub secret_alg: i32,
    pub algorithm: i32,
    pub digits: i32,
    pub period: i32,
}

/// 服务端返回的令牌，同时兼容 snake_case、camelCase 与字符串 Long。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncOtpDto {
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub id: i64,
    #[serde(alias = "nasId", deserialize_with = "super::de::i64_or_string")]
    pub nas_id: i64,
    #[serde(alias = "rowDelete", deserialize_with = "super::de::i64_or_string")]
    pub row_delete: i64,
    #[serde(alias = "modifyTime", deserialize_with = "super::de::i64_or_string")]
    pub modify_time: i64,
    #[serde(alias = "syncTime", deserialize_with = "super::de::i64_or_string")]
    pub sync_time: i64,
    #[serde(alias = "syncResult", deserialize_with = "super::de::i64_or_string")]
    pub sync_result: i64,
    #[serde(alias = "rowStatus", deserialize_with = "super::de::i64_or_string")]
    pub row_status: i64,
    #[serde(alias = "createTime", deserialize_with = "super::de::i64_or_string")]
    pub create_time: i64,
    #[serde(alias = "updateTime", deserialize_with = "super::de::i64_or_string")]
    pub update_time: i64,
    pub issuer: Option<String>,
    pub account: Option<String>,
    pub secret: Option<String>,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub algorithm: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub digits: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub period: i64,
}

/// 增量拉取令牌：GET /NasSyncOtp/Pull。
pub async fn otp_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncOtpDto>> {
    let url = api_url(&info.host, "/NasSyncOtp/Pull");
    let query = vec![
        ("time", time.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];
    get_query(http, &url, &query, info).await
}

/// 上传单条令牌：POST /NasSyncOtp/Push。
pub async fn otp_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    otp: &OtpPushDto,
) -> AppResult<SyncOtpDto> {
    let url = api_url(&info.host, "/NasSyncOtp/Push");
    post_json(http, &url, otp, Some(info)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_snake_case_with_string_longs() {
        let dto: SyncOtpDto = serde_json::from_str(
            r#"{
                "id":"11",
                "nas_id":"9001",
                "row_delete":"1",
                "modify_time":"1000",
                "sync_time":"2000",
                "sync_result":"1",
                "row_status":"1",
                "create_time":"10",
                "update_time":"20",
                "issuer":"GitHub",
                "account":"user@example.com",
                "secret":"JBSWY3DPEHPK3PXP",
                "secret_alg":"1",
                "algorithm":"2",
                "digits":"8",
                "period":"60"
            }"#,
        )
        .expect("deserialize snake otp");

        assert_eq!(dto.id, 11);
        assert_eq!(dto.nas_id, 9001);
        assert_eq!(dto.row_delete, 1);
        assert_eq!(dto.sync_time, 2000);
        assert_eq!(dto.sync_result, 1);
        assert_eq!(dto.algorithm, 2);
        assert_eq!(dto.digits, 8);
        assert_eq!(dto.period, 60);
        assert_eq!(dto.account.as_deref(), Some("user@example.com"));
    }

    #[test]
    fn deserializes_camel_case_and_missing_fields() {
        let dto: SyncOtpDto = serde_json::from_str(
            r#"{
                "nasId":"9002",
                "rowDelete":"2",
                "modifyTime":"3000",
                "syncTime":"4000",
                "syncResult":"2",
                "secretAlg":1,
                "issuer":"GitLab"
            }"#,
        )
        .expect("deserialize camel otp");

        assert_eq!(dto.nas_id, 9002);
        assert_eq!(dto.row_delete, 2);
        assert_eq!(dto.sync_time, 4000);
        assert_eq!(dto.sync_result, 2);
        assert_eq!(dto.issuer.as_deref(), Some("GitLab"));
        assert!(dto.account.is_none());
        assert_eq!(dto.algorithm, 0);
        assert_eq!(dto.period, 0);

        let dto: SyncOtpDto =
            serde_json::from_str(r#"{"account":"only"}"#).expect("deserialize minimal otp");
        assert_eq!(dto.account.as_deref(), Some("only"));
        assert_eq!(dto.nas_id, 0);
        assert_eq!(dto.sync_time, 0);
    }

    #[test]
    fn push_uses_server_snake_case() {
        let payload = OtpPushDto {
            id: 1,
            nas_id: 2,
            row_delete: 1,
            modify_time: 3,
            sync_time: 4,
            sync_result: 0,
            row_status: 1,
            create_time: 5,
            update_time: 6,
            issuer: "GitHub".to_string(),
            account: "user@example.com".to_string(),
            secret: "JBSWY3DPEHPK3PXP".to_string(),
            secret_alg: 1,
            algorithm: 2,
            digits: 8,
            period: 60,
        };
        let value = serde_json::to_value(payload).expect("serialize push");
        assert_eq!(value["nas_id"], 2);
        assert_eq!(value["secret_alg"], 1);
        assert_eq!(value["period"], 60);
        assert!(value.get("nasId").is_none());
        assert!(value.get("secretAlg").is_none());
        assert!(value.get("os_params").is_none());
    }
}
