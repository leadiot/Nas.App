use crate::error::{AppError, AppResult};
use crate::logger;
use crate::session::TerminalInfo;
use base64::Engine;
use serde::{Deserialize, Serialize, de::DeserializeOwned};

mod contacts;
mod discovery;
mod files;
mod file_meta;
pub mod file_types;
mod gtd;
mod music;
mod notes;
mod otp;
mod photo;
mod session;
mod share;
mod sms;
mod sync;
pub use files::FILE_TYPE_DIR;
mod transfer;

pub use contacts::*;
// ServerIdentity 仅命令层测试直接构造，生产代码通过 identity() 返回推断，故按需允许未用。
#[allow(unused_imports)]
pub use discovery::ServerIdentity;
pub use discovery::{identity, protocol_supported, server_id_of};
pub use files::*;
pub use file_meta::*;
pub use file_types::*;
pub use gtd::*;
pub use music::*;
pub use notes::*;
pub use otp::*;
pub use photo::*;
pub use session::*;
pub use share::*;
pub use sms::*;
pub use sync::*;
pub use transfer::*;

pub const TOKEN_NAME: &str = "Authorization";
/// 服务端统一响应中的成功状态码：新契约以 success 为准，code=0 表示成功、非 0 为业务错误码。
pub const CODE_OK: i32 = 0;
/// 旧版服务端把成功码写成 200 且不下发 success 字段，仅作兼容回退。
pub const CODE_OK_LEGACY: i32 = 200;

/// 服务端 Push 返回的同步结果，见 NasSyncResultEnum。
pub mod sync_result {
    pub const ACCEPTED: i32 = 1;
    pub const REJECTED: i32 = 2;
    pub const NOT_FOUND: i32 = 3;
}

/// 便签 / 联系人 / 短信的来源品牌代码，对应同步协议顶层 `source` 字段。
/// 不同品牌对便签、联系人、短信的属性定义可能不同，品牌代码用于区分属性 schema；
/// 直接在本应用创建的内容固定为 `nas`，系统导入按设备品牌记录（如 `xiaomi` / `oppo`）。
/// 完整品牌清单仅作协议对照，未参与 ROM 别名映射的品牌由 `normalize` 直接透传，故允许未用。
#[allow(dead_code)]
pub mod app_source {
    pub const NAS: &str = "nas";
    pub const XIAOMI: &str = "xiaomi";
    pub const OPPO: &str = "oppo";
    pub const VIVO: &str = "vivo";
    pub const HUAWEI: &str = "huawei";
    pub const HONOR: &str = "honor";
    pub const SAMSUNG: &str = "samsung";
    pub const ONEPLUS: &str = "oneplus";
    pub const REALME: &str = "realme";
    pub const MEIZU: &str = "meizu";
    pub const APPLE: &str = "apple";
    pub const MICROSOFT: &str = "microsoft";
    pub const GOOGLE: &str = "google";
    pub const SONY: &str = "sony";
    pub const ASUS: &str = "asus";
    pub const MOTOROLA: &str = "motorola";
    pub const NOKIA: &str = "nokia";
    pub const LENOVO: &str = "lenovo";

