//! 用户可维护的文件后缀 → kind 映射（复用服务端 scm_res_ext）。

use super::{api_url, get_query};
use crate::error::AppResult;
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct ResExtRule {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub kind: i64,
    pub codec: String,
    pub namec: String,
    pub mime: String,
    pub sign: String,
}

/// 服务端当前生效的后缀规则列表（尚未配置时返回空数组，客户端回退内置规则）。
pub async fn res_ext_rules(
    http: &reqwest::Client,
    info: &TerminalInfo,
) -> AppResult<Vec<ResExtRule>> {
    let url = api_url(&info.host, "/ScmResExt/List");
    get_query(http, &url, &[], info).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rule_list() {
        let rules: Vec<ResExtRule> = serde_json::from_str(
            r#"[{"id":"1","kind":41,"codec":"heic","namec":"HEIC 图片","mime":"image/heic","sign":""}]"#,
        )
        .unwrap();
        assert_eq!(rules.len(), 1);
        assert_eq!(rules[0].kind, 41);
        assert_eq!(rules[0].codec, "heic");
    }
}
