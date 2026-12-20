use super::{api_url, read_envelope, AppResult};
use crate::error::AppError;
use serde::Deserialize;

/// 服务端身份（免鉴权）。只含标识类信息，不含令牌或用户数据。
#[derive(Debug, Clone, Deserialize)]
pub struct ServerIdentity {
    #[serde(default)]
    pub server_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub protocol: i32,
}

/// 探测指定 host 的身份接口。host 形如 `192.168.1.10:9999` 或 `https://x:port`。
/// 使用传入的 client（扫描时是短超时 client），免鉴权 GET /Api/Server/Info。
pub async fn identity(http: &reqwest::Client, host: &str) -> AppResult<ServerIdentity> {
    let url = api_url(host, "/Server/Info");
    let response = http
        .get(&url)
        .send()
        .await
        .map_err(AppError::from_reqwest)?;
    read_envelope(response).await
}

/// 将身份响应解析为 server_id；空响应视为 non-NAS，返回空串。
pub fn server_id_of(identity: &ServerIdentity) -> String {
    identity.server_id.trim().to_string()
}

/// 校验身份协议版本：一期只接受 0（旧服务端隐式）或 1，更高版本视为不兼容。
pub fn protocol_supported(identity: &ServerIdentity) -> bool {
    identity.protocol <= 1
}