    /// 空值、泛化系统名及无法识别的自由文本归 `nas`；
    /// 已知 ROM / 系统 / 历史来源名映射到对应品牌代码；其余开放品牌代码统一小写。
    /// 长度上限与服务端 `[StringLength(16)]` 对齐。
    pub fn normalize(value: Option<&str>) -> String {
        let text = value.unwrap_or_default().trim().to_ascii_lowercase();
        if text.is_empty() || text == NAS || text == "nas.net" {
            return NAS.to_string();
        }
        let mapped = match text.as_str() {
            "mi" | "miui" | "miui notes" | "redmi" | "xiaomi" => XIAOMI,
            "coloros" | "oppo" => OPPO,
            "funtouch os" | "funtouchos" | "origins os" | "originos" | "vivo" => VIVO,
            "emui" | "harmonyos" | "huawei" => HUAWEI,
            "magicos" | "honor" => HONOR,
            "oneui" | "samsung" => SAMSUNG,
            "oxygenos" | "oneplus" => ONEPLUS,
            "realmeui" | "realme" => REALME,
            "flyme" | "meizu" => MEIZU,
            "ios" | "ipados" | "iphone" | "macos" | "apple" => APPLE,
            "windows" | "microsoft" => MICROSOFT,
            // 仅有操作系统名的历史记录缺少品牌信息，归默认 nas。
            "android" | "system contacts" | "system sms" => NAS,
            other => other,
        };
        if mapped == NAS {
            return NAS.to_string();
        }
        let code = mapped.trim();
        if code.len() <= 16
            && code.bytes().all(|b| {
                b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-'
            })
        {
            code.to_string()
        } else {
            NAS.to_string()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn normalizes_brand_codes_and_legacy_names() {
            assert_eq!(normalize(None), NAS);
            assert_eq!(normalize(Some("  ")), NAS);
            assert_eq!(normalize(Some("Nas.Net")), NAS);
            assert_eq!(normalize(Some("Windows")), MICROSOFT);
            assert_eq!(normalize(Some("ios")), APPLE);
            assert_eq!(normalize(Some("MIUI Notes")), XIAOMI);
            assert_eq!(normalize(Some("ColorOS")), OPPO);
            assert_eq!(normalize(Some("OPPO")), OPPO);
            assert_eq!(normalize(Some("HUAWEI")), HUAWEI);
            assert_eq!(normalize(Some("System Contacts")), NAS);
            assert_eq!(normalize(Some("android")), NAS);
            assert_eq!(normalize(Some("  NewBrand_1 ")), "newbrand_1");
            assert_eq!(normalize(Some("Free Text Name")), NAS);
        }
    }
}
/// 鉴权失效的状态码，HTTP 状态与信封 code 共用同一套判断。
const CODE_UNAUTHORIZED: i32 = 401;
const CODE_FORBIDDEN: i32 = 403;

/// 鉴权失败单独归类，后台任务据此刷新令牌而不是当成普通错误。
/// 面向多语言场景的业务状态键前缀。服务端只返回状态键，前端按当前语种渲染。
pub(crate) const API_STATE_PREFIX: &str = "api.state.";
/// 保留状态键：客户端据此映射鉴权失效并触发刷新令牌/重新绑定。
pub(crate) const API_STATE_UNAUTHORIZED: &str = "api.state.unauthorized";
pub(crate) const API_STATE_FORBIDDEN: &str = "api.state.forbidden";
/// 私密空间解锁令牌失效：客户端据此重新锁定私密目录。
pub(crate) const API_STATE_SECRET_LOCKED: &str = "api.state.secret.locked";
pub(crate) const API_STATE_INVALID_PARAM: &str = "api.state.common.invalid_param";

fn is_auth_state(state: &str) -> bool {
    matches!(state, API_STATE_UNAUTHORIZED | API_STATE_FORBIDDEN | API_STATE_SECRET_LOCKED)
}

fn auth_error(code: i32) -> Option<AppError> {
    matches!(code, CODE_UNAUTHORIZED | CODE_FORBIDDEN)
        .then(|| AppError::Unauthorized(format!("{API_STATE_PREFIX}unauthorized")))
}

/// 从响应信封的 state 字段或 message 中提取业务状态键。
/// 兼容 Nas.Net 当前依赖的旧版 Scm.Common（无 State 字段，Message 直接承载状态键）。
fn extract_state(text: Option<&str>) -> Option<String> {
    let text = text?.trim();
    text.starts_with(API_STATE_PREFIX)
        .then(|| text.split_whitespace().next().unwrap_or(text).to_string())
}

/// HTTP 状态码错误。
/// 外部响应原文可能带令牌，脱敏并截断后才能进入错误链（错误会落库并回前端）。
pub(crate) fn safe_external_text(text: &str) -> String {
    let redacted = crate::logger::redact(text);
    if redacted.chars().count() > 300 {
        format!("{}…", redacted.chars().take(300).collect::<String>())
    } else {
        redacted
    }
}

fn status_error(status: reqwest::StatusCode, text: &str) -> AppError {
    auth_error(status.as_u16() as i32).unwrap_or_else(|| {
        AppError::Http(format!("HTTP {status}: {}", safe_external_text(text)))
    })
}

/// 信封错误：code 只表达成功/失败（200 成功，非 200 失败），
/// 具体业务结果与鉴权类信号一律由状态键决定；旧服务端 code 401/403 与中文 message 仅作兼容回退。
fn envelope_error(code: i32, state: Option<String>, message: Option<String>) -> AppError {
    if let Some(state) = extract_state(state.as_deref()).or_else(|| extract_state(message.as_deref())) {
        return if is_auth_state(&state) {
            AppError::Unauthorized(state)
        } else {
            // 状态键供前端按语种渲染，message 保留为兜底文本（旧版前端仍可直接展示）。
            AppError::ApiState {
                state,
                message: message.unwrap_or_default(),
            }
        };
    }
    auth_error(code).unwrap_or_else(|| {
        AppError::Api(
            message
                .filter(|msg| !msg.is_empty())
                .unwrap_or_else(|| format!("{API_STATE_PREFIX}common.business_error")),
        )
    })
}

/// 日志中需要脱敏的请求参数字段。
const SECRET_KEYS: [&str; 5] = ["pass", "passcode", "password", "pwd", "secret"];
/// 语义匹配的敏感字段片段：令牌、手机号、短信/便签正文等都不能写进日志。
const PRIVATE_KEY_PARTS: [&str; 8] = [
    "token", "secret", "pass", "pwd", "phone", "mobile", "address", "content",
];

fn is_private_key(key: &str) -> bool {
    let key = key.to_ascii_lowercase();
    SECRET_KEYS
        .iter()
        .any(|secret| key.eq_ignore_ascii_case(secret))
        || PRIVATE_KEY_PARTS
            .iter()
            .any(|part| key.contains(part))
}

/// 请求日志只保留协议/主机/路径，去掉查询串与 userinfo：
/// 鉴权令牌可能作为查询参数出现，完整 URL 落盘会泄露凭据。
fn safe_url(url: &str) -> String {
    if let Some((scheme, rest)) = url.split_once("://") {
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));
        let authority = authority.rsplit('@').next().unwrap_or(authority);
        return format!("{scheme}://{authority}/{path}");
    }
    url.split('?').next().unwrap_or(url).to_string()
}

