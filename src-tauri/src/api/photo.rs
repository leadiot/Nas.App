//! 相册强类型服务端契约：分组、图片、自建相册与解析筛选。
//! 响应字段为 snake_case，Long/时间戳可能为字符串，统一由 super::de 兼容。

use super::{
    api_url, delete_ok, get_query, list_doc_files, post_json_ok, put_json_ok, PageResult,
};
use crate::error::{AppResult, AppError};
use crate::session::TerminalInfo;
use serde::{Deserialize, Serialize};

/// 分组维度，与前端 photo.* Tab 一一对应。
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum PhotoGroupKind {
    Date,
    Location,
    Tag,
    Album,
    FaceGroup,
}

impl PhotoGroupKind {
    fn pages_path(self) -> &'static str {
        match self {
            Self::Date => "/NasDocImageDate/Pages",
            Self::Location => "/NasDocImageLocation/Pages",
            Self::Tag => "/NasResTag/Pages",
            Self::Album => "/NasAppPhotoHeader/Pages",
            Self::FaceGroup => "/NasDocImageFaceGroup/Pages",
        }
    }

    fn images_path(self) -> &'static str {
        match self {
            Self::Date => "/NasDocImageDate/Images",
            Self::Location => "/NasDocImageLocation/Images",
            Self::Tag => "/NasResFileTag/Files",
            Self::Album => "/NasAppPhotoHeader/Images",
            Self::FaceGroup => "/NasDocImageFaceGroup/Images",
        }
    }

    /// 演示服务与本地源码的 /Images 过滤参数不一致时的回退参数名。
    fn fallback_param(self) -> &'static str {
        match self {
            Self::Date => "date",
            Self::Location => "key",
            Self::Tag => "name",
            Self::Album => "name",
            Self::FaceGroup => "name",
        }
    }
}

/// 分组卡片条目。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PhotoGroupItem {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    pub date: String,
    #[serde(alias = "name")]
    pub namec: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub qty: i64,
    #[serde(alias = "face_id", deserialize_with = "super::de::text")]
    pub face_id: String,
    pub cover: String,
    #[serde(alias = "cover_res_id", deserialize_with = "super::de::text")]
    pub cover_res_id: String,
    #[serde(rename = "type", deserialize_with = "super::de::i64_or_string")]
    pub group_type: i64,
}

/// 图片分析条目（NasDocImageDvo）。`id` 是分析记录主键，预览/删除/分享必须用 `res_id`。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PhotoItem {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    #[serde(alias = "res_id", deserialize_with = "super::de::text")]
    pub res_id: String,
    #[serde(alias = "dir_id", deserialize_with = "super::de::text")]
    pub dir_id: String,
    pub path: String,
    pub name: String,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub size: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub width: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub height: i64,
    #[serde(alias = "shoot_time", deserialize_with = "super::de::i64_or_string")]
    pub shoot_time: i64,
    #[serde(alias = "shoot_date")]
    pub shoot_date: String,
    #[serde(alias = "create_date")]
    pub create_date: String,
    #[serde(alias = "exif_json")]
    pub exif_json: String,
    #[serde(alias = "face_count", deserialize_with = "super::de::i64_or_string")]
    pub face_count: i64,
    #[serde(alias = "color_count", deserialize_with = "super::de::i64_or_string")]
    pub color_count: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub handle: i64,
    #[serde(deserialize_with = "super::de::i64_or_string")]
    pub result: i64,
    #[serde(alias = "error_message")]
    pub error_message: String,
    pub country: String,
    pub province: String,
    pub city: String,
    pub address: String,
    pub location: String,
    #[serde(alias = "location_id", deserialize_with = "super::de::text")]
    pub location_id: String,
    #[serde(deserialize_with = "super::de::f64_or_string")]
    pub lng: f64,
    #[serde(deserialize_with = "super::de::f64_or_string")]
    pub lat: f64,
    #[serde(alias = "update_time", deserialize_with = "super::de::i64_or_string")]
    pub update_time: i64,
    #[serde(alias = "update_times")]
    pub update_times: String,
    #[serde(alias = "create_time", deserialize_with = "super::de::i64_or_string")]
    pub create_time: i64,
}

