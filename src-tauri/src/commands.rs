use crate::error::{AppError, AppResult};
use crate::session::TerminalInfo;
use crate::state::AppState;

mod app;
mod contacts;
mod gtd;
mod home;
mod local;
mod notes;
mod otp;
mod remote;
mod sms;
mod sync;
mod ticker;

pub use app::*;
pub use contacts::*;
pub use gtd::*;
pub use home::*;
pub use local::*;
pub use notes::*;
pub use otp::*;
pub use remote::*;
pub use sms::*;
pub use sync::*;
pub use ticker::*;

/// 增量拉取的页数上限：服务端不认 time/page 参数时防止死循环。
pub(crate) const PULL_MAX_PAGES: u32 = 200;

/// 读取已绑定终端，未绑定或已过期时返回未授权错误。
fn require_terminal(state: &AppState) -> AppResult<TerminalInfo> {
    crate::session::load_cached(&state.data_dir)
        .filter(|info| info.is_bound())
        .ok_or_else(|| AppError::Unauthorized("尚未绑定设备".to_string()))
}

fn parse_id(id: &str) -> AppResult<i64> {
    id.trim()
        .parse::<i64>()
        .map_err(|_| AppError::Api(format!("无效的编号: {id}")))
}

fn parse_ids(ids: &[String]) -> AppResult<Vec<i64>> {
    ids.iter()
        .map(|id| {
            id.trim()
                .parse::<i64>()
                .map_err(|_| AppError::Api(format!("无效的编号: {id}")))
        })
        .collect()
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
