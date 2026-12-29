use super::{
    api_url, build_authorization, file_url, get_json_value, get_query, log_request, post_json,
    post_json_ok, put_json_ok, response_ok, PageResult, Space, TOKEN_NAME,
};
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 远端文件或目录。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FileEntry {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    /// 10 = 目录，20 = 文件，见服务端 ScmFileTypeEnum。
    #[serde(rename = "type", deserialize_with = "super::de::i64_or_string")]
    pub file_type: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub kind: i64,
    #[serde(alias = "dir_id", deserialize_with = "super::de::text")]
    pub dir_id: String,
    pub icon: String,
    pub name: String,
    /// 服务端下发的展示标签，当前数据中与 name 一致。
    #[serde(deserialize_with = "super::de::text")]
    pub label: String,
    pub path: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub size: i64,
    pub hash: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub ver: i64,
    /// 修改时间（毫秒时间戳），与 update_time 分别对应服务端的 modify_time / update_time。
    #[serde(alias = "modify_time", deserialize_with = "super::de::i64_or_string")]
    pub modify_time: i64,
    #[serde(alias = "modify_times")]
    pub modify_times: String,
    #[serde(alias = "update_time", deserialize_with = "super::de::i64_or_string")]
    pub update_time: i64,
    #[serde(alias = "update_times")]
    pub update_times: String,
    /// 创建时间：原生文档列表副标题展示该字段，服务端未返回时为 0。
    #[serde(alias = "create_time", deserialize_with = "super::de::i64_or_string")]
    pub create_time: i64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SecretStatus {
    #[serde(alias = "has_passcode")]
    pub has_passcode: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SecretAuth {
    pub token: String,
    #[serde(alias = "expire_in", deserialize_with = "super::de::i64_or_string")]
    pub expire_in: i64,
}

#[derive(Debug, Serialize)]
struct SecretPass {
    passcode: String,
}

/// 分页浏览远端目录。
pub async fn list_files(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    dir_id: &str,
    page: u32,
    limit: u32,
    secret: &str,
    key: &str,
) -> AppResult<PageResult<FileEntry>> {
    let url = api_url(&info.host, space.pages_url());

    let mut query = vec![
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];

    if !matches!(space, Space::Trash) {
        let dir_id = dir_id.trim();
        query.push(("opt", "1".to_string()));
        query.push((
            "dir_id",
            if dir_id.is_empty() { "0" } else { dir_id }.to_string(),
        ));
    }
    if matches!(space, Space::Secret) {
        query.push(("secret", secret.to_string()));
    }

    let key = key.trim();
    if !key.is_empty() {
        query.push(("key", key.to_string()));
    }

    get_query(http, &url, &query, info).await
}

/// 按文件类型分页浏览文档库（对应服务端 opt=2），用于文本/图片/音频/视频等分类入口。
/// Android 端 NasSearchFileRequest.OPT_BY_KIND 即该模式；kind 为 FileKind 常量（30 文本、41 图、42 音、43 视、50 办公、60 归档）。
pub async fn list_doc_files(
    http: &reqwest::Client,
    info: &TerminalInfo,
    kind: i64,
    dir_id: &str,
    page: u32,
    limit: u32,
    key: &str,
) -> AppResult<PageResult<FileEntry>> {
    let url = api_url(&info.host, "/NasResFile/Pages");
    let dir_id = dir_id.trim();
    let mut query = vec![
        ("opt", "2".to_string()),
        ("kind", kind.to_string()),
        ("dir_id", if dir_id.is_empty() { "0" } else { dir_id }.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];

    let key = key.trim();
    if !key.is_empty() {
        query.push(("key", key.to_string()));
    }

    get_query(http, &url, &query, info).await
}

/// 服务端统一文件路径。空间 Service（NasResPublic / NasResDevices / NasResSecret / NasResTrash）
/// 已不再继承 `NasResFileService`，仅保留 Pages 等查询动作；
/// 新建 / 更名 / 移动 / 删除统一收口到 `/Api/NasResFile`，旧 `/Api/NasRes{Space}` 写动作已失效。
const FILE_PATH: &str = "/NasResFile";

/// 新建目录，服务端只允许创建目录；`label` 是服务端 DTO 的必填字段。
/// 动态 WebApi 会把 `Add` 前缀当作 POST 动词，动作名为空，实际路由为 `POST /Api/NasResFile`。
pub async fn create_folder(
    http: &reqwest::Client,
    info: &TerminalInfo,
    dir_id: i64,
    name: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, FILE_PATH);
    let body = serde_json::json!({ "dir_id": dir_id, "name": name, "label": name });

    post_json_ok(http, &url, &body, info).await
}

/// 重命名：先读取完整 DTO，替换名称后整体回写，避免服务端覆盖其他字段。
pub async fn rename_item(
    http: &reqwest::Client,
    info: &TerminalInfo,
    id: &str,
    name: &str,
) -> AppResult<()> {
    let edit_url = api_url(&info.host, &format!("{FILE_PATH}/Edit/{id}"));
    let mut model = get_json_value(http, &edit_url, info).await?;

    let object = model
        .as_object_mut()
        .ok_or_else(|| AppError::Api("服务端返回的文件信息格式异常".to_string()))?;
    object.insert(
        "name".to_string(),
        serde_json::Value::String(name.to_string()),
    );

    // Update 同样被识别为 PUT 动词，动作名为空，路由为 `PUT /Api/NasResFile`。
    let url = api_url(&info.host, FILE_PATH);
    put_json_ok(http, &url, &model, info).await
}

/// 批量删除（软删除，移入回收站）。
///
/// 服务端 `NasResFileService.DeleteAsync` 只按 user_id + ids 过滤，不按空间分路由。
pub async fn delete_items(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[String],
) -> AppResult<()> {
    let url = api_url(&info.host, FILE_PATH);
    log_request("DELETE", &url, Some(info), &format!("ids={}", ids.join(",")));
    let response = http
        .delete(url)
        .header(TOKEN_NAME, build_authorization(info))
        .query(&[("ids", ids.join(","))])
        .send()
        .await
        .map_err(AppError::from_reqwest)?;

    response_ok(response).await
}

/// 文件下载地址；服务端流式返回并支持 Range 下载。
pub fn download_url(info: &TerminalInfo, id: &str) -> String {
    file_url(info, &format!("/NasFile/Df/{id}"))
}

/// 文件预览地址；服务端流式返回并支持 Range，可直接用于图片/音视频播放。
pub fn preview_url(info: &TerminalInfo, id: &str) -> String {
    file_url(info, &format!("/NasFile/Vf/{id}"))
}

/// 查询私密空间口令状态。
pub async fn secret_status(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<SecretStatus> {
    let url = api_url(&info.host, "/NasResSecret/Status");
    let data = get_json_value(http, &url, info).await?;

    serde_json::from_value(data).map_err(|e| AppError::Http(format!("响应解析失败: {e}")))
}

/// 校验或设置私密空间口令。
pub async fn secret_unlock(
    http: &reqwest::Client,
    info: &TerminalInfo,
    passcode: &str,
    setup: bool,
) -> AppResult<SecretAuth> {
    let path = if setup {
        "/NasResSecret/Set"
    } else {
        "/NasResSecret/Verify"
    };
    let url = api_url(&info.host, path);
    let body = SecretPass {
        passcode: passcode.to_string(),
    };

    post_json(http, &url, &body, Some(info)).await
}

/// 从回收站恢复。
pub async fn trash_restore(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[i64],
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResTrash/Restore");
    post_json_ok(http, &url, &serde_json::json!({ "ids": ids }), info).await
}

/// 清空回收站（ids 为空表示全部）。
pub async fn trash_clear(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[i64],
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasResTrash/Clear");
    post_json_ok(http, &url, &serde_json::json!({ "ids": ids }), info).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 新建 / 更名 / 删除均走统一接口而非按空间路由，避免空间 Service 不再继承 NasResFileService 后 404。
    #[test]
    fn file_write_uses_unified_path_without_space() {
        assert_eq!(FILE_PATH, "/NasResFile");
        assert_eq!(
            api_url("nas.example.com", FILE_PATH),
            "http://nas.example.com/Api/NasResFile"
        );
    }

    #[test]
    fn file_entry_parses_label_and_modify_time() {
        let raw = r#"{
            "type":20,"kind":30,"dir_id":"2051993573133520896",
            "name":"Nas.Net简介.txt","label":"Nas.Net简介.txt",
            "path":"/Public/Documents/Nas.Net简介.txt","size":"128",
            "modify_time":"1798041466612","modify_times":"2026-12-23 23:57:46",
            "update_time":"1798041466613","create_time":"1798041466613",
            "id":"2135766826037153792"
        }"#;
        let entry: FileEntry = serde_json::from_str(raw).unwrap();
        assert_eq!(entry.label, "Nas.Net简介.txt");
        assert_eq!(entry.modify_time, 1798041466612);
        assert_eq!(entry.modify_times, "2026-12-23 23:57:46");
        assert_eq!(entry.update_time, 1798041466613);

        // 旧服务端未返回这些字段时按默认值兼容。
        let legacy: FileEntry = serde_json::from_str(r#"{"name":"旧文件","id":"1"}"#).unwrap();
        assert_eq!(legacy.label, "");
        assert_eq!(legacy.modify_time, 0);
        assert_eq!(legacy.modify_times, "");
    }
}