/// 智能筛选参数（映射 /NasDocImage/Pages 的 SearchRequest）。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PhotoSearchFilter {
    pub cat: Option<String>,
    pub cat_id: Option<String>,
    pub colors: Option<String>,
    pub formats: Option<String>,
    pub ratios: Option<String>,
    pub from_size: Option<i64>,
    pub to_size: Option<i64>,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub key: Option<String>,
    pub prop: Option<String>,
    pub order: Option<String>,
    pub page: Option<u32>,
    pub limit: Option<u32>,
}

/// 判断物理路径是否属于私密空间。按路径段精确匹配，避免把 Secretary 等目录误判。
pub fn is_secret_path(path: &str) -> bool {
    path.split(['\\', '/'])
        .any(|segment| segment.eq_ignore_ascii_case("secret"))
}

/// 剔除私密空间图片，并修正缺失 res_id 的条目（防止误用分析记录 id）。
pub fn visible_photos(page: PageResult<PhotoItem>) -> PageResult<PhotoItem> {
    PageResult {
        items: page
            .items
            .into_iter()
            .filter(|item| !is_secret_path(&item.path) && !item.res_id.is_empty())
            .collect(),
        total_items: page.total_items,
        total_pages: page.total_pages,
    }
}

/// 拉取分组卡片列表。
pub async fn photo_groups(
    http: &reqwest::Client,
    info: &TerminalInfo,
    group: PhotoGroupKind,
    page: u32,
    limit: u32,
    key: &str,
) -> AppResult<PageResult<PhotoGroupItem>> {
    let url = api_url(&info.host, group.pages_path());
    let mut query = vec![("page", page.to_string()), ("limit", limit.to_string())];
    let key = key.trim();
    if !key.is_empty() {
        query.push(("key", key.to_string()));
    }

    get_query(http, &url, &query, info).await
}

/// 拉取分组内图片。先按 id 查询；空结果时按 date / name 回退，兼容两种服务端口径。
pub async fn photo_group_images(
    http: &reqwest::Client,
    info: &TerminalInfo,
    group: PhotoGroupKind,
    id: &str,
    fallback_value: &str,
    page: u32,
    limit: u32,
) -> AppResult<PageResult<PhotoItem>> {
    let base = vec![("page", page.to_string()), ("limit", limit.to_string())];

    // 标签分组优先走文件级关联表，服务端未就绪时回退图片分析标签（只读）。
    if group == PhotoGroupKind::Tag {
        let tag_url = api_url(&info.host, group.images_path());
        let mut tag_query = base.clone();
        tag_query.push(("tagId", id.to_string()));
        tag_query.push(("kind", "41".to_string()));
        if let Ok(result) = get_query::<PageResult<PhotoItem>>(http, &tag_url, &tag_query, info).await
        {
            return Ok(visible_photos(result));
        }
        let legacy_url = api_url(&info.host, "/NasDocImageTag/Images");
        let mut legacy_query = base.clone();
        legacy_query.push(("id", id.to_string()));
        return Ok(visible_photos(
            get_query(http, &legacy_url, &legacy_query, info).await?,
        ));
    }

    let url = api_url(&info.host, group.images_path());
    let mut by_id = base.clone();
    by_id.push(("id", id.to_string()));
    let first: PageResult<PhotoItem> = get_query(http, &url, &by_id, info).await?;
    if !first.items.is_empty() || fallback_value.trim().is_empty() {
        return Ok(visible_photos(first));
    }

    let mut by_name = base;
    by_name.push((group.fallback_param(), fallback_value.to_string()));
    Ok(visible_photos(get_query(http, &url, &by_name, info).await?))
}

