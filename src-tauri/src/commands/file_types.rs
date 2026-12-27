use crate::api;
use crate::error::AppResult;
use crate::state::AppState;

use super::require_terminal;

/// 拉取用户维护的后缀 → 文件类型规则（来自服务端 scm_res_ext）。
/// 离线时降级到本地快照并返回 stale=true，不阻塞启动。
#[tauri::command]
pub async fn res_ext_rules(
    state: tauri::State<'_, AppState>,
) -> AppResult<api::ResExtRulesResult> {
    let info = require_terminal(state.inner())?;
    api::res_ext_rules(&state.http, &info).await
}

/// 登出时清除规则缓存与离线快照，避免串用上一台服务端的规则。
#[tauri::command]
pub fn res_ext_rules_clear() {
    api::file_types::clear_cache();
}
