//! 文件级 TAG 与备注说明强类型服务端契约。
//! 作用于远端文件（res_id），覆盖所有文件类型；服务端 T0 接口未就绪时能力探测返回关闭。

use super::{api_url, delete_ok, get_query, post_json_ok, put_json_ok, PageResult};
use crate::error::AppResult;
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 标签字典条目（nas_res_tag）。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResTag {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    #[serde(alias = "name")]
    pub namec: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub qty: i64,
}

/// 文件 ↔ 标签关联条目（nas_res_file_tag）。
/// 序列化到前端保持 snake_case（与服务端、前端 `ref.tag_id` 一致）；
/// 反序列化同时兼容服务端 snake_case 与 camelCase。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct FileTagRef {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    #[serde(alias = "resId", deserialize_with = "super::de::text")]
    pub res_id: String,
    #[serde(alias = "tagId", deserialize_with = "super::de::text")]
    pub tag_id: String,
    #[serde(alias = "name")]
    pub namec: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub source: i64,
}

/// 文件备注（nas_res_file_meta）。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FileRemark {
    #[serde(alias = "res_id", deserialize_with = "super::de::text")]
    pub res_id: String,
    pub remark: String,
    #[serde(alias = "update_time", deserialize_with = "super::de::i64_or_string")]
    pub update_time: i64,
}

/// 按标签查文件时的文件条目。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TaggedFile {
    #[serde(alias = "res_id", deserialize_with = "super::de::text")]
    pub id: String,
    pub path: String,
    pub name: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub size: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub kind: i64,
}

/// 服务端元数据能力开关。T0 接口未就绪时前端隐藏入口，避免线上报错。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FileMetaCapabilities {
    pub tags: bool,
    pub remark: bool,
}

/// 网络请求体默认 snake_case，不使用 camelCase 转换。
#[derive(Debug, Serialize)]
struct TagName {
    namec: String,
}

#[derive(Debug, Serialize)]
struct TagRename {
    id: String,
    namec: String,
}

/// 服务端 DTO 为 snake_case，请求体不使用 camelCase 转换。
#[derive(Debug, Serialize)]
struct FileTagBody {
    res_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    tag_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    namec: Option<String>,
}

#[derive(Debug, Serialize)]
struct FileRemarkBody {
    res_id: String,
    remark: String,
}

/// 信封 data 可能是数组，也可能是 `{ items / records / rows }`。
fn parse_list<T: serde::de::DeserializeOwned>(value: serde_json::Value) -> Vec<T> {
    let arr = match value {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Object(map) => {
            for key in ["items", "records", "list", "rows", "data"] {
                if let Some(serde_json::Value::Array(items)) = map.get(key) {
                    return items
                        .iter()
                        .filter_map(|item| serde_json::from_value(item.clone()).ok())
                        .collect();
                }
            }
            return Vec::new();
        }
        _ => return Vec::new(),
    };
    arr.into_iter()
        .filter_map(|item| serde_json::from_value(item).ok())
        .collect()
}

/// 判断路由是否存在：只要返回 JSON（哪怕是业务参数错误），即认为 T0 端点已就绪。
async fn endpoint_ready(http: &reqwest::Client, url: &str, info: &TerminalInfo) -> bool {
    match http
        .get(url)
        .header(super::TOKEN_NAME, super::build_authorization(info))
        .send()
        .await
    {
        Ok(resp) => {
            let status = resp.status();
            let json = resp
                .headers()
                .get(reqwest::header::CONTENT_TYPE)
                .and_then(|value| value.to_str().ok())
                .map(|value| value.contains("json"))
                .unwrap_or(false);
            status != reqwest::StatusCode::NOT_FOUND
                && status != reqwest::StatusCode::METHOD_NOT_ALLOWED
                && json
        }
        Err(_) => false,
    }
}