/// 全部照片：复用文档库 `opt=2&kind=41`，映射为统一的 PhotoItem 结构。
pub async fn photo_all_images(
    http: &reqwest::Client,
    info: &TerminalInfo,
    page: u32,
    limit: u32,
    key: &str,
) -> AppResult<PageResult<PhotoItem>> {
    let files = list_doc_files(http, info, 41, "0", page, limit, key).await?;
    Ok(PageResult {
        items: files
            .items
            .into_iter()
            .filter(|file| !is_secret_path(&file.path))
            .map(|file| PhotoItem {
                id: file.id.clone(),
                res_id: file.id,
                dir_id: file.dir_id,
                path: file.path,
                name: file.name,
                size: file.size,
                update_time: file.modify_time,
                update_times: file.modify_times,
                create_time: file.create_time,
                ..Default::default()
            })
            .collect(),
        total_items: files.total_items,
        total_pages: files.total_pages,
    })
}

/// 智能筛选：直接透传 /NasDocImage/Pages 的现成参数。
pub async fn photo_search(
    http: &reqwest::Client,
    info: &TerminalInfo,
    filter: &PhotoSearchFilter,
) -> AppResult<PageResult<PhotoItem>> {
    let url = api_url(&info.host, "/NasDocImage/Pages");
    let mut query = Vec::new();
    let mut push_str = |key: &'static str, value: &Option<String>| {
        if let Some(text) = value.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            query.push((key, text.to_string()));
        }
    };
    push_str("cat", &filter.cat);
    push_str("cat_id", &filter.cat_id);
    push_str("colors", &filter.colors);
    push_str("formats", &filter.formats);
    push_str("ratios", &filter.ratios);
    push_str("start_date", &filter.start_date);
    push_str("end_date", &filter.end_date);
    push_str("key", &filter.key);
    push_str("prop", &filter.prop);
    push_str("order", &filter.order);

    let mut push_i64 = |key: &'static str, value: Option<i64>| {
        if let Some(num) = value {
            query.push((key, num.to_string()));
        }
    };
    push_i64("from_size", filter.from_size);
    push_i64("to_size", filter.to_size);

    query.push(("page", filter.page.unwrap_or(1).max(1).to_string()));
    query.push(("limit", filter.limit.unwrap_or(30).clamp(1, 100).to_string()));

    Ok(visible_photos(get_query(http, &url, &query, info).await?))
}

/// 网络请求体默认 snake_case，不使用 camelCase 转换。
#[derive(Debug, Serialize)]
struct AlbumName {
    namec: String,
}

#[derive(Debug, Serialize)]
struct AlbumRename {
    id: String,
    namec: String,
}

/// 服务端 NasAppPhotoDetailDto 字段为 snake_case，且 MVC 未启用下划线命名策略，
/// 故请求体必须原样发送 header_id / res_id，否则会被绑定为 0 而静默写入错误关联。
#[derive(Debug, Serialize)]
struct AlbumAdd {
    header_id: String,
    res_id: String,
    namec: String,
}

/// 新建自建相册。
pub async fn photo_album_create(
    http: &reqwest::Client,
    info: &TerminalInfo,
    namec: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasAppPhotoHeader");
    post_json_ok(http, &url, &AlbumName { namec: namec.to_string() }, info).await
}

/// 相册更名。
pub async fn photo_album_rename(
    http: &reqwest::Client,
    info: &TerminalInfo,
    id: &str,
    namec: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasAppPhotoHeader");
    put_json_ok(
        http,
        &url,
        &AlbumRename {
            id: id.to_string(),
            namec: namec.to_string(),
        },
        info,
    )
    .await
}

/// 删除相册（只删相册记录，不动原文件）。
pub async fn photo_album_delete(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[String],
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasAppPhotoHeader");
    delete_ok(http, &url, &[("ids", ids.join(","))], info).await
}

/// 加入相册；namec 为服务端必填参数。
pub async fn photo_album_add(
    http: &reqwest::Client,
    info: &TerminalInfo,
    header_id: &str,
    res_id: &str,
    namec: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasAppPhotoDetail");
    post_json_ok(
        http,
        &url,
        &AlbumAdd {
            header_id: header_id.to_string(),
            res_id: res_id.to_string(),
            namec: namec.to_string(),
        },
        info,
    )
    .await
}

