use super::{AppResult, PageResult, api_url, get_query, post_json};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};
use std::collections::HashMap as Map;

/// 服务端 Push 返回的同步结果，见 NasSyncResultEnum。
pub mod contact_result {
    pub const ACCEPTED: i32 = 1;
    pub const REJECTED: i32 = 2;
    pub const NOT_FOUND: i32 = 3;
}

fn deserialize_list<'de, D>(deserializer: D) -> Result<Vec<Map<String, String>>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    Ok(Option::<Vec<Map<String, String>>>::deserialize(deserializer)?.unwrap_or_default())
}

/// 上传联系人，字段遵循 SyncAppContactsDto 与原生 NasAppContactsDto 的线协议。
#[derive(Debug, Serialize)]
pub struct ContactPushDto {
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    pub res_id: String,
    pub name: String,
    pub first_name: String,
    pub middle_name: String,
    pub last_name: String,
    pub name_prefix: String,
    pub name_suffix: String,
    pub nickname: String,
    pub company: String,
    pub title: String,
    pub department: String,
    pub website: String,
    pub note: String,
    pub photo_uri: String,
    pub photo_thumb_uri: String,
    pub phones: Vec<Map<String, String>>,
    pub emails: Vec<Map<String, String>>,
    pub addresses: Vec<Map<String, String>>,
    /// 原生端使用 im_address，而服务端 C# DTO 属性名为 im_addresses。
    #[serde(rename = "im_address")]
    pub im_addresses: Vec<Map<String, String>>,
    pub dates: Vec<Map<String, String>>,
    pub source: String,
}

/// 服务端返回的联系人，同时兼容 snake_case、camelCase 与字符串 Long。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncContactDto {
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub id: i64,
    #[serde(alias = "nasId", deserialize_with = "super::de::i64_or_string")]
    pub nas_id: i64,
    #[serde(alias = "rowDelete", deserialize_with = "super::de::i64_or_string")]
    pub row_delete: i64,
    #[serde(alias = "modifyTime", deserialize_with = "super::de::i64_or_string")]
    pub modify_time: i64,
    #[serde(alias = "syncTime", deserialize_with = "super::de::i64_or_string")]
    pub sync_time: i64,
    #[serde(alias = "syncResult", deserialize_with = "super::de::i64_or_string")]
    pub sync_result: i64,
    #[serde(alias = "rowStatus", deserialize_with = "super::de::i64_or_string")]
    pub row_status: i64,
    #[serde(alias = "createTime", deserialize_with = "super::de::i64_or_string")]
    pub create_time: i64,
    #[serde(alias = "updateTime", deserialize_with = "super::de::i64_or_string")]
    pub update_time: i64,
    #[serde(alias = "resId")]
    pub res_id: Option<String>,
    pub name: String,
    #[serde(alias = "firstName")]
    pub first_name: Option<String>,
    #[serde(alias = "middleName")]
    pub middle_name: Option<String>,
    #[serde(alias = "lastName")]
    pub last_name: Option<String>,
    #[serde(alias = "namePrefix")]
    pub name_prefix: Option<String>,
    #[serde(alias = "nameSuffix")]
    pub name_suffix: Option<String>,
    pub nickname: Option<String>,
    pub company: Option<String>,
    pub title: Option<String>,
    pub department: Option<String>,
    pub website: Option<String>,
    pub note: Option<String>,
    #[serde(alias = "photoUri")]
    pub photo_uri: Option<String>,
    #[serde(alias = "photoThumbUri")]
    pub photo_thumb_uri: Option<String>,
    #[serde(default, deserialize_with = "deserialize_list")]
    pub phones: Vec<Map<String, String>>,
    #[serde(default, deserialize_with = "deserialize_list")]
    pub emails: Vec<Map<String, String>>,
    #[serde(default, deserialize_with = "deserialize_list")]
    pub addresses: Vec<Map<String, String>>,
    #[serde(
        default,
        alias = "im_address",
        alias = "imAddresses",
        alias = "imAddress",
        deserialize_with = "deserialize_list"
    )]
    pub im_addresses: Vec<Map<String, String>>,
    #[serde(default, deserialize_with = "deserialize_list")]
    pub dates: Vec<Map<String, String>>,
    pub source: Option<String>,
}