/// 输出网络请求日志：方法、地址、鉴权头与参数（鉴权值脱敏，文件内容不输出）。
fn log_request(method: &str, url: &str, auth: Option<&TerminalInfo>, params: &str) {
    // 级别未开启时不必做 URL 脱敏与字符串拼接，请求日志只在 DEBUG 输出。
    if !logger::enabled("DEBUG") {
        return;
    }
    let url = safe_url(url);
    let mut line = format!("{method} {url}");
    if let Some(info) = auth {
        if logger::raw_auth_enabled() {
            // 开发环境或显式调试开关开启时输出原始 Authorization 头，便于排查鉴权问题。
            line.push_str(" Authorization: ");
            line.push_str(&build_authorization(info));
        } else {
            // 默认只标注头存在，凭据不落盘。
            line.push_str(" Authorization: ***");
        }
    }
    if !params.is_empty() {
        line.push_str(" 参数：");
        line.push_str(params);
    }
    logger::debug("网络", line);
}

/// 序列化 JSON 请求体并脱敏敏感字段。
fn log_body<B: Serialize>(body: &B) -> String {
    if !logger::enabled("DEBUG") {
        return String::new();
    }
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
                    if is_private_key(&key) {
                        (key, serde_json::Value::String("***".to_string()))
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
            if is_private_key(key) {
                format!("{key}=***")
            } else {
                format!("{key}={value}")
            }
        })
        .collect::<Vec<_>>()
        .join("&")
}