/// 相册关联明细（用于按 res_id 反查 detail.id）。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PhotoAlbumDetail {
    #[serde(deserialize_with = "super::de::text")]
    pub id: String,
    #[serde(alias = "header_id", deserialize_with = "super::de::text")]
    pub header_id: String,
    #[serde(alias = "res_id", deserialize_with = "super::de::text")]
    pub res_id: String,
    #[serde(alias = "namec")]
    pub namec: String,
}

/// 查询指定相册的关联明细。
pub async fn photo_album_details(
    http: &reqwest::Client,
    info: &TerminalInfo,
    header_id: &str,
) -> AppResult<Vec<PhotoAlbumDetail>> {
    let url = api_url(&info.host, "/NasAppPhotoDetail/List");
    get_query(http, &url, &[("header_id", header_id.to_string())], info).await
}

/// 移出相册（只删关联，不删原文件）。ids 为 detail.id。
pub async fn photo_album_remove(
    http: &reqwest::Client,
    info: &TerminalInfo,
    ids: &[String],
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasAppPhotoDetail");
    delete_ok(http, &url, &[("ids", ids.join(","))], info).await
}

/// 按 res_id 移出相册：先反查关联明细 id 再删除，避免把分析记录主键误当 detail.id。
pub async fn photo_album_remove_res(
    http: &reqwest::Client,
    info: &TerminalInfo,
    header_id: &str,
    res_ids: &[String],
) -> AppResult<()> {
    let details = photo_album_details(http, info, header_id).await?;
    let ids: Vec<String> = details
        .into_iter()
        .filter(|detail| res_ids.contains(&detail.res_id))
        .map(|detail| detail.id)
        .collect();
    if ids.is_empty() {
        return Ok(());
    }

    photo_album_remove(http, info, &ids).await
}

/// 人像分组重命名。
pub async fn photo_face_group_rename(
    http: &reqwest::Client,
    info: &TerminalInfo,
    id: &str,
    namec: &str,
) -> AppResult<()> {
    let url = api_url(&info.host, "/NasDocImageFaceGroup");
    put_json_ok(
        http,
        &url,
        &AlbumRename {
            id: id.to_string(),
            namec: namec.to_string(),
        },
        info,
    )
    .await
}

/// 图片分析产生的只读自动标签（ nas_doc_image_tag ）。
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PhotoAutoTagItem {
    #[serde(alias = "namec")]
    pub namec: String,
}

/// 按分析记录 id 读取自动标签；服务端未就绪时返回空列表，不阻塞详情展示。
pub async fn photo_auto_tags(
    http: &reqwest::Client,
    info: &TerminalInfo,
    image_id: &str,
) -> AppResult<Vec<String>> {
    let image_id = image_id.trim();
    if image_id.is_empty() {
        return Ok(Vec::new());
    }
    let url = api_url(&info.host, &format!("/NasDocImageTag/image/{image_id}"));
    let items: Vec<PhotoAutoTagItem> = get_query(http, &url, &[], info)
        .await
        .unwrap_or_default();
    Ok(items
        .into_iter()
        .map(|item| item.namec.trim().to_string())
        .filter(|name| !name.is_empty())
        .collect())
}

