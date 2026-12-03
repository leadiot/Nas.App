use super::{api_url, get_query, post_json, AppResult, PageResult};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 服务端 Push 返回的同步结果，见 NasSyncResultEnum。
pub mod gtd_result {
    pub const NONE: i32 = 0;
    pub const ACCEPTED: i32 = 1;
    pub const REJECTED: i32 = 2;
    pub const NOT_FOUND: i32 = 3;
}

/// 上传待办头档使用的请求体，字段名与服务端 SyncAppGtdDto 保持一致（snake_case）。
#[derive(Debug, Serialize)]
pub struct GtdPushDto {
    /// 服务端用 id 判断新建/更新，因此填本地 nas_id。
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    pub cat_id: i64,
    pub title: String,
    pub remark: Option<String>,
    pub criticality: i32,
    pub priority: i32,
    pub remind: i32,
    pub cron: Option<String>,
    pub notice: i32,
    pub last_time: i64,
    pub next_time: i64,
    pub handle: i32,
    pub source: Option<String>,
}

/// 服务端返回的待办头档，同时兼容 snake_case 与 camelCase 命名。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncGtdDto {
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
    #[serde(alias = "catId", deserialize_with = "super::de::i64_or_string")]
    pub cat_id: i64,
    pub title: String,
    pub remark: Option<String>,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub criticality: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub priority: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub remind: i64,
    pub cron: Option<String>,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub notice: i64,
    #[serde(alias = "lastTime", deserialize_with = "super::de::i64_or_string")]
    pub last_time: i64,
    #[serde(alias = "nextTime", deserialize_with = "super::de::i64_or_string")]
    pub next_time: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub handle: i64,
}

/// 增量拉取待办：GET /NasSyncGtd/Pull。
pub async fn gtd_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncGtdDto>> {
    let url = api_url(&info.host, "/NasSyncGtd/Pull");
    let query = vec![
        ("time", time.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];

    get_query(http, &url, &query, info).await
}

/// 上传单条待办头档：POST /NasSyncGtd/Push。
pub async fn gtd_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    gtd: &GtdPushDto,
) -> AppResult<SyncGtdDto> {
    let url = api_url(&info.host, "/NasSyncGtd/Push");
    post_json(http, &url, gtd, Some(info)).await
}
