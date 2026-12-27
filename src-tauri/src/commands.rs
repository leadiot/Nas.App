use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::state::AppState;
use std::future::Future;

mod app;
mod contacts;
mod discovery;
#[cfg(desktop)]
mod desktop;
mod file_meta;
mod file_types;
mod gtd;
mod home;
mod local;
mod mobile;
mod music;
mod notes;
mod otp;
mod photo;
mod remote;
mod sms;
mod sync;
mod ticker;

pub use app::*;
pub use contacts::*;
pub use discovery::*;
#[cfg(desktop)]
pub use desktop::*;
pub use file_meta::*;
pub use file_types::*;
pub use gtd::*;
pub use home::*;
pub use local::*;
pub use mobile::*;
pub use music::*;
pub use notes::*;
pub use otp::*;
pub use photo::*;
pub use remote::*;
pub use sms::*;
pub use sync::*;
pub use ticker::*;

/// 增量拉取的页数上限：服务端不认 time/page 参数时防止死循环。
pub(crate) const PULL_MAX_PAGES: u32 = 200;

/// 按固定时间锚点分页拉全：同一 sync_time 的记录超过一页也不会漏拉。
/// 全部应用成功后才返回新的水位与新增条数；超过页数上限时提前结束（保持原有行为）。
pub(crate) async fn pull_all<T, F, FutF, A, FutA, S>(
    anchor: i64,
    limit: u32,
    mut fetch: F,
    mut apply: A,
    sync_time: S,
    label: &str,
) -> AppResult<(i64, u32)>
where
    T: Clone,
    F: FnMut(u32) -> FutF,
    FutF: Future<Output = AppResult<crate::api::PageResult<T>>>,
    A: FnMut(T) -> FutA,
    FutA: Future<Output = AppResult<bool>>,
    S: Fn(&T) -> i64,
{
    let mut remote_time = anchor;
    let mut downloaded = 0u32;
    let mut page = 1;

    loop {
        let result = fetch(page).await?;
        let count = result.items.len();
        for item in result.items {
            let time = sync_time(&item);
            if time > remote_time {
                remote_time = time;
            }
            if apply(item).await? {
                downloaded += 1;
            }
        }

        if count < limit as usize {
            break;
        }
        page += 1;
        if page > PULL_MAX_PAGES {
            crate::logger::warn(
                label,
                format!("增量拉取超过 {PULL_MAX_PAGES} 页，本次提前结束"),
            );
            break;
        }
    }

    Ok((remote_time, downloaded))
}

/// 读取已绑定终端，未绑定或已过期时返回未授权错误。
fn require_terminal(state: &AppState) -> AppResult<TerminalInfo> {
    crate::session::load_cached(&state.data_dir)
        .filter(|info| info.is_bound())
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))
}

fn parse_id(id: &str) -> AppResult<i64> {
    parse_i64(id, "编号")
}

fn parse_ids(ids: &[String]) -> AppResult<Vec<i64>> {
    ids.iter().map(|id| parse_id(id)).collect()
}

fn parse_i64(text: &str, label: &str) -> AppResult<i64> {
    text.trim()
        .parse::<i64>()
        .map_err(|_| AppError::Api(format!("无效的{label}: {text}")))
}

/// 校验远端目录/文件名称。
fn normalize_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(AppError::Api("名称不能为空".to_string()));
    }
    if name.contains('/') || name.contains('\\') {
        return Err(AppError::Api("名称不能包含路径分隔符".to_string()));
    }

    Ok(name.to_string())
}
