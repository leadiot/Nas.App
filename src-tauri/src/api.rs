use crate::error::{AppError, AppResult};
use crate::platform;
use crate::session::TerminalInfo;
use crate::sync::logger;
use base64::Engine;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

pub const TOKEN_NAME: &str = "Authorization";
/// 服务端统一响应中的成功状态码。
pub const CODE_OK: i32 = 200;

/// 日志中需要脱敏的请求参数字段。
const SECRET_KEYS: [&str; 5] = ["pass", "passcode", "password", "pwd", "secret"];

/// 输出网络请求日志：方法、地址与参数（敏感字段脱敏，文件内容不输出）。
fn log_request(method: &str, url: &str, params: &str) {
    if params.is_empty() {
        logger::debug("网络", format!("{method} {url}"));
    } else {
        logger::debug("网络", format!("{method} {url} 参数：{params}"));
    }
}

/// 序列化 JSON 请求体并脱敏敏感字段。
fn log_body<B: Serialize>(body: &B) -> String {
    match serde_json::to_value(body) {
        Ok(value) => mask_value(value).to_string(),
        Err(_) => "<无法序列化>".to_string(),
    }
}

fn mask_value(value: serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::Object(object) => serde_json::Value::Object(
            object
                .into_iter()
                .map(|(key, value)| {
                    if SECRET_KEYS.iter().any(|secret| key.eq_ignore_ascii_case(secret)) {
                        (key, serde_json::Value::String("***".to_string()))
                    } else if key.eq_ignore_ascii_case("content") {
                        // 正文可能很长，日志只保留开头
                        let text = match value {
                            serde_json::Value::String(text) => text,
                            other => other.to_string(),
                        };
                        let brief: String = text.chars().take(120).collect();
                        (key, serde_json::Value::String(brief))
                    } else {
                        (key, mask_value(value))
                    }
                })
                .collect(),
        ),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.into_iter().map(mask_value).collect())
        }
        other => other,
    }
}

/// 拼接查询参数用于日志，敏感字段脱敏。
fn log_query(query: &[(&str, String)]) -> String {
    query
        .iter()
        .map(|(key, value)| {
            if SECRET_KEYS.iter().any(|secret| key.eq_ignore_ascii_case(secret)) {
                format!("{key}=***")
            } else {
                format!("{key}={value}")
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// 统一响应信封。
#[derive(Debug, Deserialize)]
pub struct ApiEnvelope<T> {
    #[serde(default)]
    pub code: i32,
    #[serde(default)]
    pub message: Option<String>,
    pub data: Option<T>,
}

#[derive(Debug, Serialize)]
pub struct BindRequest {
    pub types: i32,
    pub codes: String,
    pub pass: String,
    pub mac: String,
    pub os: String,
    pub dn: String,
    pub dm: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BindResult {
    #[serde(deserialize_with = "de::i64_or_string")]
    pub id: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub user_id: i64,
    pub user_codes: String,
    pub user_names: String,
    pub avatar: String,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub terminal_id: i64,
    pub terminal_codes: String,
    pub terminal_names: String,
    pub access_token: String,
    pub refresh_token: String,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub expires: i64,
}

/// 兼容服务端把 Long 型数值序列化为字符串的情况。
mod de {
    use serde::{Deserialize, Deserializer};

    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Loose {
        Int(i64),
        Text(String),
    }

    pub fn i64_or_string<'de, D>(deserializer: D) -> Result<i64, D::Error>
    where
        D: Deserializer<'de>,
    {
        match Option::<Loose>::deserialize(deserializer)? {
            Some(Loose::Int(value)) => Ok(value),
            Some(Loose::Text(text)) => text.parse().map_err(serde::de::Error::custom),
            None => Ok(0),
        }
    }

    /// 雪花 id 等大整数统一按字符串返回，避免 JS 精度丢失。
    pub fn text<'de, D>(deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Value {
            Text(String),
            Int(i64),
            UInt(u64),
            Float(f64),
        }

        Ok(match Option::<Value>::deserialize(deserializer)? {
            Some(Value::Text(text)) => text,
            Some(Value::Int(value)) => value.to_string(),
            Some(Value::UInt(value)) => value.to_string(),
            Some(Value::Float(value)) => value.to_string(),
            None => String::new(),
        })
    }
}

/// 远端空间。
#[derive(Debug, Clone, Copy)]
pub enum Space {
    Public,
    Devices,
    Secret,
    Trash,
}

impl Space {
    pub fn from_key(key: &str) -> AppResult<Self> {
        match key {
            "public" => Ok(Space::Public),
            "devices" => Ok(Space::Devices),
            "secret" => Ok(Space::Secret),
            "trash" => Ok(Space::Trash),
            _ => Err(AppError::Api(format!("未知的目录空间: {key}"))),
        }
    }

    fn pages_url(self) -> &'static str {
        match self {
            Space::Public => "/NasResPublic/Pages",
            Space::Devices => "/NasResDevices/Pages",
            Space::Secret => "/NasResSecret/Pages",
            Space::Trash => "/NasResTrash/Pages",
        }
    }

    fn base_path(self) -> &'static str {
        match self {
            Space::Public => "/NasResPublic",
            Space::Devices => "/NasResDevices",
            Space::Secret => "/NasResSecret",
            Space::Trash => "/NasResTrash",
        }
    }
}

/// 分页结果，兼容服务端 PascalCase 与驼峰两种命名。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PageResult<T> {
    #[serde(alias = "Items")]
    pub items: Vec<T>,
    #[serde(
        alias = "TotalItems",
        alias = "total_items",
        deserialize_with = "de::i64_or_string"
    )]
    pub total_items: i64,
    #[serde(
        alias = "TotalPages",
        alias = "total_pages",
        deserialize_with = "de::i64_or_string"
    )]
    pub total_pages: i64,
}

