use super::{
    api_url, build_authorization, file_url, get_json_value, get_query, log_request, post_json,
    post_json_ok, put_json_ok, response_ok, PageResult, Space, API_STATE_INVALID_PARAM, TOKEN_NAME,
};
use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 服务端 ScmFileTypeEnum.Dir。
pub const FILE_TYPE_DIR: i64 = 10;
macro_rules! upload_url {
    ($suffix:literal) => {
        concat!("/NasResUpload/Upload/", $suffix)
    };
}
macro_rules! secret_url {
    ($suffix:literal) => {
        concat!("/NasResSecretFile/", $suffix)
    };
}
const UPLOAD_PREPARE_URL: &str = upload_url!("Prepare");
const UPLOAD_CHECK_URL: &str = upload_url!("Check");
const UPLOAD_CHUNK_URL: &str = upload_url!("Chunk");
const UPLOAD_COMMIT_URL: &str = upload_url!("Commit");
const FOLDER_CREATE_URL: &str = "/NasResUpload/Folder/Create";
const ROOT_DIRS_URL: &str = "/NasResUpload/RootDirs";
const MOVE_CHECK_URL: &str = "/NasResFile/CheckMove";
const SECRET_MOVE_IN_URL: &str = secret_url!("MoveIn");
const SECRET_TICKET_URL: &str = secret_url!("Ticket");
const SECRET_FILE_ACTION_URL: &str = secret_url!("{action}/{id}?ticket={ticket}");

