/// 便签 / 待办 / 联系人 / 短信 / 令牌的同步状态标记形状一致，统一生成标记函数。
/// `handle` 传各自模块的 DONE 常量（多数用 note_handle::DONE，待办用 gtd_sync::DONE）。
macro_rules! sync_mark_fns {
    (
        entity: $entity:ident,
        failure: $failure:ident,
        terminal: $terminal:ident,
        done: $done:ident,
        handle: $handle:expr $(,)?
    ) => {
        /// 网络或未知结果失败时保留待同步状态，等待下次重试。
        pub async fn $failure(
            conn: &DatabaseConnection,
            id: i64,
            message: &str,
        ) -> Result<(), DbErr> {
            let Some(existing) = $entity::Entity::find_by_id(id).one(conn).await? else {
                return Ok(());
            };

            let mut model: $entity::ActiveModel = existing.into();
            model.sync_result = Set(result::FAILURE);
            model.sync_message = Set(message.to_string());
            model.update(conn).await?;

            Ok(())
        }

        /// 服务端明确拒绝且不应重试的失败（如 NOT_FOUND），与原生端一样结束待同步状态。
        pub async fn $terminal(
            conn: &DatabaseConnection,
            id: i64,
            message: &str,
        ) -> Result<(), DbErr> {
            let Some(existing) = $entity::Entity::find_by_id(id).one(conn).await? else {
                return Ok(());
            };

            let mut model: $entity::ActiveModel = existing.into();
            model.sync_handle = Set($handle);
            model.sync_result = Set(result::FAILURE);
            model.sync_message = Set(message.to_string());
            model.update(conn).await?;

            Ok(())
        }

        /// 上传成功：写回服务端编号、同步时间与结果。
        pub async fn $done(
            conn: &DatabaseConnection,
            id: i64,
            nas_id: i64,
            sync_time: i64,
            message: &str,
        ) -> Result<(), DbErr> {
            let Some(existing) = $entity::Entity::find_by_id(id).one(conn).await? else {
                return Ok(());
            };

            let mut model: $entity::ActiveModel = existing.into();
            model.nas_id = Set(nas_id);
            model.sync_time = Set(sync_time);
            model.sync_handle = Set($handle);
            model.sync_result = Set(result::SUCCESS);
            model.sync_message = Set(message.to_string());
            model.update(conn).await?;

            Ok(())
        }
    };
    (
        entity: $entity:ident,
        failure: $failure:ident,
        done: $done:ident,
        handle: $handle:expr $(,)?
    ) => {
        /// 网络或未知结果失败时保留待同步状态，等待下次重试。
        pub async fn $failure(
            conn: &DatabaseConnection,
            id: i64,
            message: &str,
        ) -> Result<(), DbErr> {
            let Some(existing) = $entity::Entity::find_by_id(id).one(conn).await? else {
                return Ok(());
            };

            let mut model: $entity::ActiveModel = existing.into();
            model.sync_result = Set(result::FAILURE);
            model.sync_message = Set(message.to_string());
            model.update(conn).await?;

            Ok(())
        }

        /// 上传成功：写回服务端编号、同步时间与结果。
        pub async fn $done(
            conn: &DatabaseConnection,
            id: i64,
            nas_id: i64,
            sync_time: i64,
            message: &str,
        ) -> Result<(), DbErr> {
            let Some(existing) = $entity::Entity::find_by_id(id).one(conn).await? else {
                return Ok(());
            };

            let mut model: $entity::ActiveModel = existing.into();
            model.nas_id = Set(nas_id);
            model.sync_time = Set(sync_time);
            model.sync_handle = Set($handle);
            model.sync_result = Set(result::SUCCESS);
            model.sync_message = Set(message.to_string());
            model.update(conn).await?;

            Ok(())
        }
    };
}

mod contacts;
mod entities;
mod folders;
mod gtd;
mod home;
mod media;
mod music;
mod notes;
mod otp;
mod quick_entries;
mod rules;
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
pub use music::*;
pub use notes::*;
pub use otp::*;
pub use quick_entries::*;
pub use rules::*;
pub use schema::*;
pub use settings::*;
pub use sms::*;
pub use sync_log::*;

/// 与旧库一致的雪花风格编号，保证 id > 1000。
///
/// 微秒时间戳在批量写入时可能相同，这里用全局单调递增兜底，避免主键冲突。
fn next_id() -> i64 {
    static LAST_ID: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);
    let now = chrono::Utc::now().timestamp_micros();
    let mut last = LAST_ID.load(std::sync::atomic::Ordering::Relaxed);
    loop {
        let next = now.max(last.saturating_add(1));
        match LAST_ID.compare_exchange_weak(
            last,
            next,
            std::sync::atomic::Ordering::Relaxed,
            std::sync::atomic::Ordering::Relaxed,
        ) {
            Ok(_) => return next,
            Err(current) => last = current,
        }
    }
}

pub fn now_millis() -> i64 {
    chrono::Utc::now().timestamp_millis()
}
