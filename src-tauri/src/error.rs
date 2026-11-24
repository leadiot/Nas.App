use serde::{Serialize, Serializer};
use std::fmt;

#[derive(Debug)]
pub enum AppError {
    Config(String),
    Database(String),
    Http(String),
    Api(String),
    Unauthorized(String),
    Io(String),
    /// 启动阶段错误，文案直接面向用户，不加前缀。
    Startup(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Config(msg) => write!(f, "配置错误: {msg}"),
            AppError::Database(msg) => write!(f, "数据库错误: {msg}"),
            AppError::Http(msg) => write!(f, "网络错误: {msg}"),
            AppError::Api(msg) => write!(f, "接口错误: {msg}"),
            AppError::Unauthorized(msg) => write!(f, "未授权: {msg}"),
            AppError::Io(msg) => write!(f, "IO 错误: {msg}"),
            AppError::Startup(msg) => write!(f, "{msg}"),
        }
    }
}

impl std::error::Error for AppError {}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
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
