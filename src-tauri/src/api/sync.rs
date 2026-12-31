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

fn scalar_id(value: Option<&serde_json::Value>) -> i64 {
    match value {
        Some(serde_json::Value::Number(number)) => number.as_i64().unwrap_or(0),
        Some(serde_json::Value::String(text)) => text.parse().unwrap_or(0),
        _ => 0,
    }
}

/// 服务端不同接口的结果编号字段名不统一：`id` / `resId` / `nasId` / `resultId`，
/// 也可能包在 `data` 信封里。空结果返回 0，由调用方决定 0 是否合法。
fn result_id(value: serde_json::Value) -> i64 {
    match &value {
        serde_json::Value::Object(object) => {
            for key in ["id", "Id", "resId", "res_id", "nasId", "nas_id", "resultId"] {
                let id = scalar_id(object.get(key));
                if id > 0 {
                    return id;
                }
            }
            for key in ["data", "Data", "result", "Result"] {
                if let Some(serde_json::Value::Object(inner)) = object.get(key) {
                    for inner_key in ["id", "Id", "resId", "res_id", "nasId", "nas_id"] {
                        let id = scalar_id(inner.get(inner_key));
                        if id > 0 {
                            return id;
                        }
                    }
                }
                let id = scalar_id(object.get(key));
                if id > 0 {
                    return id;
                }
            }
            0
        }
        _ => scalar_id(Some(&value)),
    }
}

/// 解析同步结果：成功标记、状态键、兜底消息与远端编号。
fn sync_result(value: serde_json::Value) -> (bool, String, String, i64) {
    let success = match value.get("success") {
        Some(serde_json::Value::Bool(flag)) => *flag,
        Some(serde_json::Value::Number(number)) => number.as_i64().unwrap_or(1) != 0,
        Some(serde_json::Value::String(text)) => {
            text.eq_ignore_ascii_case("true") || text == "1"
        }
        // 字段缺失按成功处理，兼容旧服务端只返回裸编号响应。
        _ => true,
    };
    let message = value
        .get("message")
        .and_then(|item| item.as_str())
        .unwrap_or_default()
        .to_string();
    let state = value
        .get("state")
        .and_then(|item| item.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();
    let id = result_id(value);

    (success, state, message, id)
}

/// 同步失败统一转成结构化错误：带 state 时由前端按语种渲染，message 仅作兜底。
fn sync_failure(state: String, message: String) -> AppError {
    if state.is_empty() {
        let message = if message.is_empty() {
            "同步失败".to_string()
        } else {
            message
        };
        return AppError::Api(message);
    }

    AppError::ApiState { state, message }
}

/// 文件级同步（创建/修改/删除/重命名/移动/复制），返回远端编号。
pub async fn sync_by_file(
    http: &reqwest::Client,
    info: &TerminalInfo,
    body: &serde_json::Value,
) -> AppResult<i64> {
    let url = api_url(&info.host, "/NasFolder/File");
    let value: serde_json::Value = post_json(http, &url, body, Some(info)).await?;
    let (success, state, message, id) = sync_result(value);
    if !success {
        return Err(sync_failure(state, message));
    }

    // 新建/修改必须拿到资源编号，否则本地 nas_id 会一直是 0，下一轮又被当新文件上传。
    // 删除操作服务端按约定可能只回 success，不回编号，不在此列。
    let opt = scalar_id(body.get("opt"));
    let sent_id = scalar_id(body.get("id"));
    if id <= 0
        && sent_id <= 0
        && opt != i64::from(crate::sync::model::opt::DELETE)
    {
        return Err(AppError::Api("服务端未返回资源编号".to_string()));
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
    let (success, _, _, id) = sync_result(value);

    Ok(if success { id } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::{result_id, scalar_id, sync_failure, sync_result};
    use crate::error::AppError;

    #[test]
    fn result_id_accepts_server_variants() {
        assert_eq!(result_id(serde_json::json!(123)), 123);
        assert_eq!(result_id(serde_json::json!("456")), 456);
        assert_eq!(result_id(serde_json::json!({"resId": 789})), 789);
        assert_eq!(result_id(serde_json::json!({"data": {"nasId": "42"}})), 42);
        assert_eq!(result_id(serde_json::json!({"success": true})), 0);
        assert_eq!(scalar_id(Some(&serde_json::json!("12"))), 12);
    }

    #[test]
    fn sync_result_defaults_to_success_and_reads_message() {
        let (success, state, message, id) = sync_result(serde_json::json!({"resId": 77}));
        assert!(success);
        assert_eq!(state, "");
        assert_eq!(message, "");
        assert_eq!(id, 77);

        let (success, _, _, _) =
            sync_result(serde_json::json!({"success": false, "message": "拒绝"}));
        assert!(!success);
    }

    #[test]
    fn sync_result_reads_state_for_localization() {
        let (success, state, message, _) = sync_result(serde_json::json!({
            "success": false,
            "state": "api.state.sync.upload_doc_missing",
            "message": "上传文档不存在！"
        }));
        assert!(!success);
        assert_eq!(state, "api.state.sync.upload_doc_missing");
        assert_eq!(message, "上传文档不存在！");
    }

    #[test]
    fn sync_failure_prefers_state_and_falls_back_to_message() {
        let error = sync_failure(
            "api.state.sync.unknown_file_type".to_string(),
            "未知的文件类型：3".to_string(),
        );
        assert_eq!(error.code(), "api");
        assert_eq!(error.state(), Some("api.state.sync.unknown_file_type"));
        assert_eq!(error.to_string(), "接口错误: 未知的文件类型：3");

        let error = sync_failure("api.state.sync.unsupported_opt".to_string(), String::new());
        assert_eq!(error.state(), Some("api.state.sync.unsupported_opt"));
        assert_eq!(error.to_string(), "接口错误: api.state.sync.unsupported_opt");

        let error = sync_failure(String::new(), String::new());
        assert!(matches!(error, AppError::Api(_)));
        assert_eq!(error.state(), None);
        assert_eq!(error.to_string(), "接口错误: 同步失败");
    }
}
