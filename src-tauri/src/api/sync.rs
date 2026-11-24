use super::{api_url, get_json_value, post_json, AppError, AppResult, PageResult};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 目录/文档/日志的通用条目，兼容雪花编号的字符串序列化。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncEntry {
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub id: i64,
    #[serde(alias = "folder_id", deserialize_with = "super::de::i64_or_string")]
    pub folder_id: i64,
    #[serde(alias = "dir_id", deserialize_with = "super::de::i64_or_string")]
    pub dir_id: i64,
    #[serde(alias = "res_id", deserialize_with = "super::de::i64_or_string")]
    pub res_id: i64,
    #[serde(alias = "nas_id", deserialize_with = "super::de::i64_or_string")]
    pub nas_id: i64,
    pub name: String,
    pub path: String,
    pub hash: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub size: i64,
    #[serde(alias = "modify_time", deserialize_with = "super::de::i64_or_string")]
    pub modify_time: i64,
    #[serde(rename = "type", deserialize_with = "super::de::i64_or_string")]
    pub file_type: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub kind: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub opt: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub dir: i64,
    pub src: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub ver: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub handle: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub result: i64,
}

/// 最新日志编号。
pub async fn sync_latest_log_id(
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder_id: i64,
) -> AppResult<i64> {
    let url = api_url(&info.host, &format!("/NasFolder/LatestLogId/{folder_id}"));
    let value: serde_json::Value = get_json_value(http, &url, info).await?;

    Ok(match value {
        serde_json::Value::Number(number) => number.as_i64().unwrap_or(0),
        serde_json::Value::String(text) => text.parse().unwrap_or(0),
        _ => 0,
    })
}

/// 同步列表查询统一走 GET 查询参数。
async fn sync_pages(
    http: &reqwest::Client,
    info: &TerminalInfo,
    path: &str,
) -> AppResult<PageResult<SyncEntry>> {
    let url = api_url(&info.host, path);
    let value = get_json_value(http, &url, info).await?;
    serde_json::from_value(value)
        .map_err(|e| AppError::Api(format!("同步列表解析失败: {e}")))
}

/// 增量日志分页。
pub async fn sync_logs(
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder_id: i64,
    log_id: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncEntry>> {
    sync_pages(
        http,
        info,
        &format!("/NasFolder/Log?folder_id={folder_id}&id={log_id}&page={page}&limit={limit}"),
    )
    .await
}

/// 远端目录分页。
pub async fn sync_remote_dirs(
    http: &reqwest::Client,
    info: &TerminalInfo,
    dir_id: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncEntry>> {
    sync_pages(
        http,
        info,
        &format!("/NasFolder/Dir?dir_id={dir_id}&page={page}&limit={limit}"),
    )
    .await
}

/// 远端文档分页。
pub async fn sync_remote_docs(
    http: &reqwest::Client,
    info: &TerminalInfo,
    dir_id: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncEntry>> {
    sync_pages(
        http,
        info,
        &format!("/NasFolder/Doc?dir_id={dir_id}&page={page}&limit={limit}"),
    )
    .await
}

fn result_id(value: serde_json::Value) -> i64 {
    match value {
        serde_json::Value::Number(number) => number.as_i64().unwrap_or(0),
        serde_json::Value::String(text) => text.parse().unwrap_or(0),
        serde_json::Value::Object(object) => object
            .get("id")
            .or_else(|| object.get("Id"))
            .map(|item| match item {
                serde_json::Value::Number(number) => number.as_i64().unwrap_or(0),
                serde_json::Value::String(text) => text.parse().unwrap_or(0),
                _ => 0,
            })
            .unwrap_or(0),
        _ => 0,
    }
}

/// 解析同步结果：成功标记、消息与远端编号。
fn sync_result(value: serde_json::Value) -> (bool, String, i64) {
    let success = value
        .get("success")
        .and_then(|item| item.as_bool())
        .unwrap_or(true);
    let message = value
        .get("message")
        .and_then(|item| item.as_str())
        .unwrap_or_default()
        .to_string();
    let id = result_id(value);

    (success, message, id)
}

/// 文件级同步（创建/修改/删除/重命名/移动/复制），返回远端编号。
pub async fn sync_by_file(
    http: &reqwest::Client,
    info: &TerminalInfo,
    body: &serde_json::Value,
) -> AppResult<i64> {
    let url = api_url(&info.host, "/NasFolder/File");
    let value: serde_json::Value = post_json(http, &url, body, Some(info)).await?;
    let (success, message, id) = sync_result(value);
    if !success {
        let message = if message.is_empty() {
            "同步失败".to_string()
        } else {
            message
        };
        return Err(AppError::Api(message));
    }

    Ok(id)
}

/// 摘要级同步，未命中相同摘要时返回 0。
pub async fn sync_by_hash(
    http: &reqwest::Client,
    info: &TerminalInfo,
    body: &serde_json::Value,
) -> AppResult<i64> {
    let url = api_url(&info.host, "/NasFolder/Hash");
    let value: serde_json::Value = post_json(http, &url, body, Some(info)).await?;
    let (success, _, id) = sync_result(value);

    Ok(if success { id } else { 0 })
}