/// 远端文件或目录。
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct FileEntry {
    #[serde(deserialize_with = "de::text")]
    pub id: String,
    /// 10 = 目录，20 = 文件，见服务端 ScmFileTypeEnum。
    #[serde(rename = "type", deserialize_with = "de::i64_or_string")]
    pub file_type: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub kind: i64,
    #[serde(alias = "dir_id", deserialize_with = "de::text")]
    pub dir_id: String,
    pub icon: String,
    pub name: String,
    pub path: String,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub size: i64,
    pub hash: String,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub ver: i64,
    #[serde(alias = "update_time", deserialize_with = "de::i64_or_string")]
    pub update_time: i64,
    #[serde(alias = "update_times")]
    pub update_times: String,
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
    #[serde(alias = "expire_in", deserialize_with = "de::i64_or_string")]
    pub expire_in: i64,
}

#[derive(Debug, Serialize)]
struct SecretPass {
    passcode: String,
}

/// 校验响应信封是否成功，忽略返回数据。
async fn response_ok(response: reqwest::Response) -> AppResult<()> {
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    if !status.is_success() {
        return Err(AppError::Http(format!("HTTP {status}: {text}")));
    }

    let envelope: ApiEnvelope<serde_json::Value> = serde_json::from_str(&text)
        .map_err(|e| AppError::Http(format!("响应解析失败: {e}; 内容: {text}")))?;

    if envelope.code != CODE_OK {
        return Err(AppError::Api(
            envelope
                .message
                .filter(|msg| !msg.is_empty())
                .unwrap_or_else(|| format!("接口返回错误码 {}", envelope.code)),
        ));
    }

    Ok(())
}

/// 仅校验接口是否成功，忽略返回数据。
async fn post_json_ok<B: Serialize>(
    http: &reqwest::Client,
    url: &str,
    body: &B,
    auth: &TerminalInfo,
) -> AppResult<()> {
    log_request("POST", url, &log_body(body));
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(auth))
        .json(body)
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}

async fn put_json_ok<B: Serialize>(
    http: &reqwest::Client,
    url: &str,
    body: &B,
    auth: &TerminalInfo,
) -> AppResult<()> {
    log_request("PUT", url, &log_body(body));
    let response = http
        .put(url)
        .header(TOKEN_NAME, build_authorization(auth))
        .json(body)
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}

async fn get_query<T>(
    http: &reqwest::Client,
    url: &str,
    query: &[(&str, String)],
    auth: &TerminalInfo,
) -> AppResult<T>
where
    T: DeserializeOwned,
{
    log_request("GET", url, &log_query(query));
    let response = http
        .get(url)
        .header(TOKEN_NAME, build_authorization(auth))
        .query(query)
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    read_envelope(response).await
}

