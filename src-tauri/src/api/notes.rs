use super::{AppResult, PageResult};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap as Map;

/// 上传便签使用的请求体，字段名与服务端 SyncAppNotesDto 保持一致（snake_case）。
/// `source` / `source_id` 为顶层字段；其余应用不支持的系统便签属性收进 os_params，不双写。
#[derive(Debug, Serialize)]
pub struct NotePushDto {
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    pub client: i32,
    pub types: i32,
    pub title: String,
    pub content: String,
    pub cat_id: i64,
    /// 来源品牌代码：nas / xiaomi / oppo / huawei 等，直接创建为 nas。
    pub source: String,
    /// 来源品牌系统中的真实 ID，用于恢复时更新指定系统记录。
    pub source_id: String,
    pub pinned: bool,
    pub os_params: Map<String, String>,
}

/// 服务端返回的便签，同时兼容 snake_case 与 camelCase 命名。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncNoteDto {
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
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub client: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub types: i64,
    pub title: String,
    pub content: Option<String>,
    pub folder: Option<String>,
    #[serde(alias = "catId", deserialize_with = "super::de::i64_or_string")]
    pub cat_id: i64,
    pub source: Option<String>,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub color: i64,
    #[serde(
        alias = "dateCreated",
        alias = "note_create_time",
        deserialize_with = "super::de::i64_or_string"
    )]
    pub date_created: i64,
    #[serde(
        alias = "dateModified",
        alias = "note_update_time",
        deserialize_with = "super::de::i64_or_string"
    )]
    pub date_modified: i64,
    #[serde(alias = "reminderTime", deserialize_with = "super::de::i64_or_string")]
    pub reminder_time: i64,
    pub pinned: bool,
    pub archived: bool,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub priority: i64,
    #[serde(alias = "sourceId", alias = "resId", alias = "res_id")]
    pub source_id: Option<String>,
    #[serde(alias = "osParams")]
    pub os_params: serde_json::Value,
}

impl SyncNoteDto {
    fn os_param(&self, key: &str) -> Option<&serde_json::Value> {
        self.os_params.as_object()?.get(key)
    }

    /// 原生端把扩展字段放在 os_params；存在时优先采用，否则使用服务端顶层字段。
    pub fn effective_bool(&self, key: &str, fallback: bool) -> bool {
        match self.os_param(key) {
            Some(serde_json::Value::Bool(value)) => *value,
            Some(serde_json::Value::String(value)) => {
                matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "1")
            }
            Some(serde_json::Value::Number(value)) => value.as_i64().unwrap_or(0) != 0,
            _ => fallback,
        }
    }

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

/// 把应用不支持的 OS 属性组装成字符串字典，与原生端 os_params 口径一致。
/// `source` / `sourceId` 已恢复顶层，不再双写到 os_params。
pub fn note_os_params(row: &crate::db::nas_app_notes::Model) -> Map<String, String> {
    Map::from([
        ("folder".to_string(), row.folder.clone()),
        ("color".to_string(), row.color.to_string()),
        ("dateCreated".to_string(), row.date_created.to_string()),
        ("dateModified".to_string(), row.date_modified.to_string()),
        ("reminderTime".to_string(), row.reminder_time.to_string()),
        ("archived".to_string(), row.archived.to_string()),
        ("priority".to_string(), row.priority.to_string()),
    ])
}

/// 增量拉取便签：GET /NasSyncNotes/Pull。
pub async fn note_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncNoteDto>> {
    super::sync_pull(http, info, "/NasSyncNotes/Pull", time, page, limit).await
}

/// 上传单条便签：POST /NasSyncNotes/Push。
pub async fn note_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    note: &NotePushDto,
) -> AppResult<SyncNoteDto> {
    super::sync_push(http, info, "/NasSyncNotes/Push", note).await
}

/// 上传便签目录使用的请求体，字段名与服务端 SyncAppNotesCatDto 保持一致（snake_case）。
#[derive(Debug, Serialize)]
pub struct NoteCatPushDto {
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    pub name: String,
    pub color: String,
    pub od: i32,
    pub terminal_id: i64,
}

/// 服务端返回的便签目录，兼容 snake_case 与 camelCase。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncNoteCatDto {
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
    pub name: String,
    pub color: Option<String>,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub od: i64,
    #[serde(
        alias = "terminalId",
        deserialize_with = "super::de::i64_or_string"
    )]
    pub terminal_id: i64,
}