/// 增量拉取联系人：GET /NasSyncContacts/Pull。
pub async fn contact_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncContactDto>> {
    let url = api_url(&info.host, "/NasSyncContacts/Pull");
    let query = vec![
        ("time", time.to_string()),
        ("page", page.to_string()),
        ("limit", limit.to_string()),
    ];
    get_query(http, &url, &query, info).await
}

/// 上传单条联系人：POST /NasSyncContacts/Push。
pub async fn contact_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    contact: &ContactPushDto,
) -> AppResult<SyncContactDto> {
    let url = api_url(&info.host, "/NasSyncContacts/Push");
    post_json(http, &url, contact, Some(info)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_snake_case_and_native_im_address() {
        let dto: SyncContactDto = serde_json::from_str(
            r#"{
                "id":"11",
                "nas_id":"9001",
                "row_delete":"1",
                "modify_time":"1000",
                "sync_time":"2000",
                "sync_result":"1",
                "row_status":"1",
                "create_time":"10",
                "update_time":"20",
                "res_id":"system-1",
                "name":"原生联系人",
                "first_name":"名",
                "photo_thumb_uri":"content://thumb/1",
                "phones":[{"mobile":"13800000000"}],
                "emails":null,
                "im_address":[{"custom":"account"}]
            }"#,
        )
        .expect("deserialize snake contact");

        assert_eq!(dto.id, 11);
        assert_eq!(dto.nas_id, 9001);
        assert_eq!(dto.sync_time, 2000);
        assert_eq!(dto.sync_result, 1);
        assert!(dto.emails.is_empty());
        assert_eq!(dto.first_name.as_deref(), Some("名"));
        assert_eq!(
            dto.im_addresses[0].get("custom").map(String::as_str),
            Some("account")
        );
    }

    #[test]
    fn deserializes_camel_case_and_string_longs() {
        let dto: SyncContactDto = serde_json::from_str(
            r#"{
                "nasId":"9002",
                "rowDelete":"2",
                "modifyTime":"3000",
                "syncTime":"4000",
                "syncResult":"2",
                "rowStatus":"1",
                "createTime":"30",
                "updateTime":"40",
                "resId":"system-2",
                "firstName":"名",
                "middleName":"中",
                "lastName":"姓",
                "namePrefix":"Dr",
                "nameSuffix":"Jr",
                "photoUri":"content://photo/2",
                "photoThumbUri":"content://thumb/2",
                "imAddresses":[{"protocol":"id"}]
            }"#,
        )
        .expect("deserialize camel contact");

        assert_eq!(dto.nas_id, 9002);
        assert_eq!(dto.row_delete, 2);
        assert_eq!(dto.sync_time, 4000);
        assert_eq!(dto.update_time, 40);
        assert_eq!(dto.name_suffix.as_deref(), Some("Jr"));
        assert_eq!(dto.im_addresses.len(), 1);
    }

    #[test]
    fn push_uses_server_snake_case_and_native_im_address() {
        let payload = ContactPushDto {
            id: 1,
            nas_id: 2,
            row_delete: 1,
            modify_time: 3,
            sync_time: 4,
            sync_result: 0,
            row_status: 1,
            create_time: 5,
            update_time: 6,
            res_id: "res".to_string(),
            name: "联系人".to_string(),
            first_name: "名".to_string(),
            middle_name: String::new(),
            last_name: String::new(),
            name_prefix: String::new(),
            name_suffix: String::new(),
            nickname: String::new(),
            company: String::new(),
            title: String::new(),
            department: String::new(),
            website: String::new(),
            note: String::new(),
            photo_uri: String::new(),
            photo_thumb_uri: String::new(),
            phones: Vec::new(),
            emails: Vec::new(),
            addresses: Vec::new(),
            im_addresses: vec![Map::from([("custom".to_string(), "id".to_string())])],
            dates: Vec::new(),
            source: "nas".to_string(),
        };
        let value = serde_json::to_value(payload).expect("serialize push");
        assert_eq!(value["first_name"], "名");
        assert!(value.get("firstName").is_none());
        assert_eq!(value["im_address"][0]["custom"], "id");
        assert!(value.get("im_addresses").is_none());
        assert!(value.get("imAddresses").is_none());
    }
}
