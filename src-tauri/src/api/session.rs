use super::{
    api_url, build_authorization, get_json_value, log_request, post_json, read_envelope, AppError,
    AppResult, TOKEN_NAME,
};
use crate::platform;
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize)]
pub struct BindRequest {
    pub types: i32,
    pub codes: String,
    pub pass: String,
    pub mac: String,
    pub os: String,
    pub dn: String,
    pub dm: String,
}

#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct BindResult {
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub id: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub user_id: i64,
    pub user_codes: String,
    pub user_names: String,
    pub avatar: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub terminal_id: i64,
    pub terminal_codes: String,
    pub terminal_names: String,
    pub access_token: String,
    pub refresh_token: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub expires: i64,
    /// 服务端稳定标识；旧服务端不返回该字段，按空串兼容。
    #[serde(default)]
    pub server_id: String,
}

#[derive(Debug, Deserialize)]
struct InitFolder {
    /// 兼容数字/字符串两种雪花 id 序列化方式
    #[serde(default)]
    id: serde_json::Value,
    #[serde(default)]
    name: String,
}

impl InitFolder {
    fn id_text(&self) -> String {
        match &self.id {
            serde_json::Value::String(text) => text.clone(),
            serde_json::Value::Number(number) => number.to_string(),
            _ => String::new(),
        }
    }
}

#[derive(Debug, Serialize)]
struct RefreshRequest {
    // 与原客户端一致，按字符串提交
    terminal_id: String,
    access_token: String,
    refresh_token: String,
}

/// 设备绑定：POST /Terminal/Bind
pub async fn bind(
    http: &reqwest::Client,
    host: &str,
    codes: &str,
    pass: &str,
) -> AppResult<TerminalInfo> {
    let body = BindRequest {
        types: platform::client_type(),
        codes: codes.trim().to_string(),
        pass: pass.to_string(),
        mac: platform::mac_address(),
        os: platform::os_info(),
        dn: platform::device_name(),
        dm: String::new(),
    };

    let url = api_url(host, "/Terminal/Bind");
    let result: BindResult = post_json(http, &url, &body, None).await?;

    Ok(TerminalInfo::from_bind(host, result))
}