async fn get_json_value(
    http: &reqwest::Client,
    url: &str,
    auth: &TerminalInfo,
) -> AppResult<serde_json::Value> {
    log_request("GET", url, "");
    let response = http
        .get(url)
        .header(TOKEN_NAME, build_authorization(auth))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    read_envelope(response).await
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

/// 新建目录，服务端只允许创建目录。
pub async fn create_folder(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    dir_id: i64,
    name: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, &format!("{}/Add", space.base_path()));
    let body = serde_json::json!({ "dir_id": dir_id, "name": name });

    post_json_ok(http, &url, &body, info).await
}

/// 重命名：先读取完整 DTO，替换名称后整体回写，避免服务端覆盖其他字段。
pub async fn rename_item(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    id: &str,
    name: &str,
) -> AppResult<()> {
    let base = space.base_path();
    let edit_url = api_url(&info.host, &format!("{base}/Edit/{id}"));
    let mut model = get_json_value(http, &edit_url, info).await?;

    let object = model
        .as_object_mut()
        .ok_or_else(|| AppError::Api("服务端返回的文件信息格式异常".to_string()))?;
    object.insert(
        "name".to_string(),
        serde_json::Value::String(name.to_string()),
    );

    let url = api_url(&info.host, &format!("{base}/Update"));
    put_json_ok(http, &url, &model, info).await
}