/// 校验写操作名称；只返回状态键，由前端按当前语种渲染。
pub fn validate_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 64 {
        return Err(AppError::Api(format!("{}invalid_name", super::API_STATE_PREFIX)));
    }
    Ok(name.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_group_and_image_snake_case() {
        let groups: PageResult<PhotoGroupItem> = serde_json::from_str(
            r#"{"totalPages":"1","totalItems":"1","items":[{"date":"2026-12","qty":19,"id":"2136961539889041408"}],"id":"0"}"#,
        )
        .unwrap();
        assert_eq!(groups.total_items, 1);
        assert_eq!(groups.items[0].date, "2026-12");
        assert_eq!(groups.items[0].qty, 19);
        assert_eq!(groups.items[0].id, "2136961539889041408");

        let images: PageResult<PhotoItem> = serde_json::from_str(
            r#"{"totalItems":"19","totalPages":"10","items":[{"id":"2136961539738046464","res_id":"2136961539666743296","path":"D:\\C-SCM\\Nas\\Net\\data\\nas\\X0001030\\Devices\\T\\11.jpeg","lng":0.0,"lat":0.0,"shoot_time":"0","handle":4,"result":2}]}"#,
        )
        .unwrap();
        assert_eq!(images.items[0].res_id, "2136961539666743296");
        assert_eq!(images.items[0].handle, 4);
        assert_eq!(images.items[0].lng, 0.0);
    }

    #[test]
    fn excludes_secret_space_by_path_segment() {
        assert!(is_secret_path(
            r"D:\C-SCM\Nas\Net\data\nas\X0001030\Secret\T200\a.jpg"
        ));
        assert!(is_secret_path("/data/nas/Secret/a.jpg"));
        assert!(!is_secret_path(
            r"D:\C-SCM\Nas\Net\data\nas\X0001030\Devices\T200\Secretary\a.jpg"
        ));
        assert!(!is_secret_path(""));
    }

    #[test]
    fn album_add_body_uses_server_snake_case_keys() {
        let body = serde_json::to_value(AlbumAdd {
            header_id: "1001".into(),
            res_id: "2002".into(),
            namec: "旅行".into(),
        })
        .unwrap();
        assert_eq!(body["header_id"], "1001");
        assert_eq!(body["res_id"], "2002");
        assert_eq!(body["namec"], "旅行");
        assert!(body.get("headerId").is_none());
        assert!(body.get("resId").is_none());
    }

    #[test]
    fn parses_face_group_face_id() {
        let groups: PageResult<PhotoGroupItem> = serde_json::from_str(
            r#"{"totalItems":"1","totalPages":"1","items":[{"id":"1","namec":"张三","qty":3,"face_id":"2136961539889041408"}]}"#,
        )
        .unwrap();
        assert_eq!(groups.items[0].face_id, "2136961539889041408");
        assert_eq!(groups.items[0].namec, "张三");
    }

    #[test]
    fn parses_location_cover_and_photo_location_id() {
        let groups: PageResult<PhotoGroupItem> = serde_json::from_str(
            r#"{"totalItems":"1","totalPages":"1","items":[{"id":"42","namec":"杭州西湖附近","qty":8,"cover_res_id":"2136961539889041408"}]}"#,
        )
        .unwrap();
        assert_eq!(groups.items[0].cover_res_id, "2136961539889041408");

        let images: PageResult<PhotoItem> = serde_json::from_str(
            r#"{"totalItems":"1","totalPages":"1","items":[{"id":"1","res_id":"2","location":"杭州西湖附近","location_id":"42"}]}"#,
        )
        .unwrap();
        assert_eq!(images.items[0].location_id, "42");
        let js = serde_json::to_value(&images.items[0]).unwrap();
        assert_eq!(js["locationId"], "42");
        assert_eq!(js["location"], "杭州西湖附近");
    }

    #[test]
    fn group_paths_cover_all_dimensions() {
        assert_eq!(PhotoGroupKind::Date.images_path(), "/NasDocImageDate/Images");
        assert_eq!(PhotoGroupKind::Date.fallback_param(), "date");
        assert_eq!(PhotoGroupKind::Location.pages_path(), "/NasDocImageLocation/Pages");
        assert_eq!(PhotoGroupKind::Location.images_path(), "/NasDocImageLocation/Images");
        assert_eq!(PhotoGroupKind::Location.fallback_param(), "key");
        assert_eq!(PhotoGroupKind::Tag.images_path(), "/NasResFileTag/Files");
        assert_eq!(PhotoGroupKind::Album.pages_path(), "/NasAppPhotoHeader/Pages");
        assert_eq!(PhotoGroupKind::FaceGroup.fallback_param(), "name");
    }
}