/// 远端文件或目录。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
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

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SecretTicketReply {
    pub tickets: std::collections::HashMap<String, String>,
    #[serde(alias = "expire_in", deserialize_with = "super::de::i64_or_string")]
    pub expire_in: i64,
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
    item_type: i64,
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
    // 服务端按类型过滤时 total / total_pages 只统计该类型，目录树可据此直接判定是否还有下一页
    if item_type > 0 {
        query.push(("type", item_type.to_string()));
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

/// 全空间通用新建目录（dir_id 为 "0" 时定位对应空间根：公共 / 私密可建，设备根只读）。
pub async fn create_folder(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    dir_id: &str,
    secret: &str,
    name: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, FOLDER_CREATE_URL);
    let body = serde_json::json!({
        "space": space.key(),
        "secret": secret,
        "dir_id": dir_id,
        "name": name,
    });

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
    object.insert(
        "label".to_string(),
        serde_json::Value::String(name.to_string()),
    );

    // Update 同样被识别为 PUT 动词，动作名为空，路由为 `PUT /Api/NasResFile`。
    let url = api_url(&info.host, FILE_PATH);
    put_json_ok(http, &url, &model, info).await
}

/// 各空间根目录编号（跨空间目标目录选择器定位根项）。
pub async fn root_dirs(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<std::collections::HashMap<String, String>> {
    let url = api_url(&info.host, ROOT_DIRS_URL);
    let value = get_json_value(http, &url, info).await?;
    super::de::string_map(value)
        .map_err(|_| AppError::Api(API_STATE_INVALID_PARAM.to_string()))
}

/// 设备 / 公共文件移入私密指定子目录（dir_id 为 "0" 时服务端自动定位 /Secret 根）。
pub async fn secret_move_in(
    http: &reqwest::Client,
    info: &TerminalInfo,
    secret: &str,
    ids: &[i64],
    dir_id: &str,
    overwrite: bool,
) -> AppResult<()> {
    let url = api_url(&info.host, SECRET_MOVE_IN_URL);
    let body = serde_json::json!({
        "secret": secret,
        "ids": ids,
        "dir_id": dir_id,
        "overwrite": overwrite,
    });
    post_json_ok(http, &url, &body, info).await
}

/// 移动前同名冲突预检，返回目标目录中同名条目名称列表。
pub async fn move_conflicts(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[i64],
    dir_id: &str,
    secret: &str,
) -> AppResult<Vec<String>> {
    let target = dir_id
        .trim()
        .parse::<i64>()
        .map_err(|_| AppError::Api(API_STATE_INVALID_PARAM.to_string()))?;
    let body = serde_json::json!({
        "files": ids,
        "path": target,
        "secret": secret,
    });
    let url = api_url(&info.host, MOVE_CHECK_URL);
    post_json(http, &url, &body, Some(info)).await
}

/// 通用目录间移动（目标或源涉及私密路径时服务端要求有效 secret）。
pub async fn move_items(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[i64],
    dir_id: &str,
    secret: &str,
    overwrite: bool,
) -> AppResult<()> {
    let target = dir_id
        .trim()
        .parse::<i64>()
        .map_err(|_| AppError::Api(API_STATE_INVALID_PARAM.to_string()))?;
    let body = serde_json::json!({
        "files": ids,
        "path": target,
        "overwrite": overwrite,
        "secret": secret,
    });
    let url = api_url(&info.host, FILE_PATH);
    post_json_ok(
        http,
        &format!("{url}/Move"),
        &body,
        info,
    )
    .await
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

/// 文件下载 / 图片预览地址；服务端流式返回并支持 Range。
/// 图片查看统一走 Df 端点，避免超大图片在 Vf 下查看失败。
pub fn download_url(info: &TerminalInfo, id: &str) -> String {
    file_url(info, &format!("/NasFile/Df/{id}"))
}

/// 私密文件读取地址（短票绑定 userId + fileId，只用一次往返内的有效期）。
pub fn secret_file_url(info: &TerminalInfo, id: &str, ticket: &str, view: bool) -> String {
    let action = if view { "Vf" } else { "Df" };
    let path = SECRET_FILE_ACTION_URL
        .replace("{action}", action)
        .replace("{id}", id)
        .replace("{ticket}", ticket);
    file_url(info, &path)
}

/// 批量签发私密文件短票。
pub async fn secret_ticket(
    http: &reqwest::Client,
    info: &TerminalInfo,
    secret: &str,
    ids: &[String],
) -> AppResult<SecretTicketReply> {
    let url = api_url(&info.host, SECRET_TICKET_URL);
    let body = serde_json::json!({ "secret": secret, "ids": ids });
    post_json(http, &url, &body, Some(info)).await
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SecretUploadPrepareReply {
    pub uploaded: Vec<String>,
    pub merged: bool,
    #[serde(alias = "chunkSize", deserialize_with = "super::de::i64_or_string")]
    pub chunk_size: i64,
    pub hash: String,
    pub exists: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SecretUploadCommitReply {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    pub name: String,
    pub path: String,
}

/// 通用上传 Prepare：校验目录、大小与磁盘空间，返回断点与服务端确认的分片大小。
pub async fn manual_upload_prepare(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    secret: &str,
    dir_id: &str,
    name: &str,
    size: u64,
    hash: &str,
    chunk_size: u64,
) -> AppResult<SecretUploadPrepareReply> {
    let url = api_url(&info.host, UPLOAD_PREPARE_URL);
    let body = serde_json::json!({
        "space": space.key(),
        "secret": secret,
        "dir_id": dir_id,
        "name": name,
        "size": size,
        "hash": hash,
        "chunk_size": chunk_size,
    });
    post_json(http, &url, &body, Some(info)).await
}

/// 查询已上传分片（按 space + userId + hash 隔离；Prepare 已返回断点，此接口备用）。
#[allow(dead_code)]
pub async fn manual_upload_check(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    secret: &str,
    hash: &str,
) -> AppResult<Vec<String>> {
    let url = api_url(&info.host, UPLOAD_CHECK_URL);
    let body = serde_json::json!({ "space": space.key(), "secret": secret, "hash": hash });
    let value: serde_json::Value = post_json(http, &url, &body, Some(info)).await?;
    Ok(value
        .get("uploaded")
        .and_then(|item| item.as_array())
        .map(|list| {
            list.iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default())
}

/// 上传单个分片；文件名补零保证字典序与数字序一致。
pub async fn manual_upload_chunk(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    secret: &str,
    hash: &str,
    index: u64,
    bytes: Vec<u8>,
) -> AppResult<()> {
    let name = format!("{index:06}.chunk");
    let part = reqwest::multipart::Part::bytes(bytes).file_name(name.clone());
    let form = reqwest::multipart::Form::new()
        .text("space", space.key().to_string())
        .text("secret", secret.to_string())
        .text("hash", hash.to_string())
        .text("file_name", name)
        .part("file", part);

    let url = api_url(&info.host, UPLOAD_CHUNK_URL);
    log_request("POST", &url, Some(info), &format!("hash={hash}&index={index}"));
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .multipart(form)
        .send()
        .await
        .map_err(AppError::from_reqwest)?;
    response_ok(response).await
}

/// 数字序合并分片并校验 SHA-256。
pub async fn manual_upload_merge(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    secret: &str,
    hash: &str,
    size: u64,
) -> AppResult<()> {
    let url = api_url(&info.host, &format!("{}{hash}", upload_url!("Merge/")));
    let body = serde_json::json!({ "space": space.key(), "secret": secret, "size": size });
    post_json_ok(http, &url, &body, info).await
}

/// 落盘并写入文件记录。
pub async fn manual_upload_commit(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    secret: &str,
    dir_id: &str,
    name: &str,
    hash: &str,
    size: u64,
    overwrite: bool,
) -> AppResult<SecretUploadCommitReply> {
    let url = api_url(&info.host, UPLOAD_COMMIT_URL);
    let body = serde_json::json!({
        "space": space.key(),
        "secret": secret,
        "dir_id": dir_id,
        "name": name,
        "hash": hash,
        "size": size,
        "overwrite": overwrite,
    });
    post_json(http, &url, &body, Some(info)).await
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

    /// 新建走全空间通用端点，更名 / 删除走统一接口而非按空间路由。
    #[test]
    fn file_write_uses_unified_path_without_space() {
        assert_eq!(FILE_PATH, "/NasResFile");
        assert_eq!(FOLDER_CREATE_URL, "/NasResUpload/Folder/Create");
        assert_eq!(ROOT_DIRS_URL, "/NasResUpload/RootDirs");
        assert_eq!(MOVE_CHECK_URL, "/NasResFile/CheckMove");
        assert_eq!(
            api_url("nas.example.com", FILE_PATH),
            "http://nas.example.com/Api/NasResFile"
        );
        assert_eq!(
            api_url("nas.example.com", FOLDER_CREATE_URL),
            "http://nas.example.com/Api/NasResUpload/Folder/Create"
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
