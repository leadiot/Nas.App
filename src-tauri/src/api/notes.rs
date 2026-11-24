use super::{api_url, get_query, post_json, AppResult, PageResult};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 服务端 Push 返回的同步结果，见 NasSyncResultEnum。
pub mod note_result {
    pub const NONE: i32 = 0;
    pub const ACCEPTED: i32 = 1;
    pub const REJECTED: i32 = 2;
    pub const NOT_FOUND: i32 = 3;
}

/// 上传便签使用的请求体，字段名与服务端 SyncAppNotesDto 保持一致（snake_case）。
#[derive(Debug, Serialize)]
pub struct NotePushDto {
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
    pub folder: String,
    pub source: String,
    pub color: i32,
    pub date_created: i64,
    pub date_modified: i64,
    pub reminder_time: i64,
    pub pinned: bool,
    pub archived: bool,
    pub priority: i32,
    pub res_id: String,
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
    #[serde(alias = "resId")]
    pub res_id: Option<String>,
    #[serde(alias = "osParams")]
    pub os_params: serde_json::Value,
}

/// 增量拉取便签：GET /NasSyncNotes/Pull。
pub async fn note_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncNoteDto>> {
    let url = api_url(&info.host, "/NasSyncNotes/Pull");
    let query = vec![
        ("time", time.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];

    get_query(http, &url, &query, info).await
}

/// 上传单条便签：POST /NasSyncNotes/Push。
pub async fn note_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    note: &NotePushDto,
) -> AppResult<SyncNoteDto> {
    let url = api_url(&info.host, "/NasSyncNotes/Push");
    post_json(http, &url, note, Some(info)).await
}