/// 增量拉取便签目录：GET /NasSyncNotesCat/Pull。
pub async fn note_cat_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncNoteCatDto>> {
    super::sync_pull(http, info, "/NasSyncNotesCat/Pull", time, page, limit).await
}

/// 上传单条便签目录：POST /NasSyncNotesCat/Push。
pub async fn note_cat_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    cat: &NoteCatPushDto,
) -> AppResult<SyncNoteCatDto> {
    super::sync_push(http, info, "/NasSyncNotesCat/Push", cat).await
}

#[cfg(test)]
mod tests {
    use super::SyncNoteDto;

    #[test]
    fn native_os_params_override_top_level_fields() {
        let dto: SyncNoteDto = serde_json::from_str(
            r#"{
                "nas_id": 7,
                "title": "原生便签",
                "pinned": false,
                "archived": false,
                "priority": 0,
                "reminder_time": 0,
                "os_params": {
                    "pinned": "true",
                    "archived": "1",
                    "priority": "2",
                    "reminderTime": "123456"
                }
            }"#,
        )
        .expect("deserialize native note");

        assert!(dto.effective_bool("pinned", dto.pinned));
        assert!(dto.effective_bool("archived", dto.archived));
        assert_eq!(dto.effective_i64("priority", dto.priority), 2);
        assert_eq!(dto.effective_i64("reminderTime", dto.reminder_time), 123456);
    }

    #[test]
    fn top_level_fields_are_used_without_os_params() {
        let dto: SyncNoteDto = serde_json::from_str(
            r#"{"title":"服务端便签","pinned":true,"priority":1}"#,
        )
        .expect("deserialize server note");

        assert!(dto.effective_bool("pinned", dto.pinned));
        assert!(!dto.effective_bool("archived", dto.archived));
        assert_eq!(dto.effective_i64("priority", dto.priority), 1);
    }

    #[test]
    fn push_keeps_source_and_source_id_top_level() {
        use std::collections::HashMap as Map;
        let payload = super::NotePushDto {
            id: 1,
            nas_id: 2,
            row_delete: 0,
            modify_time: 3,
            sync_time: 4,
            sync_result: 0,
            row_status: 1,
            create_time: 5,
            update_time: 6,
            client: 1,
            types: 1,
            title: "随手记".to_string(),
            content: "内容".to_string(),
            cat_id: 9001,
            source: "xiaomi".to_string(),
            source_id: "system-1".to_string(),
            pinned: true,
            os_params: Map::from([
                ("folder".to_string(), "工作".to_string()),
                ("color".to_string(), "0".to_string()),
                ("dateCreated".to_string(), "10".to_string()),
                ("dateModified".to_string(), "20".to_string()),
                ("reminderTime".to_string(), "0".to_string()),
                ("archived".to_string(), "false".to_string()),
                ("priority".to_string(), "1".to_string()),
            ]),
        };
        let value = serde_json::to_value(payload).expect("serialize push");
        assert_eq!(value["cat_id"], 9001);
        assert_eq!(value["pinned"], true);
        assert_eq!(value["source"], "xiaomi");
        assert_eq!(value["source_id"], "system-1");
        for key in [
            "folder",
            "color",
            "date_created",
            "date_modified",
            "reminder_time",
            "archived",
            "priority",
        ] {
            assert!(value.get(key).is_none(), "top-level {key} should be absent");
        }
        assert_eq!(value["os_params"]["folder"], "工作");
        assert!(value["os_params"].get("source").is_none());
        assert!(value["os_params"].get("resId").is_none());
    }

    #[test]
    fn pull_prefers_top_level_source_and_source_id() {
        let dto: SyncNoteDto = serde_json::from_str(
            r#"{
                "title":"便签",
                "source":"apple",
                "source_id":"system-42",
                "os_params":{"source":"MIUI Notes","sourceId":"legacy"}
            }"#,
        )
        .expect("deserialize note");
        assert_eq!(dto.effective_top_text(dto.source.as_deref(), "source"), "apple");
        assert_eq!(
            dto.effective_top_text(dto.source_id.as_deref(), "sourceId"),
            "system-42"
        );

        let legacy: SyncNoteDto = serde_json::from_str(
            r#"{"title":"旧便签","resId":"7","os_params":{"source":"xiaomi"}}"#,
        )
        .expect("deserialize legacy note");
        assert_eq!(
            legacy.effective_top_text(legacy.source.as_deref(), "source"),
            "xiaomi"
        );
        assert_eq!(
            legacy.effective_top_text(legacy.source_id.as_deref(), "sourceId"),
            "7"
        );
    }
}