/// 探测服务端 T0 元数据接口是否就绪（一次启动探测一次）。
pub async fn file_meta_capabilities(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> FileMetaCapabilities {
    let tag_url = api_url(&info.host, "/NasResFileTag/List");
    let remark_url = api_url(&info.host, "/NasResFileMeta");
    FileMetaCapabilities {
        tags: endpoint_ready(http, &tag_url, info).await,
        remark: endpoint_ready(http, &remark_url, info).await,
    }
}

/// 标签字典列表：优先 `/List`，回退 `/Pages`。
pub async fn file_tag_dict(
    http: &reqwest::Client,
    info: &TerminalInfo,
    key: &str,
) -> AppResult<Vec<ResTag>> {
    let list_url = api_url(&info.host, "/NasResTag/List");
    let mut query = Vec::new();
    let key = key.trim();
    if !key.is_empty() {
        query.push(("key", key.to_string()));
    }
    if let Ok(value) = get_query::<serde_json::Value>(http, &list_url, &query, info).await {
        let tags = parse_list::<ResTag>(value);
        if !tags.is_empty() || key.is_empty() {
            return Ok(tags);
        }
    }

    let pages_url = api_url(&info.host, "/NasResTag/Pages");
    let mut query = vec![
        ("page", "1".to_string()),
        ("limit", "200".to_string()),
    ];
    if !key.is_empty() {
        query.push(("key", key.to_string()));
    }
    let page: PageResult<ResTag> = get_query(http, &pages_url, &query, info).await?;
    Ok(page.items)
}

/// 新建标签字典（字典名全局唯一）。
pub async fn file_tag_create(
    http: &reqwest::Client,
    info: &TerminalInfo,
    namec: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResTag");
    post_json_ok(http, &url, &TagName { namec: namec.to_string() }, info).await
}

/// 标签字典更名。
pub async fn file_tag_rename(
    http: &reqwest::Client,
    info: &TerminalInfo,
    id: &str,
    namec: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResTag");
    put_json_ok(
        http,
        &url,
        &TagRename {
            id: id.to_string(),
            namec: namec.to_string(),
        },
        info,
    )
    .await
}

/// 删除标签字典（服务端应同步清理关联行）。
pub async fn file_tag_delete(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[String],
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResTag");
    delete_ok(http, &url, &[("ids", ids.join(","))], info).await
}

/// 查询单个文件的标签。
pub async fn file_tag_list(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: &str,
) -> AppResult<Vec<FileTagRef>> {
    let url = api_url(&info.host, "/NasResFileTag/List");
    let value: serde_json::Value =
        get_query(http, &url, &[("res_id", res_id.to_string())], info).await?;
    Ok(parse_list::<FileTagRef>(value))
}

/// 按标签查文件（相册传 `kind = 41`）。
pub async fn file_tagged_files(
    http: &reqwest::Client,
    info: &TerminalInfo,
    tag_id: &str,
    kind: Option<i64>,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<TaggedFile>> {
    let url = api_url(&info.host, "/NasResFileTag/Files");
    let mut query = vec![
        ("tag_id", tag_id.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];
    if let Some(kind) = kind {
        query.push(("kind", kind.to_string()));
    }
    get_query(http, &url, &query, info).await
}

/// 给文件打已有标签（按 tagId）。
pub async fn file_tag_add(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: &str,
    tag_id: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResFileTag");
    post_json_ok(
        http,
        &url,
        &FileTagBody {
            res_id: res_id.to_string(),
            tag_id: Some(tag_id.to_string()),
            namec: None,
        },
        info,
    )
    .await
}

/// 给文件打标签并按需新建字典（按 namec）。
pub async fn file_tag_add_by_name(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: &str,
    namec: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResFileTag");
    post_json_ok(
        http,
        &url,
        &FileTagBody {
            res_id: res_id.to_string(),
            tag_id: None,
            namec: Some(namec.to_string()),
        },
        info,
    )
    .await
}

/// 移除文件标签关联（只解除关联，不删原文件、不删字典标签）。ids 为关联记录 id。
pub async fn file_tag_remove(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[String],
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResFileTag");
    delete_ok(http, &url, &[("ids", ids.join(","))], info).await
}

/// 查询文件备注；无记录时返回空备注。
pub async fn file_remark_get(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: &str,
) -> AppResult<FileRemark> {
    let url = api_url(&info.host, "/NasResFileMeta");
    let value: Option<FileRemark> =
        get_query(http, &url, &[("res_id", res_id.to_string())], info).await?;
    Ok(value.unwrap_or(FileRemark {
        res_id: res_id.to_string(),
        ..Default::default()
    }))
}

/// 保存文件备注；空串表示清空。
pub async fn file_remark_set(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: &str,
    remark: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResFileMeta");
    put_json_ok(
        http,
        &url,
        &FileRemarkBody {
            res_id: res_id.to_string(),
            remark: remark.to_string(),
        },
        info,
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tag_dict_and_refs() {
        let tags: Vec<ResTag> = parse_list(serde_json::json!([
            {"id": "1", "namec": "旅行", "qty": "12"},
            {"id": 2, "name": "工作", "qty": 3}
        ]));
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].id, "1");
        assert_eq!(tags[0].qty, 12);
        assert_eq!(tags[1].namec, "工作");

        let refs: Vec<FileTagRef> = parse_list(serde_json::json!({
            "items": [
                {"id": "9", "res_id": "21369", "tag_id": "1", "namec": "旅行", "source": 1},
                {"id": "10", "resId": "21369", "tagId": "2", "namec": "工作", "source": 1}
            ]
        }));
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].res_id, "21369");
        assert_eq!(refs[0].tag_id, "1");
        assert_eq!(refs[0].source, 1);
        assert_eq!(refs[1].tag_id, "2");
    }

    #[test]
    fn serializes_tag_refs_in_snake_case_for_js() {
        let refs = vec![
            FileTagRef {
                id: "9".into(),
                res_id: "21369".into(),
                tag_id: "1".into(),
                namec: "旅行".into(),
                source: 1,
            },
            FileTagRef {
                id: "10".into(),
                res_id: "21369".into(),
                tag_id: "2".into(),
                namec: "工作".into(),
                source: 1,
            },
        ];
        let json = serde_json::to_value(&refs).unwrap();
        let arr = json.as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["tag_id"], "1");
        assert_eq!(arr[0]["res_id"], "21369");
        assert_eq!(arr[1]["tag_id"], "2");
        assert!(arr[0].get("tagId").is_none());
    }

    #[test]
    fn parses_remark_and_empty() {
        let remark: FileRemark =
            serde_json::from_str(r#"{"res_id":"123","remark":"测试备注","update_time":"1700000000000"}"#)
                .unwrap();
        assert_eq!(remark.res_id, "123");
        assert_eq!(remark.remark, "测试备注");
        assert_eq!(remark.update_time, 1700000000000);
    }

    #[test]
    fn tag_body_supports_id_or_name() {
        let by_id = FileTagBody {
            res_id: "1".into(),
            tag_id: Some("2".into()),
            namec: None,
        };
        let json = serde_json::to_value(&by_id).unwrap();
        assert_eq!(json["res_id"], "1");
        assert_eq!(json["tag_id"], "2");
        assert!(json.get("namec").is_none());

        let by_name = FileTagBody {
            res_id: "1".into(),
            tag_id: None,
            namec: Some("新标签".into()),
        };
        let json = serde_json::to_value(&by_name).unwrap();
        assert_eq!(json["namec"], "新标签");
        assert!(json.get("tag_id").is_none());
    }
}