/// 统一响应信封。state 为机器可读的业务状态键（多语言场景优先使用）。
#[derive(Debug, Deserialize)]
pub struct ApiEnvelope<T> {
    /// 新契约：成功标记，true 成功 / false 失败；旧服务端不下发该字段。
    #[serde(default)]
    pub success: Option<bool>,
    /// 已弃用：业务结果以 `success` + `state` 判定；`code` 仅用于兼容旧服务端
    /// （0/200 成功、401/403 鉴权），后续随服务端一并移除。
    #[serde(default)]
    pub code: i32,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub state: Option<String>,
    pub data: Option<T>,
}

impl<T> ApiEnvelope<T> {
    /// 统一成功判定：优先看 success 字段（新契约），缺失时回落 code。
    /// 新服务端成功时 code 保持 0、失败时为非 0 业务错误码；旧服务端用 200 表示成功。
    fn is_ok(&self) -> bool {
        match self.success {
            Some(flag) => flag,
            None => self.code == CODE_OK || self.code == CODE_OK_LEGACY,
        }
    }

    /// 把失败的响应用转换为统一错误（鉴权类由 state 或 code 识别）。
    fn into_error(self) -> AppError {
        envelope_error(self.code, self.state, self.message)
    }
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

    /// 雪花 id 等大整数统一按字符串返回，避免 JS 精度丢失。
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Value {
        Text(String),
        Int(i64),
        UInt(u64),
        Float(f64),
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

    /// 兼容坐标等浮点字段以字符串下发的情况。
    pub fn f64_or_string<'de, D>(deserializer: D) -> Result<f64, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum FloatLoose {
            Num(f64),
            Text(String),
        }

        match Option::<FloatLoose>::deserialize(deserializer)? {
            Some(FloatLoose::Num(value)) => Ok(value),
            Some(FloatLoose::Text(text)) => text.parse().map_err(serde::de::Error::custom),
            None => Ok(0.0),
        }
    }

    fn text_value(value: Option<Value>) -> String {
        match value {
            Some(Value::Text(text)) => text,
            Some(Value::Int(value)) => value.to_string(),
            Some(Value::UInt(value)) => value.to_string(),
            Some(Value::Float(value)) => value.to_string(),
            None => String::new(),
        }
    }

    /// 雪花 id 等大整数统一按字符串返回，避免 JS 精度丢失。
    pub fn text<'de, D>(deserializer: D) -> Result<String, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(text_value(Option::<Value>::deserialize(deserializer)?))
    }

    /// 兼容服务端 Dictionary&lt;string, long&gt; 的 value 以字符串或数字下发。
    pub fn string_map<'de, D>(
        deserializer: D,
    ) -> Result<std::collections::HashMap<String, String>, D::Error>
    where
        D: Deserializer<'de>,
    {
        use serde::de::{MapAccess, Visitor};
        use std::fmt;

        struct MapVisitor;
        impl<'de> Visitor<'de> for MapVisitor {
            type Value = std::collections::HashMap<String, String>;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a map of string to string or integer")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut result =
                    std::collections::HashMap::with_capacity(map.size_hint().unwrap_or(0));
                while let Some((key, value)) = map.next_entry::<String, Option<Value>>()? {
                    result.insert(key, text_value(value));
                }
                Ok(result)
            }
        }

        deserializer.deserialize_map(MapVisitor)
    }
}

/// 远端空间。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    Public,
    Devices,
    Secret,
    Trash,
}

/// 空间标识单一来源，from_key / key 共用，避免两侧字符串漂移。
const SPACE_KEYS: [(Space, &str); 4] = [
    (Space::Public, "public"),
    (Space::Devices, "devices"),
    (Space::Secret, "secret"),
    (Space::Trash, "trash"),
];

