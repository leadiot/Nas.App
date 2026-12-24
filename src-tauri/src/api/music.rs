use super::{AppResult, PageResult};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 上传歌单使用的请求体，字段名与服务端 SyncAppMusicHeaderDto 保持一致（snake_case）。
#[derive(Debug, Serialize)]
pub struct MusicPushDto {
    /// 服务端用 id 判断新建/更新，因此填本地 nas_id。
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    pub name: String,
    /// 是否默认歌单，见 ScmBoolEnum。
    pub isdefault: i32,
    pub sort_order: i32,
}

/// 上传曲目使用的请求体，header_nas_id 由本地歌单的 nas_id 得到。
#[derive(Debug, Serialize)]
pub struct MusicDetailPushDto {
    pub id: i64,
    pub nas_id: i64,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
    pub sync_result: i32,
    pub row_status: i32,
    pub create_time: i64,
    pub update_time: i64,
    pub header_nas_id: i64,
    pub res_id: i64,
    pub name: String,
    pub local: i32,
    pub url: String,
    pub sort_order: i32,
}

/// 服务端返回的歌单，同时兼容 snake_case 与 camelCase 命名。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncMusicDto {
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
    pub name: String,
    #[serde(
        alias = "isDefault",
        alias = "is_default",
        deserialize_with = "super::de::i64_or_string"
    )]
    pub isdefault: i64,
    #[serde(alias = "sortOrder", deserialize_with = "super::de::i64_or_string")]
    pub sort_order: i64,
}

/// 服务端返回的曲目。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncMusicDetailDto {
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
    #[serde(alias = "headerNasId", deserialize_with = "super::de::i64_or_string")]
    pub header_nas_id: i64,
    #[serde(alias = "resId", deserialize_with = "super::de::i64_or_string")]
    pub res_id: i64,
    pub name: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub local: i64,
    pub url: String,
    #[serde(alias = "sortOrder", deserialize_with = "super::de::i64_or_string")]
    pub sort_order: i64,
}

/// 增量拉取歌单：GET /NasSyncMusic/Pull。
pub async fn music_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncMusicDto>> {
    super::sync_pull(http, info, "/NasSyncMusic/Pull", time, page, limit).await
}

/// 上传单条歌单：POST /NasSyncMusic/Push。
pub async fn music_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    music: &MusicPushDto,
) -> AppResult<SyncMusicDto> {
    super::sync_push(http, info, "/NasSyncMusic/Push", music).await
}

/// 增量拉取曲目：GET /NasSyncMusicDetail/Pull。
pub async fn music_detail_pull(
    http: &reqwest::Client,
    info: &TerminalInfo,
    time: i64,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<SyncMusicDetailDto>> {
    super::sync_pull(http, info, "/NasSyncMusicDetail/Pull", time, page, limit).await
}

/// 上传单条曲目：POST /NasSyncMusicDetail/Push。
pub async fn music_detail_push(
    http: &reqwest::Client,
    info: &TerminalInfo,
    item: &MusicDetailPushDto,
) -> AppResult<SyncMusicDetailDto> {
    super::sync_push(http, info, "/NasSyncMusicDetail/Push", item).await
}

#[cfg(test)]
mod music_api_tests {
    use super::*;

    #[test]
    fn parses_camel_case_and_string_numbers() {
        let dto: SyncMusicDto = serde_json::from_str(
            r#"{"nasId":"7001","rowDelete":"1","syncTime":"1700000000000",
                "name":"我喜欢","isDefault":"2","sortOrder":3}"#,
        )
        .expect("parse header");
        assert_eq!(dto.nas_id, 7001);
        assert_eq!(dto.isdefault, 2);
        assert_eq!(dto.sort_order, 3);
        assert_eq!(dto.sync_time, 1_700_000_000_000);

        let item: SyncMusicDetailDto = serde_json::from_str(
            r#"{"nasId":7101,"headerNasId":"7001","resId":"8001","name":"曲目",
                "local":"1","url":"","sortOrder":"2"}"#,
        )
        .expect("parse detail");
        assert_eq!(item.header_nas_id, 7001);
        assert_eq!(item.res_id, 8001);
        assert_eq!(item.local, 1);
        assert_eq!(item.sort_order, 2);
    }
}
