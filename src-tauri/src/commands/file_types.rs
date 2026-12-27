use crate::api;
use crate::error::AppResult;
use crate::state::AppState;

use super::require_terminal;

/// 拉取用户维护的后缀 → 文件类型规则（来自服务端 scm_res_ext）。
#[tauri::command]
pub async fn res_ext_rules(state: tauri::State<'_, AppState>) -> AppResult<Vec<api::ResExtRule>> {
    let info = require_terminal(state.inner())?;
    api::res_ext_rules(&state.http, &info).await
}