/// 批量删除远端记录。
pub async fn delete_items(
    http: &reqwest::Client,
    info: &TerminalInfo,
    space: Space,
    ids: &[String],
) -> AppResult<()> {
    let url = api_url(&info.host, space.base_path());
    log_request("DELETE", &url, &format!("ids={}", ids.join(",")));
    let response = http
        .delete(url)
        .header(TOKEN_NAME, build_authorization(info))
        .query(&[("ids", ids.join(","))])
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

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

#[derive(Debug, Deserialize)]
struct InitFolder {
    /// 兼容数字/字符串两种雪花 id 序列化方式
    #[serde(default)]
    id: serde_json::Value,
    #[serde(default)]
    name: String,
}

impl InitFolder {
    fn id_text(&self) -> String {
        match &self.id {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Number(number) => number.to_string(),
            _ => String::new(),
        }
    }
}

#[derive(Debug, Serialize)]
struct RefreshRequest {
    // 与原客户端一致，按字符串提交
    terminal_id: String,
    access_token: String,
    refresh_token: String,
}

/// 拼接 API 地址，host 形如 `nas.example.com:5000`。
pub fn api_url(host: &str, path: &str) -> String {
    let host = host.trim().trim_end_matches('/');
    let host = host
        .strip_prefix("http://")
        .or_else(|| host.strip_prefix("https://"))
        .unwrap_or(host);

    format!("http://{host}/Api{path}")
}

/// 构造 `Authorization: Terminal base64(...)` 请求头。
pub fn build_authorization(info: &TerminalInfo) -> String {
    let time = chrono::Utc::now().timestamp();
    let data = format!(
        "{}:{}:{}:{}:{}",
        info.terminal_id, info.terminal_codes, info.user_id, info.user_codes, time
    );
    let hash = format!(
        "{:x}",
        md5::compute(format!("{data}:{}", info.access_token))
    );
    let token = format!("{data}:{hash}");
    let encoded = base64::engine::general_purpose::STANDARD.encode(token.as_bytes());

    format!("Terminal {encoded}")
}

fn unwrap_envelope<T>(value: ApiEnvelope<T>) -> AppResult<T> {
    if value.code != CODE_OK {
        return Err(AppError::Api(
            value
                .message
                .filter(|msg| !msg.is_empty())
                .unwrap_or_else(|| format!("接口返回错误码 {}", value.code)),
        ));
    }

    value
        .data
        .ok_or_else(|| AppError::Api("接口未返回数据".to_string()))
}

async fn read_envelope<T: DeserializeOwned>(response: reqwest::Response) -> AppResult<T> {
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    if !status.is_success() {
        return Err(AppError::Http(format!("HTTP {status}: {text}")));
    }

    let envelope: ApiEnvelope<T> = serde_json::from_str(&text)
        .map_err(|e| AppError::Http(format!("响应解析失败: {e}; 内容: {text}")))?;

    unwrap_envelope(envelope)
}

async fn post_json<T, B>(
    http: &reqwest::Client,
    url: &str,
    body: &B,
    auth: Option<&TerminalInfo>,
) -> AppResult<T>
where
    T: DeserializeOwned,
    B: Serialize,
{
    let mut request = http.post(url).json(body);
    log_request("POST", url, &log_body(body));
    if let Some(info) = auth {
        request = request.header(TOKEN_NAME, build_authorization(info));
    }

    let response = request
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;
    read_envelope(response).await
}

/// 设备绑定：POST /Terminal/Bind
pub async fn bind(
    http: &reqwest::Client,
    host: &str,
    codes: &str,
    pass: &str,
) -> AppResult<TerminalInfo> {
    let body = BindRequest {
        types: platform::client_type(),
        codes: codes.trim().to_string(),
        pass: pass.to_string(),
        mac: platform::mac_address(),
        os: platform::os_info(),
        dn: platform::device_name(),
        dm: String::new(),
    };

    let url = api_url(host, "/Terminal/Bind");
    let result: BindResult = post_json(http, &url, &body, None).await?;

    Ok(TerminalInfo::from_bind(host, result))
}

/// 初始化目录：POST /NasFolder/Init（空表单）
pub async fn init_folders(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<Vec<(String, String)>> {
    let url = api_url(&info.host, "/NasFolder/Init");
    log_request("POST", &url, "");
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .form(&std::collections::HashMap::<String, String>::new())
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    let folders: Vec<InitFolder> = read_envelope(response).await?;

    Ok(folders
        .into_iter()
        .map(|item| (item.name.clone(), item.id_text()))
        .filter(|(name, id)| !name.is_empty() && !id.is_empty())
        .collect())
}

/// 服务端登记的同步目录配置（nas_cfg_folder）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SyncFolderConfig {
    #[serde(deserialize_with = "de::i64_or_string")]
    pub id: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub res_id: i64,
    pub name: String,
    pub local_path: String,
    pub remote_path: String,
}

/// 查询当前终端已登记的同步目录：GET /NasFolder/Folder
pub async fn list_sync_folder_configs(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<Vec<SyncFolderConfig>> {
    let url = api_url(&info.host, "/NasFolder/Folder");
    let value = get_json_value(http, &url, info).await?;
    let items = match value {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Null => Vec::new(),
        other => vec![other],
    };

    items
        .into_iter()
        .map(|item| {
            serde_json::from_value(item)
                .map_err(|e| AppError::Api(format!("同步目录配置解析失败: {e}")))
        })
        .collect()
}

/// 新增或更新同步目录，由服务端分配编号并解析远端根目录：POST /NasFolder/Folder
pub async fn save_sync_folder_config(
    http: &reqwest::Client,
    info: &TerminalInfo,
    body: &serde_json::Value,
) -> AppResult<SyncFolderConfig> {
    let url = api_url(&info.host, "/NasFolder/Folder");
    let value: serde_json::Value = post_json(http, &url, body, Some(info)).await?;
    serde_json::from_value(value)
        .map_err(|e| AppError::Api(format!("同步目录保存结果解析失败: {e}")))
}

/// 刷新令牌：POST /Terminal/Refresh
pub async fn refresh(http: &reqwest::Client, info: &TerminalInfo) -> AppResult<TerminalInfo> {
    let body = RefreshRequest {
        terminal_id: info.terminal_id.to_string(),
        access_token: info.access_token.clone(),
        refresh_token: info.refresh_token.clone(),
    };

    let url = api_url(&info.host, "/Terminal/Refresh");
    let result: BindResult = post_json(http, &url, &body, None).await?;

    let mut next = info.clone();
    next.access_token = result.access_token;
    next.refresh_token = result.refresh_token;
    next.apply_expires(result.expires);

    Ok(next)
}

// =================== Sync Protocol ===================

/// 目录/文档/日志的通用条目，兼容雪花编号的字符串序列化。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct SyncEntry {
    #[serde(deserialize_with = "de::i64_or_string")]
    pub id: i64,
    #[serde(alias = "folder_id", deserialize_with = "de::i64_or_string")]
    pub folder_id: i64,
    #[serde(alias = "dir_id", deserialize_with = "de::i64_or_string")]
    pub dir_id: i64,
    #[serde(alias = "res_id", deserialize_with = "de::i64_or_string")]
    pub res_id: i64,
    #[serde(alias = "nas_id", deserialize_with = "de::i64_or_string")]
    pub nas_id: i64,
    pub name: String,
    pub path: String,
    pub hash: String,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub size: i64,
    #[serde(alias = "modify_time", deserialize_with = "de::i64_or_string")]
    pub modify_time: i64,
    #[serde(rename = "type", deserialize_with = "de::i64_or_string")]
    pub file_type: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub kind: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub opt: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub dir: i64,
    pub src: String,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub ver: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub handle: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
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

// =================== File Transfer ===================

fn file_url(info: &TerminalInfo, path: &str) -> String {
    api_url(&info.host, path)
}

/// 远端文件信息，返回文件大小。
pub async fn file_size(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
) -> AppResult<i64> {
    let url = file_url(info, &format!("/NasFile/Info/{res_id}"));
    let value: serde_json::Value = get_json_value(http, &url, info).await?;

    let size = value
        .get("size")
        .or_else(|| value.get("Size"))
        .cloned()
        .unwrap_or(serde_json::Value::Number(0.into()));

    Ok(match size {
        serde_json::Value::Number(number) => number.as_i64().unwrap_or(0),
        serde_json::Value::String(text) => text.parse().unwrap_or(0),
        _ => 0,
    })
}

/// 整文件下载。
pub async fn download_file(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
) -> AppResult<Vec<u8>> {
    let url = file_url(info, &format!("/NasFile/Df/{res_id}"));
    log_request("GET", &url, "");
    let response = http
        .get(url)
        .header(TOKEN_NAME, build_authorization(info))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(AppError::Http(format!("HTTP {status}: {text}")));
    }

    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|e| AppError::Http(e.to_string()))
}