/// 初始化目录：POST /NasFolder/Init（空表单）
pub async fn init_folders(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<Vec<(String, String)>> {
    let url = api_url(&info.host, "/NasFolder/Init");
    log_request("POST", &url, Some(info), "");
    let response = http
        .post(url)
        .header(TOKEN_NAME, build_authorization(info))
        .header(reqwest::header::CONTENT_LENGTH, "0")
        .form(&std::collections::HashMap::<String, String>::new())
        .send()
        .await
        .map_err(AppError::from_reqwest)?;

    let folders: Vec<InitFolder> = read_envelope(response).await?;

    Ok(folders
        .into_iter()
        .map(|item| (item.name.clone(), item.id_text()))
        .filter(|(name, id)| !name.is_empty() && !id.is_empty())
        .collect())
}

/// 服务端登记的同步目录配置（nas_cfg_folder）。
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct SyncFolderConfig {
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub id: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub res_id: i64,
    pub name: String,
    pub local_path: String,
    pub remote_path: String,
    /// 以下为服务端完整配置中的可选字段，旧接口只返回基础字段时按 0 处理，
    /// 恢复目录时据此推断节点与同步方向。
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub remote_node: i64,
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub sync: i64,
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub inc: i64,
    /// 冲突策略，见 NasCssEnum：2 保留本地、3 保留远端、4 智能。
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub css: i64,
    /// 删除策略，见 NasDssEnum：1 跳过、2 逻辑删除、3 物理删除。
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub dss: i64,
    /// 周期类型 / 数值 / 单位，见 ScmFeqTypeEnum 与 ScmFeqUomEnum。
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub feq_type: i64,
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub feq_qty: i64,
    #[serde(alias = "feqUnit", default, deserialize_with = "super::de::i64_or_string")]
    pub feq_unit: i64,
    /// 保留天数，对应本地 keep_days。
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub days: i64,
    /// 服务端仅作备份的规则文本，旧服务端返回空串。
    #[serde(default)]
    pub rules: String,
    #[serde(default, deserialize_with = "super::de::i64_or_string")]
    pub rules_version: i64,
}

/// 查询当前终端已登记的同步目录：GET /NasFolder/Folder
pub async fn list_sync_folder_configs(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<Vec<SyncFolderConfig>> {
    let url = api_url(&info.host, "/NasFolder/Folder");
    let value = get_json_value(http, &url, info).await?;
    let items = match value {
        serde_json::Value::Array(items) => items,
        serde_json::Value::Null => Vec::new(),
        other => vec![other],
    };

    items
        .into_iter()
        .map(|item| {
            serde_json::from_value(item)
                .map_err(|e| AppError::Api(format!("同步目录配置解析失败: {e}")))
        })
        .collect()
}

/// 新增或更新同步目录，由服务端分配编号并解析远端根目录：POST /NasFolder/Folder
pub async fn save_sync_folder_config(
    http: &reqwest::Client,
    info: &TerminalInfo,
    body: &serde_json::Value,
) -> AppResult<SyncFolderConfig> {
    let url = api_url(&info.host, "/NasFolder/Folder");
    let value: serde_json::Value = post_json(http, &url, body, Some(info)).await?;
    serde_json::from_value(value)
        .map_err(|e| AppError::Api(format!("同步目录保存结果解析失败: {e}")))
}

/// 备份单个目录的规则文本；服务端按 folder_id 写入规则文件，并返回最终版本。
pub async fn save_sync_rules(
    http: &reqwest::Client,
    info: &TerminalInfo,
    folder: &crate::db::nas_cfg_folder::Model,
    rules_text: &str,
    version: i64,
) -> AppResult<i64> {
    let url = api_url(&info.host, "/NasFolder/Rules");
    let payload = serde_json::json!({
        "folder_id": folder.id,
        "rules": rules_text,
        "rules_version": version,
    });
    let value: serde_json::Value = post_json(http, &url, &payload, Some(info)).await?;
    Ok(parse_rules_version(&value, version))
}

/// 服务端 Long 字段默认序列化为字符串；兼容数字与字符串两种响应。
fn parse_rules_version(value: &serde_json::Value, fallback: i64) -> i64 {
    value
        .get("rules_version")
        .and_then(|item| {
            item.as_i64()
                .or_else(|| item.as_str().and_then(|text| text.trim().parse::<i64>().ok()))
        })
        .unwrap_or(fallback)
}

/// 刷新令牌：POST /Terminal/Refresh
pub async fn refresh(http: &reqwest::Client, info: &TerminalInfo) -> AppResult<TerminalInfo> {
    let body = RefreshRequest {
        terminal_id: info.terminal_id.to_string(),
        access_token: info.access_token.clone(),
        refresh_token: info.refresh_token.clone(),
    };

    let url = api_url(&info.host, "/Terminal/Refresh");
    let result: BindResult = post_json(http, &url, &body, None).await?;

    let mut next = info.clone();
    next.access_token = result.access_token;
    next.refresh_token = result.refresh_token;
    next.apply_expires(result.expires);
    next.mark_verified();
    // 存量客户端补写 serverId：本地为空且服务端返回时写入，非空时不覆盖。
    if next.server_id.is_empty() && !result.server_id.is_empty() {
        next.server_id = result.server_id;
    }

    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sync_folder_config_accepts_string_rules_version() {
        let config: SyncFolderConfig = serde_json::from_value(serde_json::json!({
            "id": "2133834053365927936",
            "name": "test",
            "local_path": "D:/test",
            "remote_path": "/Public/test",
            "rules": "*.json",
            "rules_version": "9"
        }))
        .unwrap();
        assert_eq!(config.rules_version, 9);
    }

    #[test]
    fn parse_rules_version_accepts_string_and_number() {
        assert_eq!(
            parse_rules_version(&serde_json::json!({ "rules_version": "10" }), 9),
            10
        );
        assert_eq!(
            parse_rules_version(&serde_json::json!({ "rules_version": 11 }), 9),
            11
        );
        assert_eq!(
            parse_rules_version(&serde_json::json!({ "rules_version": null }), 9),
            9
        );
    }
}
