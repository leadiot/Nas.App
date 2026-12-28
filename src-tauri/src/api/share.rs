use super::{api_url, get_query, post_json, post_json_ok, PageResult};
use crate::error::AppResult;
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 创建分享结果；url 由服务端按 ShareBaseUrl 生成，客户端不自行拼接。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShareCreateResult {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    pub token: String,
    pub url: String,
}

/// 我的分享列表项。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ShareEntry {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    #[serde(alias = "res_id", deserialize_with = "super::de::text")]
    pub res_id: String,
    #[serde(alias = "file_name")]
    pub file_name: String,
    pub note: String,
    pub url: String,
    #[serde(alias = "max_uses", deserialize_with = "super::de::i64_or_string")]
    pub max_uses: i64,
    #[serde(alias = "visit_count", deserialize_with = "super::de::i64_or_string")]
    pub visit_count: i64,
    #[serde(alias = "download_count", deserialize_with = "super::de::i64_or_string")]
    pub download_count: i64,
    #[serde(alias = "expire_time", deserialize_with = "super::de::i64_or_string")]
    pub expire_time: i64,
    #[serde(alias = "create_time", deserialize_with = "super::de::i64_or_string")]
    pub create_time: i64,
    #[serde(alias = "row_status", deserialize_with = "super::de::i64_or_string")]
    pub row_status: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub state: i64,
}

/// 服务端 NasAppShareDto 为 snake_case，请求体不使用 camelCase 转换。
#[derive(Debug, Serialize)]
struct ShareCreateBody {
    res_id: i64,
    max_uses: i64,
    expire_time: i64,
    note: String,
}

/// 网络请求体默认 snake_case，不使用 camelCase 转换。
#[derive(Debug, Serialize)]
struct ShareRevokeBody {
    ids: Vec<i64>,
}

/// 创建分享：POST /Api/NasAppShare（AddAsync 约定路由省略动作段）
pub async fn share_create(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
    max_uses: i64,
    expire_time: i64,
    note: String,
) -> AppResult<ShareCreateResult> {
    let url = api_url(&info.host, "/NasAppShare");
    let body = ShareCreateBody {
        res_id,
        max_uses,
        expire_time,
        note,
    };
    post_json(http, &url, &body, Some(info)).await
}

/// 我的分享分页：GET /Api/NasAppShare/Pages
pub async fn share_list(
    http: &reqwest::Client,
    info: &TerminalInfo,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<ShareEntry>> {
    let url = api_url(&info.host, "/NasAppShare/Pages");
    let query = vec![
        ("page", page.max(1).to_string()),
        ("limit", limit.clamp(1, 100).to_string()),
    ];
    get_query(http, &url, &query, info).await
}

/// 撤销分享：POST /Api/NasAppShare/Revoke
pub async fn share_revoke(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: Vec<i64>,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasAppShare/Revoke");
    let body = ShareRevokeBody { ids };
    post_json_ok(http, &url, &body, info).await
}
