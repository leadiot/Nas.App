use serde::ser::SerializeStruct;
use serde::{Serialize, Serializer};
use std::fmt;

#[derive(Debug)]
pub enum AppError {
    Config(String),
    Database(String),
    Http(String),
    /// 连接失败、超时、DNS 失败等「网络不可达」类错误。
    /// 与 `Http` 分开，供同步闸门与重试计数区分「网络断了」与「服务端拒绝」。
    Network(String),
    Api(String),
    /// 服务端业务拒绝：state 为机器可读状态键（api.state.*），message 为兜底文本（可为空）。
    ApiState { state: String, message: String },
    Unauthorized(String),
    Io(String),
    /// 启动阶段错误，文案直接面向用户，不加前缀。
    Startup(String),
    /// 调度侧主动结束目录循环（配置删除、禁用等），不是用户可见故障。
    Stopped,
    /// 切换到的是另一台服务端（serverId 不一致），需重新绑定。
    ServerMismatch(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Config(msg) => write!(f, "配置错误: {msg}"),
            AppError::Database(msg) => write!(f, "数据库错误: {msg}"),
            AppError::Http(msg) => write!(f, "网络错误: {msg}"),
            AppError::Network(msg) => write!(f, "网络错误: {msg}"),
            AppError::Api(msg) => write!(f, "接口错误: {msg}"),
            AppError::ApiState { state, message } => {
                if message.is_empty() {
                    write!(f, "接口错误: {state}")
                } else {
                    write!(f, "接口错误: {message}")
                }
            }
            AppError::Unauthorized(msg) => write!(f, "未授权: {msg}"),
            AppError::Io(msg) => write!(f, "IO 错误: {msg}"),
            AppError::Startup(msg) => write!(f, "{msg}"),
            AppError::Stopped => write!(f, "同步已停止"),
            AppError::ServerMismatch(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for AppError {}

impl AppError {
    /// 稳定错误码：前端据此区分可编程处理的错误（如 unauthorized 触发重新登录），
    /// 展示文案仍以 message 为准。
    pub fn code(&self) -> &'static str {
        match self {
            AppError::Config(_) => "config",
            AppError::Database(_) => "database",
            AppError::Http(_) => "http",
            AppError::Network(_) => "network",
            AppError::Api(_) | AppError::ApiState { .. } => "api",
            AppError::Unauthorized(_) => "unauthorized",
            AppError::Io(_) => "io",
            AppError::Startup(_) => "startup",
            AppError::Stopped => "stopped",
            AppError::ServerMismatch(_) => "serverMismatch",
        }
    }

    /// 由 reqwest 错误构造：连接失败 / 超时 / DNS 失败归为 `Network`，
    /// 其余（协议、重定向、解码等）仍按 `Http` 处理。
    pub fn from_reqwest(error: reqwest::Error) -> Self {
        if error.is_timeout() || error.is_connect() {
            AppError::Network(error.to_string())
        } else {
            AppError::Http(error.to_string())
        }
    }

    /// 是否为网络不可达类错误（网络通则多半可自行恢复）。
    pub fn is_network(&self) -> bool {
        matches!(self, AppError::Network(_))
    }

    /// 机器可读的业务状态键（api.state.*），供前端按当前语种渲染。
    /// 仅 Api / Unauthorized 可能携带，其余变体返回 None。
    pub fn state(&self) -> Option<&str> {
        match self {
            AppError::ApiState { state, .. } => {
                (!state.is_empty()).then(|| state.as_str())
            }
            AppError::Api(msg) | AppError::Unauthorized(msg) => msg
                .trim()
                .split_whitespace()
                .next()
                .filter(|s| s.starts_with(crate::api::API_STATE_PREFIX)),
            _ => None,
        }
    }

    /// IPC 序列化使用的用户可见兜底文案：不带中文前缀（前缀只用于本地日志与
    /// 可重试性判定）。前端优先按 state 翻译；该字段为空时由前端回退通用文案。
    fn user_message(&self) -> String {
        match self {
            AppError::ApiState { message, .. } => message.clone(),
            AppError::Api(msg) | AppError::Unauthorized(msg) => {
                if msg.trim().starts_with(crate::api::API_STATE_PREFIX) {
                    String::new()
                } else {
                    msg.clone()
                }
            }
            AppError::Config(msg)
            | AppError::Database(msg)
            | AppError::Http(msg)
            | AppError::Network(msg)
            | AppError::Io(msg)
            | AppError::Startup(msg)
            | AppError::ServerMismatch(msg) => msg.clone(),
            AppError::Stopped => String::new(),
        }
    }
}

/// 序列化为 { code, message, state }：code 为稳定错误种类（仅可编程分支，不参与
/// 业务结果判定）、state 供多语言渲染、message 为无前缀兜底文案。
impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut state = serializer.serialize_struct("AppError", 3)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.user_message())?;
        state.serialize_field("state", &self.state())?;
        state.end()
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        AppError::Io(value.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(value: serde_json::Error) -> Self {
        AppError::Config(value.to_string())
    }
}

impl From<sea_orm::DbErr> for AppError {
    fn from(value: sea_orm::DbErr) -> Self {
        AppError::Database(value.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_as_structured_error() {
        let value = serde_json::to_value(AppError::Unauthorized("登录状态已失效".into())).unwrap();
        assert_eq!(value["code"], "unauthorized");
        assert_eq!(value["message"], "登录状态已失效");

        let value = serde_json::to_value(AppError::Io("磁盘已满".into())).unwrap();
        assert_eq!(value["code"], "io");
        assert!(value["state"].is_null());

        let value = serde_json::to_value(AppError::Api("api.state.photo.album.duplicate".into()))
            .unwrap();
        assert_eq!(value["code"], "api");
        assert_eq!(value["state"], "api.state.photo.album.duplicate");
    }

    #[test]
    fn serializes_api_state_with_fallback_message() {
        let value = serde_json::to_value(AppError::ApiState {
            state: "api.state.sync.unknown_file_type".into(),
            message: "未知的文件类型：3".into(),
        })
        .unwrap();
        assert_eq!(value["code"], "api");
        assert_eq!(value["state"], "api.state.sync.unknown_file_type");
        assert_eq!(value["message"], "未知的文件类型：3");

        let value = serde_json::to_value(AppError::ApiState {
            state: "api.state.sync.unsupported_opt".into(),
            message: String::new(),
        })
        .unwrap();
        // 只有状态键、没有兜底文案时 message 为空，由前端按 state 翻译或回退通用文案
        assert_eq!(value["message"], "");
    }
}
