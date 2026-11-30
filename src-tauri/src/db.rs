mod contacts;
mod entities;
mod folders;
mod gtd;
mod home;
mod media;
mod notes;
mod otp;
mod schema;
mod settings;
mod sms;
mod sync_log;

pub use contacts::*;
pub use entities::*;
pub use folders::*;
pub use gtd::*;
pub use home::*;
pub use media::*;
pub use notes::*;
pub use otp::*;
pub use schema::*;
pub use settings::*;
pub use sms::*;
pub use sync_log::*;

/// 与旧库一致的雪花风格编号，保证 id > 1000。
fn next_id() -> i64 {
    chrono::Utc::now().timestamp_micros()
}

pub fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