impl Space {
    pub fn from_key(key: &str) -> AppResult<Self> {
        SPACE_KEYS
            .iter()
            .find(|(_, value)| *value == key)
            .map(|(space, _)| *space)
            .ok_or_else(|| AppError::Api(API_STATE_INVALID_PARAM.to_string()))
    }

    pub fn key(self) -> &'static str {
        SPACE_KEYS
            .iter()
            .find(|(space, _)| *space == self)
            .map(|(_, value)| *value)
            .unwrap_or_default()
    }

    pub fn is_secret(self) -> bool {
        self == Space::Secret
    }

    pub fn is_trash(self) -> bool {
        self == Space::Trash
    }

    fn pages_url(self) -> &'static str {
        match self {
            Space::Public => "/NasResPublic/Pages",
            Space::Devices => "/NasResDevices/Pages",
            Space::Secret => "/NasResSecret/Pages",
            Space::Trash => "/NasResTrash/Pages",
        }
    }

    /// 空间存储根路径，与服务端 NasEnv.PathPublic / PathDevices / PathSecret 对齐。
    pub fn root_path(self) -> &'static str {
        match self {
            Space::Public => "/Public",
            Space::Devices => "/Devices",
            Space::Secret => "/Secret",
            Space::Trash => "/Trash",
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

/// 读取响应正文；HTTP 状态非成功时把脱敏正文并入错误。
async fn read_api_text(
    response: reqwest::Response,
) -> AppResult<(reqwest::StatusCode, String)> {
    let status = response.status();
    let text = response
        .text()
        .await
        .map_err(AppError::from_reqwest)?;

    if !status.is_success() {
        return Err(status_error(status, &text));
    }

    Ok((status, text))
}

/// 按统一信封解析已读取的正文。
fn parse_api_envelope<T: DeserializeOwned>(
    status: reqwest::StatusCode,
    text: &str,
) -> AppResult<T> {
    let envelope: ApiEnvelope<T> = serde_json::from_str(text)
        .map_err(|e| AppError::Http(format!("响应解析失败: {e}（HTTP {status}）")))?;

    unwrap_envelope(envelope)
}

/// 发送 JSON 请求；`auth` 为空时不带鉴权头（绑定等公开接口）。
async fn send_json<B: Serialize>(
    http: &reqwest::Client,
    method: reqwest::Method,
    url: &str,
    body: &B,
    auth: Option<&TerminalInfo>,
) -> AppResult<reqwest::Response> {
    log_request(method.as_str(), url, auth, &log_body(body));
    let mut request = http.request(method, url).json(body);
    if let Some(info) = auth {
        request = request.header(TOKEN_NAME, build_authorization(info));
    }

    request.send().await.map_err(AppError::from_reqwest)
}

/// 校验响应信封是否成功，忽略返回数据。
async fn response_ok(response: reqwest::Response) -> AppResult<()> {
    let (status, text) = read_api_text(response).await?;
    let envelope: ApiEnvelope<serde_json::Value> = serde_json::from_str(&text)
        .map_err(|e| AppError::Http(format!("响应解析失败: {e}（HTTP {status}）")))?;

    if !envelope.is_ok() {
        return Err(envelope.into_error());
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
    let response = send_json(http, reqwest::Method::POST, url, body, Some(auth)).await?;
    response_ok(response).await
}

async fn put_json_ok<B: Serialize>(
    http: &reqwest::Client,
    url: &str,
    body: &B,
    auth: &TerminalInfo,
) -> AppResult<()> {
    let response = send_json(http, reqwest::Method::PUT, url, body, Some(auth)).await?;
    response_ok(response).await
}

/// 仅校验 DELETE 请求是否成功，忽略返回数据。
async fn delete_ok(
    http: &reqwest::Client,
    url: &str,
    query: &[(&str, String)],
    auth: &TerminalInfo,
) -> AppResult<()> {
    log_request("DELETE", url, Some(auth), &log_query(query));
    let response = http
        .delete(url)
        .header(TOKEN_NAME, build_authorization(auth))
        .query(query)
        .send()
        .await
        .map_err(AppError::from_reqwest)?;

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
    log_request("GET", url, Some(auth), &log_query(query));
    let response = http
        .get(url)
        .header(TOKEN_NAME, build_authorization(auth))
        .query(query)
        .send()
        .await
        .map_err(AppError::from_reqwest)?;

    read_envelope(response).await
}

async fn get_json_value(
    http: &reqwest::Client,
    url: &str,
    auth: &TerminalInfo,
) -> AppResult<serde_json::Value> {
    read_envelope(get_raw(http, url, auth).await?).await
}

/// 拼接 API 地址，host 形如 `nas.example.com:5000`。
/// 显式协议优先；未写协议时默认 http（NAS 服务端默认监听明文 HTTP，
/// HTTPS 通常由用户显式开启）。
pub fn api_url(host: &str, path: &str) -> String {
    let host = host.trim().trim_end_matches('/');
    let (scheme, authority) = split_scheme(host);

    format!("{scheme}://{authority}/Api{path}")
}

/// host 的协议与地址：显式协议优先，未写协议时默认 http。
fn split_scheme(host: &str) -> (&'static str, &str) {
    match host.split_once("://") {
        Some((scheme, rest)) if scheme.eq_ignore_ascii_case("https") => ("https", rest),
        Some((_, rest)) => ("http", rest),
        None => ("http", host),
    }
}

/// 归一化绑定地址：保留显式协议，去掉首尾空白与末尾斜杠。
pub fn bind_host(host: &str) -> String {
    host.trim().trim_end_matches('/').to_string()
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
    if !value.is_ok() {
        return Err(value.into_error());
    }

    // 跨端非空数据契约：服务端成功响应应给出 {} / [] / 具体对象，缺失时按状态键报错
    value.data.ok_or_else(|| {
        AppError::Api(format!("{API_STATE_PREFIX}response.data_missing"))
    })
}

async fn read_envelope<T: DeserializeOwned>(response: reqwest::Response) -> AppResult<T> {
    let (status, text) = read_api_text(response).await?;
    parse_api_envelope(status, &text)
}

/// 同 read_envelope，但 data 为空时返回 Null，用于以 null 表示「无结果」的接口。
async fn read_envelope_opt(response: reqwest::Response) -> AppResult<serde_json::Value> {
    let (status, text) = read_api_text(response).await?;
    let envelope: ApiEnvelope<serde_json::Value> = serde_json::from_str(&text)
        .map_err(|e| AppError::Http(format!("响应解析失败: {e}（HTTP {status}）")))?;

    if !envelope.is_ok() {
        return Err(envelope.into_error());
    }

    Ok(envelope.data.unwrap_or(serde_json::Value::Null))
}

/// 带鉴权的 GET，供 JSON 信封接口共用。
async fn get_raw(
    http: &reqwest::Client,
    url: &str,
    auth: &TerminalInfo,
) -> AppResult<reqwest::Response> {
    log_request("GET", url, Some(auth), "");
    http.get(url)
        .header(TOKEN_NAME, build_authorization(auth))
        .send()
        .await
        .map_err(AppError::from_reqwest)
}

async fn get_json_value_opt(
    http: &reqwest::Client,
    url: &str,
    auth: &TerminalInfo,
) -> AppResult<serde_json::Value> {
    read_envelope_opt(get_raw(http, url, auth).await?).await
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
    let response = send_json(http, reqwest::Method::POST, url, body, auth).await?;
    read_envelope(response).await
}

/// 同步类接口的增量拉取：GET {path}?time&page&limit，各业务模块只差接口路径。
pub(crate) async fn sync_pull<T: DeserializeOwned + Default>(
    http: &reqwest::Client,
    info: &TerminalInfo,
    path: &str,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<T>> {
    let url = api_url(&info.host, path);
    let query = vec![
        ("time", time.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];

    get_query(http, &url, &query, info).await
}

/// 同步类接口的单条上传：POST {path}，各业务模块只差接口路径。
pub(crate) async fn sync_push<T, B>(
    http: &reqwest::Client,
    info: &TerminalInfo,
    path: &str,
    body: &B,
) -> AppResult<T>
where
    T: DeserializeOwned,
    B: Serialize,
{
    let url = api_url(&info.host, path);
    post_json(http, &url, body, Some(info)).await
}

fn file_url(info: &TerminalInfo, path: &str) -> String {
    api_url(&info.host, path)
}

#[cfg(test)]
mod url_tests {
    use super::*;

    /// 未写协议时一律默认 http（NAS 服务端默认监听明文 HTTP），显式协议优先。
    #[test]
    fn defaults_to_http_without_scheme() {
        assert_eq!(
            api_url("nas.example.com", "/X"),
            "http://nas.example.com/Api/X"
        );
        assert_eq!(
            api_url("https://nas.example.com", "/X"),
            "https://nas.example.com/Api/X"
        );
        assert_eq!(
            api_url("http://nas.example.com/", "/X"),
            "http://nas.example.com/Api/X"
        );
    }

    #[test]
    fn keeps_http_for_local_hosts() {
        assert_eq!(
            api_url("192.168.1.10:8080", "/X"),
            "http://192.168.1.10:8080/Api/X"
        );
        assert_eq!(
            api_url("localhost:5000", "/X"),
            "http://localhost:5000/Api/X"
        );
        assert_eq!(
            api_url("nas.local", "/X"),
            "http://nas.local/Api/X"
        );
        assert_eq!(
            api_url("[::1]:5000", "/X"),
            "http://[::1]:5000/Api/X"
        );
    }

    #[test]
    fn bind_keeps_explicit_scheme() {
        assert_eq!(bind_host("nas.example.com"), "nas.example.com");
        assert_eq!(bind_host(" nas.example.com:8443/ "), "nas.example.com:8443");
        assert_eq!(
            bind_host("https://nas.example.com/"),
            "https://nas.example.com"
        );
    }
}

#[cfg(test)]
mod auth_tests {
    use super::*;

    #[test]
    fn masks_tokens_phones_and_message_bodies() {
        let body = serde_json::json!({
            "accessToken": "secret-token",
            "refresh_token": "secret-refresh",
            "phoneNumber": "13800138000",
            "address": "13800138000",
            "content": "短信正文或便签内容",
            "name": "普通文件名.txt"
        });
        let masked = mask_value(body);
        assert_eq!(masked["accessToken"], "***");
        assert_eq!(masked["refresh_token"], "***");
        assert_eq!(masked["phoneNumber"], "***");
        assert_eq!(masked["address"], "***");
        assert_eq!(masked["content"], "***");
        assert_eq!(masked["name"], "普通文件名.txt");

        let query = log_query(&[
            ("accessToken", "secret".to_string()),
            ("keyword", "abc".to_string()),
        ]);
        assert!(query.contains("accessToken=***"));
        assert!(query.contains("keyword=abc"));
    }

    #[test]
    fn classifies_auth_failures() {
        assert!(matches!(
            auth_error(CODE_UNAUTHORIZED),
            Some(AppError::Unauthorized(_))
        ));
        assert!(matches!(
            auth_error(CODE_FORBIDDEN),
            Some(AppError::Unauthorized(_))
        ));
        assert!(auth_error(500).is_none());

        assert!(matches!(
            status_error(reqwest::StatusCode::UNAUTHORIZED, ""),
            AppError::Unauthorized(_)
        ));
        assert!(matches!(
            status_error(reqwest::StatusCode::INTERNAL_SERVER_ERROR, "boom"),
            AppError::Http(_)
        ));
        assert!(matches!(
            envelope_error(CODE_FORBIDDEN, None, Some("无权限".to_string())),
            AppError::Unauthorized(_)
        ));
        assert!(matches!(envelope_error(500, None, None), AppError::Api(_)));

        // 状态键优先来自 state 字段，兼容旧版服务端直接放在 message 中
        let error = envelope_error(
            500,
            Some("api.state.photo.album.duplicate".into()),
            Some("已存在相同名称的相册！".into()),
        );
        assert_eq!(error.state(), Some("api.state.photo.album.duplicate"));
        // 兜底文本保留：状态键缺失译文时前端仍可展示
        assert_eq!(error.to_string(), "接口错误: 已存在相同名称的相册！");
        let error = envelope_error(
            500,
            None,
            Some("api.state.photo.detail.invalid".into()),
        );
        assert_eq!(error.state(), Some("api.state.photo.detail.invalid"));
        let error = envelope_error(CODE_UNAUTHORIZED, None, None);
        assert_eq!(error.state(), Some("api.state.unauthorized"));

        // 新契约：code 仅表达成功/失败，鉴权类信号由保留 state 决定
        assert!(matches!(
            envelope_error(1000, Some(API_STATE_UNAUTHORIZED.into()), None),
            AppError::Unauthorized(_)
        ));
        assert!(matches!(
            envelope_error(1000, None, Some(API_STATE_FORBIDDEN.into())),
            AppError::Unauthorized(_)
        ));
        assert!(matches!(
            envelope_error(CODE_UNAUTHORIZED, Some("api.state.photo.album.duplicate".into()), None),
            AppError::ApiState { .. }
        ));
    }

    #[test]
    fn missing_data_reports_state_key() {
        // 新契约：success=true 且 code=0 视为成功，缺失 data 时按状态键报错
        let envelope: ApiEnvelope<serde_json::Value> =
            serde_json::from_str(r#"{"success":true,"code":0,"message":"","data":null}"#).unwrap();
        let error = unwrap_envelope(envelope).unwrap_err();
        assert_eq!(error.state(), Some("api.state.response.data_missing"));

        // 旧契约：无 success 字段时按 code=200 兼容
        let empty: ApiEnvelope<serde_json::Value> =
            serde_json::from_str(r#"{"code":200,"data":{}}"#).unwrap();
        assert_eq!(unwrap_envelope(empty).unwrap(), serde_json::json!({}));
    }

    #[test]
    fn success_flag_decides_and_legacy_code_still_works() {
        // 新契约成功：code=0 + success=true
        let ok: ApiEnvelope<serde_json::Value> =
            serde_json::from_str(r#"{"success":true,"code":0,"data":{}}"#).unwrap();
        assert!(unwrap_envelope(ok).is_ok());

        // 新契约失败：success=false + 业务错误码
        let fail: ApiEnvelope<serde_json::Value> =
            serde_json::from_str(r#"{"success":false,"code":1000,"message":"拒绝"}"#).unwrap();
        let error = unwrap_envelope(fail).unwrap_err();
        assert_eq!(error.code(), "api");
        assert_eq!(error.state(), None);

        // success 优先于 code：旧服务端的 200 也可被显式标记失败
        let legacy_fail: ApiEnvelope<serde_json::Value> =
            serde_json::from_str(r#"{"success":false,"code":200}"#).unwrap();
        assert!(unwrap_envelope(legacy_fail).is_err());
    }

    #[test]
    fn root_dir_map_accepts_string_and_numeric_ids() {
        let value: serde_json::Value =
            serde_json::from_str(r#"{"public":"2137100048612331520","devices":"1","secret":2}"#)
                .unwrap();
        let map = de::string_map(value).unwrap();
        assert_eq!(
            map.get("public").map(String::as_str),
            Some("2137100048612331520")
        );
        assert_eq!(map.get("devices").map(String::as_str), Some("1"));
        assert_eq!(map.get("secret").map(String::as_str), Some("2"));
    }
}