/// 指定字节范围下载，用于分片续传。
pub async fn download_range(
    http: &reqwest::Client,
    info: &TerminalInfo,
    res_id: i64,
    start: u64,
    end: u64,
) -> AppResult<Vec<u8>> {
    let url = file_url(info, &format!("/NasFile/Df/{res_id}"));
    log_request("GET", &url, &format!("Range: bytes={start}-{end}"));
    let response = http
        .get(url)
        .header(TOKEN_NAME, build_authorization(info))
        .header(reqwest::header::RANGE, format!("bytes={start}-{end}"))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    let status = response.status();
    if !status.is_success() {
        let text = response.text().await.unwrap_or_default();
        return Err(AppError::Http(format!("HTTP {status}: {text}")));
    }

    let expected = (end - start + 1) as usize;
    let bytes = response
        .bytes()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    if status == reqwest::StatusCode::OK && bytes.len() > expected {
        return Err(AppError::Http("服务端未按范围返回数据".to_string()));
    }

    Ok(bytes.to_vec())
}

/// 小文件整体上传。
pub async fn upload_small(
    http: &reqwest::Client,
    info: &TerminalInfo,
    name: &str,
    path: &std::path::Path,
) -> AppResult<()> {
    let metadata = tokio::fs::metadata(path)
        .await
        .map_err(|e| AppError::Io(format!("{}: {e}", path.display())))?;

    let part = reqwest::multipart::Part::file(path)
        .await
        .map_err(|e| AppError::Io(e.to_string()))?
        .file_name(name.to_string());
    let form = reqwest::multipart::Form::new()
        .text("type", "ByFile")
        .text("file_name", name.to_string())
        .text("file_size", metadata.len().to_string())
        .part("file", part);

    let url = file_url(info, "/NasFile/File");
    log_request(
        "POST",
        &url,
        &format!("type=ByFile&file_name={name}&file_size={}", metadata.len()),
    );
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .multipart(form)
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}

/// 查询已上传的分片名称。
pub async fn check_chunks(
    http: &reqwest::Client,
    info: &TerminalInfo,
    hash: &str,
) -> AppResult<Vec<String>> {
    let url = file_url(info, &format!("/NasFile/Check/{hash}"));
    let value: serde_json::Value = get_json_value(http, &url, info).await?;

    let items = value
        .get("results")
        .or_else(|| value.get("items"))
        .or_else(|| value.get("Items"))
        .and_then(|item| item.as_array())
        .cloned()
        .unwrap_or_default();

    Ok(items
        .into_iter()
        .filter_map(|item| match item {
            serde_json::Value::String(text) => Some(text),
            serde_json::Value::Object(object) => object
                .get("name")
                .or_else(|| object.get("Name"))
                .and_then(|name| name.as_str())
                .map(|name| name.to_string()),
            _ => None,
        })
        .collect())
}

