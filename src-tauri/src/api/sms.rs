use super::{AppResult, PageResult};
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
/// `source` / `source_id` 为顶层字段；其余应用不支持的系统短信属性收进 os_params，不双写。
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
    /// 来源系统的真实 ID，用于恢复时更新指定系统记录。
    pub source_id: String,
    pub address: String,
    pub body: String,
    pub date: i64,
    /// 来源品牌代码：nas / xiaomi / oppo / huawei 等，直接创建为 nas。
    pub source: String,
    /// 原生端把扩展字段（delivery_date、person、thread_id 等）以字符串放在 os_params 里。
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
    #[serde(alias = "sourceId", alias = "resId", alias = "res_id")]
    pub source_id: Option<String>,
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

    /// 来源 / 资源编号以顶层为准，仅历史原生数据在 os_params 中时才回退读取。
    pub fn effective_top_text(&self, top: Option<&str>, key: &str) -> String {
        let top = top.unwrap_or_default().trim();
        if !top.is_empty() {
            return top.to_string();
        }
        self.effective_text(key, "")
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
    super::sync_pull(http, info, "/NasSyncSms/Pull", time, page, limit).await
}

/// 上传单条短信：POST /NasSyncSms/Push。
pub async fn sms_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    sms: &SmsPushDto,
) -> AppResult<SyncSmsDto> {
    super::sync_push(http, info, "/NasSyncSms/Push", sms).await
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
            source_id: "42".to_string(),
            address: "10086".to_string(),
            body: "内容".to_string(),
            date: 7,
            source: "xiaomi".to_string(),
            os_params: Map::from([("thread_id".to_string(), "9".to_string())]),
        };
        let value = serde_json::to_value(payload).expect("serialize push");
        assert_eq!(value["type"], 2);
        assert!(value.get("smsType").is_none());
        assert!(value.get("delivery_date").is_none());
        assert_eq!(value["source"], "xiaomi");
        assert_eq!(value["source_id"], "42");
        assert_eq!(value["os_params"]["thread_id"], "9");
        assert!(value["os_params"].get("source").is_none());
        assert!(value["os_params"].get("resId").is_none());
    }

    #[test]
    fn pull_prefers_top_level_source_and_source_id() {
        let dto: SyncSmsDto = serde_json::from_str(
            r#"{
                "body":"短信",
                "source":"ios",
                "source_id":"99",
                "os_params":{"source":"System Sms","sourceId":"legacy"}
            }"#,
        )
        .expect("deserialize sms");
        assert_eq!(dto.effective_top_text(dto.source.as_deref(), "source"), "ios");
        assert_eq!(
            dto.effective_top_text(dto.source_id.as_deref(), "sourceId"),
            "99"
        );

        let legacy: SyncSmsDto = serde_json::from_str(
            r#"{"body":"旧短信","resId":"7","os_params":{"source":"android"}}"#,
        )
        .expect("deserialize legacy sms");
        assert_eq!(
            legacy.effective_top_text(legacy.source.as_deref(), "source"),
            "android"
        );
        assert_eq!(
            legacy.effective_top_text(legacy.source_id.as_deref(), "sourceId"),
            "7"
        );
    }
}
