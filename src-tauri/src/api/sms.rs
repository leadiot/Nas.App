use super::{AppResult, PageResult, api_url, get_query, post_json};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap as Map;

/// 服务端 Push 返回的同步结果，见 NasSyncResultEnum。
pub mod sms_result {
    pub const ACCEPTED: i32 = 1;
    pub const REJECTED: i32 = 2;
    pub const NOT_FOUND: i32 = 3;
}

/// 上传短信，字段遵循 SyncAppSmsDto 与原生 NasAppSmsDto 的线协议。
#[derive(Debug, Serialize)]
pub struct SmsPushDto {
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    #[serde(rename = "type")]
    pub sms_type: i32,
    pub address: String,
    pub body: String,
    pub date: i64,
    pub delivery_date: i64,
    pub source: String,
    pub res_id: String,
    /// 原生端把扩展字段（person、thread_id、status 等）以字符串放在 os_params 里。
    pub os_params: Map<String, String>,
}

/// 服务端返回的短信，同时兼容 snake_case、camelCase 与字符串 Long。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncSmsDto {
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
    #[serde(alias = "resId")]
    pub res_id: Option<String>,
    pub address: Option<String>,
    pub body: Option<String>,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub date: i64,
    #[serde(alias = "deliveryDate", deserialize_with = "super::de::i64_or_string")]
    pub delivery_date: i64,
    /// 短信类型，服务端字段名为 type。
    #[serde(alias = "type", deserialize_with = "super::de::i64_or_string")]
    pub sms_type: i64,
    pub source: Option<String>,
    /// 服务端顶层的协议字段，原生端实际写在 os_params 里。
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub protocol: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub read: i64,
    pub subject: Option<String>,
    /// 服务端会话编号为 Long，本地按字符串保存。
    #[serde(default, alias = "threadId", deserialize_with = "super::de::text")]
    pub thread_id: String,
    #[serde(alias = "osParams")]
    pub os_params: serde_json::Value,
}

impl SyncSmsDto {
    fn os_param(&self, key: &str) -> Option<&serde_json::Value> {
        self.os_params.as_object()?.get(key)
    }

    /// 原生端把扩展字段放在 os_params；存在时优先采用，否则使用服务端顶层字段。
    pub fn effective_i64(&self, key: &str, fallback: i64) -> i64 {
        match self.os_param(key) {
            Some(serde_json::Value::Number(value)) => value.as_i64().unwrap_or(fallback),
            Some(serde_json::Value::String(value)) => {
                value.trim().parse::<i64>().unwrap_or(fallback)
            }
            _ => fallback,
        }
    }

    pub fn effective_text(&self, key: &str, fallback: &str) -> String {
        match self.os_param(key) {
            Some(serde_json::Value::String(value)) => value.clone(),
            Some(serde_json::Value::Number(value)) => value.to_string(),
            _ => fallback.to_string(),
        }
    }
}

/// 增量拉取短信：GET /NasSyncSms/Pull。
pub async fn sms_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncSmsDto>> {
    let url = api_url(&info.host, "/NasSyncSms/Pull");
    let query = vec![
        ("time", time.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];
    get_query(http, &url, &query, info).await
}

/// 上传单条短信：POST /NasSyncSms/Push。
pub async fn sms_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    sms: &SmsPushDto,
) -> AppResult<SyncSmsDto> {
    let url = api_url(&info.host, "/NasSyncSms/Push");
    post_json(http, &url, sms, Some(info)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_snake_case_with_string_longs() {
        let dto: SyncSmsDto = serde_json::from_str(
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
                "res_id":"42",
                "address":"10086",
                "body":"你好",
                "date":"1700000000000",
                "delivery_date":"1700000001000",
                "type":"2",
                "source":"nas",
                "os_params":{
                    "person":"7",
                    "thread_id":"9",
                    "protocol":"0",
                    "read":"1",
                    "status":"0",
                    "seen":"1"
                }
            }"#,
        )
        .expect("deserialize snake sms");

        assert_eq!(dto.nas_id, 9001);
        assert_eq!(dto.sync_time, 2000);
        assert_eq!(dto.date, 1_700_000_000_000);
        assert_eq!(dto.delivery_date, 1_700_000_001_000);
        assert_eq!(dto.sms_type, 2);
        assert_eq!(dto.effective_text("person", ""), "7");
        assert_eq!(dto.effective_text("thread_id", ""), "9");
        assert_eq!(dto.effective_i64("read", dto.read), 1);
        assert_eq!(dto.effective_i64("seen", 0), 1);
    }

    #[test]
    fn deserializes_camel_case_and_top_level_fallbacks() {
        let dto: SyncSmsDto = serde_json::from_str(
            r#"{
                "nasId":"9002",
                "rowDelete":"2",
                "modifyTime":"3000",
                "syncTime":"4000",
                "syncResult":"2",
                "resId":"43",
                "address":"95588",
                "body":"服务端短信",
                "deliveryDate":"5000",
                "protocol":"1",
                "read":"1",
                "subject":"主题",
                "threadId":"88",
                "osParams":null
            }"#,
        )
        .expect("deserialize camel sms");

        assert_eq!(dto.nas_id, 9002);
        assert_eq!(dto.sync_time, 4000);
        assert_eq!(dto.sync_result, 2);
        assert_eq!(dto.delivery_date, 5000);
        assert_eq!(dto.effective_i64("protocol", dto.protocol), 1);
        assert_eq!(
            dto.effective_text("subject", dto.subject.as_deref().unwrap_or("")),
            "主题"
        );
        assert_eq!(dto.thread_id, "88");
        assert!(dto.os_params.is_null());
    }

    #[test]
    fn deserializes_missing_fields_as_defaults() {
        let dto: SyncSmsDto =
            serde_json::from_str(r#"{"body":"只有内容"}"#).expect("deserialize minimal sms");

        assert_eq!(dto.body.as_deref(), Some("只有内容"));
        assert_eq!(dto.nas_id, 0);
        assert_eq!(dto.sms_type, 0);
        assert_eq!(dto.effective_i64("lock_as", 0), 0);
        assert_eq!(dto.effective_text("creator", ""), "");
    }

    #[test]
    fn push_uses_server_snake_case_and_os_params() {
        let payload = SmsPushDto {
            id: 1,
            nas_id: 2,
            row_delete: 1,
            modify_time: 3,
            sync_time: 4,
            sync_result: 0,
            row_status: 1,
            create_time: 5,
            update_time: 6,
            sms_type: 2,
            address: "10086".to_string(),
            body: "内容".to_string(),
            date: 7,
            delivery_date: 8,
            source: "nas".to_string(),
            res_id: "local".to_string(),
            os_params: Map::from([("thread_id".to_string(), "9".to_string())]),
        };
        let value = serde_json::to_value(payload).expect("serialize push");
        assert_eq!(value["type"], 2);
        assert!(value.get("smsType").is_none());
        assert_eq!(value["delivery_date"], 8);
        assert!(value.get("deliveryDate").is_none());
        assert_eq!(value["os_params"]["thread_id"], "9");
        assert_eq!(value["res_id"], "local");
    }
}