/// 上传单个分片。
pub async fn upload_chunk(
    http: &reqwest::Client,
    info: &TerminalInfo,
    hash: &str,
    index: u64,
    bytes: Vec<u8>,
) -> AppResult<()> {
    let size = bytes.len();
    let part = reqwest::multipart::Part::bytes(bytes).file_name(format!("{index}.chunk"));
    let form = reqwest::multipart::Form::new()
        .text("type", "ByPart")
        .text("hash", hash.to_string())
        .part("file", part);

    let url = file_url(info, "/NasFile/Chunk");
    log_request(
        "POST",
        &url,
        &format!("type=ByPart&hash={hash}&index={index}&size={size}"),
    );
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .multipart(form)
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}

/// 合并已上传分片。
pub async fn merge_chunks(
    http: &reqwest::Client,
    info: &TerminalInfo,
    hash: &str,
) -> AppResult<()> {
    let url = file_url(info, &format!("/NasFile/Merge/{hash}"));
    log_request("POST", &url, "");
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .send()
        .await
        .map_err(|e| AppError::Http(e.to_string()))?;

    response_ok(response).await
}

// =================== Notes ===================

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
    #[serde(alias = "nasId", deserialize_with = "de::i64_or_string")]
    pub nas_id: i64,
    #[serde(alias = "rowDelete", deserialize_with = "de::i64_or_string")]
    pub row_delete: i64,
    #[serde(alias = "modifyTime", deserialize_with = "de::i64_or_string")]
    pub modify_time: i64,
    #[serde(alias = "syncTime", deserialize_with = "de::i64_or_string")]
    pub sync_time: i64,
    #[serde(alias = "syncResult", deserialize_with = "de::i64_or_string")]
    pub sync_result: i64,
    #[serde(alias = "rowStatus", deserialize_with = "de::i64_or_string")]
    pub row_status: i64,
    #[serde(alias = "createTime", deserialize_with = "de::i64_or_string")]
    pub create_time: i64,
    #[serde(alias = "updateTime", deserialize_with = "de::i64_or_string")]
    pub update_time: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub client: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub types: i64,
    pub title: String,
    pub content: Option<String>,
    pub folder: Option<String>,
    pub source: Option<String>,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub color: i64,
    #[serde(
        alias = "dateCreated",
        alias = "note_create_time",
        deserialize_with = "de::i64_or_string"
    )]
    pub date_created: i64,
    #[serde(
        alias = "dateModified",
        alias = "note_update_time",
        deserialize_with = "de::i64_or_string"
    )]
    pub date_modified: i64,
    #[serde(alias = "reminderTime", deserialize_with = "de::i64_or_string")]
    pub reminder_time: i64,
    pub pinned: bool,
    pub archived: bool,
    #[serde(deserialize_with = "de::i64_or_string")]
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

// =================== GTD ===================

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
    #[serde(alias = "nasId", deserialize_with = "de::i64_or_string")]
    pub nas_id: i64,
    #[serde(alias = "rowDelete", deserialize_with = "de::i64_or_string")]
    pub row_delete: i64,
    #[serde(alias = "modifyTime", deserialize_with = "de::i64_or_string")]
    pub modify_time: i64,
    #[serde(alias = "syncTime", deserialize_with = "de::i64_or_string")]
    pub sync_time: i64,
    #[serde(alias = "syncResult", deserialize_with = "de::i64_or_string")]
    pub sync_result: i64,
    #[serde(alias = "rowStatus", deserialize_with = "de::i64_or_string")]
    pub row_status: i64,
    #[serde(alias = "createTime", deserialize_with = "de::i64_or_string")]
    pub create_time: i64,
    #[serde(alias = "updateTime", deserialize_with = "de::i64_or_string")]
    pub update_time: i64,
    #[serde(alias = "catId", deserialize_with = "de::i64_or_string")]
    pub cat_id: i64,
    pub title: String,
    pub remark: Option<String>,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub priority: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub remind: i64,
    pub cron: Option<String>,
    #[serde(deserialize_with = "de::i64_or_string")]
    pub notice: i64,
    #[serde(alias = "lastTime", deserialize_with = "de::i64_or_string")]
    pub last_time: i64,
    #[serde(alias = "nextTime", deserialize_with = "de::i64_or_string")]
    pub next_time: i64,
    #[serde(deserialize_with = "de::i64_or_string")]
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
