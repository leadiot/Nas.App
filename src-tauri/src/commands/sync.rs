use crate::api;
use crate::error::{AppError, AppResult};
use crate::state::AppState;
use crate::sync::model::{
    boolean, css, direction, dss, frequency, handle, kind, opt, remote_node, result, row_status,
    source, sync_mode, MAX_FEQ_QTY,
};
use crate::sync::rules::{LegacyRules, RuleSet};
use serde::{Deserialize, Serialize};
use sea_orm::{ColumnTrait, EntityTrait, QueryFilter, QueryOrder};
use std::path::Path;

use super::{parse_id, parse_i64, parse_ids, require_terminal};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFolder {
    /// 雪花编号按字符串返回，避免前端精度丢失。
    pub id: String,
    pub name: String,
    pub local_path: String,
    pub remote_node: i32,
    pub remote_path: String,
    pub sync: i32,
    pub inc: i32,
    pub css: i32,
    pub dss: i32,
    pub feq_type: i32,
    pub feq_qty: i32,
    pub feq_unit: i32,
    pub auto_clean: i32,
    pub keep_days: i32,
    pub include_all: i32,
    pub include_cats: Vec<i32>,
    pub include_exts: Vec<String>,
    pub include_docs: Vec<String>,
    pub include_dirs: Vec<String>,
    pub exclude_cats: Vec<i32>,
    pub exclude_exts: Vec<String>,
    pub exclude_docs: Vec<String>,
    pub exclude_dirs: Vec<String>,
    pub min_size: i64,
    pub max_size: i64,
    pub rules: String,
    pub rules_version: i64,
    pub enabled: bool,
}

fn decode_json_list<T: serde::de::DeserializeOwned>(text: &Option<String>) -> Vec<T> {
    text.as_deref()
        .and_then(|value| serde_json::from_str::<Vec<T>>(value).ok())
        .unwrap_or_default()
}

fn encode_json_list<T: Serialize>(items: &[T]) -> Option<String> {
    if items.is_empty() {
        None
    } else {
        serde_json::to_string(items).ok()
    }
}

/// 去掉目录结尾的多余分隔符，但保留盘符根 `D:\` 与 Unix 根 `/`。
fn normalize_local_path(raw: &str) -> String {
    let path = raw.trim();
    let trimmed = path.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return if path.starts_with('/') {
            "/".to_string()
        } else {
            path.to_string()
        };
    }
    if cfg!(windows)
        && trimmed.len() == 2
        && trimmed.as_bytes()[0].is_ascii_alphabetic()
        && trimmed.as_bytes()[1] == b':'
    {
        return format!("{trimmed}\\");
    }
    trimmed.to_string()
}

/// 目录包含关系比较用的统一键，避免 `D:\` 被截成 `D:` 后误判。
fn local_path_key(path: &str) -> String {
    let normalized = normalize_local_path(path).to_lowercase();
    if normalized.ends_with('\\') || normalized.ends_with('/') {
        normalized
    } else {
        format!("{normalized}{}", std::path::MAIN_SEPARATOR)
    }
}

impl From<crate::db::nas_cfg_folder::Model> for SyncFolder {
    fn from(model: crate::db::nas_cfg_folder::Model) -> Self {
        SyncFolder {
            id: model.id.to_string(),
            name: model.name,
            local_path: model.local_path,
            remote_node: model.remote_node,
            remote_path: model.remote_path,
            sync: model.sync,
            inc: model.inc,
            css: model.css,
            dss: model.dss,
            feq_type: model.feq_type,
            feq_qty: model.feq_qty,
            feq_unit: model.feq_unit,
            auto_clean: model.auto_clean,
            keep_days: model.keep_days,
            include_all: model.include_all,
            include_cats: decode_json_list(&model.include_cats),
            include_exts: decode_json_list(&model.include_exts),
            include_docs: decode_json_list(&model.include_docs),
            include_dirs: decode_json_list(&model.include_dirs),
            exclude_cats: decode_json_list(&model.exclude_cats),
            exclude_exts: decode_json_list(&model.exclude_exts),
            exclude_docs: decode_json_list(&model.exclude_docs),
            exclude_dirs: decode_json_list(&model.exclude_dirs),
            min_size: model.min_size,
            max_size: model.max_size,
            rules: String::new(),
            rules_version: model.rules_version,
            // 与旧库一致：row_status 1 为启用，2 为禁用。
            enabled: model.row_status == row_status::ENABLED,
        }
    }
}

/// 前端提交的目录配置，字段与旧库 nas_cfg_folder 一一对应。
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SyncFolderInput {
    pub id: Option<String>,
    /// 新建时的初始运行状态（仅新建生效，默认未运行）：批量添加传 STOPPED，表示建好但等用户确认后再启动。
    pub watch: Option<i32>,
    pub name: String,
    pub local_path: String,
    pub remote_node: i32,
    pub remote_path: String,
    pub sync: i32,
    pub inc: i32,
    pub css: i32,
    pub dss: i32,
    pub feq_type: i32,
    pub feq_qty: i32,
    pub feq_unit: i32,
    pub auto_clean: i32,
    pub keep_days: i32,
    pub include_all: i32,
    pub include_cats: Vec<i32>,
    pub include_exts: Vec<String>,
    pub include_docs: Vec<String>,
    pub include_dirs: Vec<String>,
    pub exclude_cats: Vec<i32>,
    pub exclude_exts: Vec<String>,
    pub exclude_docs: Vec<String>,
    pub exclude_dirs: Vec<String>,
    pub min_size: i64,
    pub max_size: i64,
}

/// 允许同步的远端节点：设备 / 私密 / 公共。
const SYNC_NODES: [i32; 3] = [
    remote_node::DEVICE,
    remote_node::SECRET,
    remote_node::PUBLIC,
];

/// 允许包含的文件分类：图像 / 音频 / 视频 / 办公文档 / 归档文件。
const FILE_CATS: [i32; 5] = [
    kind::IMAGE,
    kind::AUDIO,
    kind::VIDEO,
    kind::OFFICE,
    kind::ARCHIVE,
];

fn normalize_remote_path(path: &str) -> String {
    let segments: Vec<&str> = path
        .split('/')
        .map(str::trim)
        .filter(|part| !part.is_empty() && *part != "." && *part != "..")
        .collect();

    if segments.is_empty() {
        "/".to_string()
    } else {
        format!("/{}", segments.join("/"))
    }
}

/// 与旧客户端 ChangeNativePath 一致，按节点生成默认远端路径。
fn default_remote_path(node: i32, terminal_codes: &str, name: &str) -> String {
    let codes = terminal_codes.trim().trim_matches('/');
    match node {
        remote_node::SECRET => format!("/Secret/{name}"),
        remote_node::PUBLIC => format!("/Public/{name}"),
        _ => {
            if codes.is_empty() {
                format!("/Devices/{name}")
            } else {
                format!("/Devices/{codes}/{name}")
            }
        }
    }
}

fn normalize_exts(items: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let ext = if item.starts_with('.') {
            item.to_string()
        } else {
            format!(".{item}")
        };
        if !result.contains(&ext) {
            result.push(ext);
        }
    }

    result
}

fn normalize_docs(items: &[String], exclude: bool) -> Vec<String> {
    let mut result = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        // 与旧客户端一致：排除规则忽略 * 和 /，包含规则忽略 * 和 ?。
        if item == "*" || (exclude && item == "/") || (!exclude && item == "?") {
            continue;
        }
        if !result.contains(&item.to_string()) {
            result.push(item.to_string());
        }
    }

    result
}

fn normalize_dirs(items: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for item in items {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }

        let mut dir = item.to_string();
        if !dir.starts_with('\\') {
            dir.insert(0, '\\');
        }
        if !dir.ends_with('\\') {
            dir.push('\\');
        }
        if dir == "\\*\\" || dir == "\\?\\" {
            continue;
        }
        if !result.contains(&dir) {
            result.push(dir);
        }
    }

    result
}

fn normalize_bool(value: i32) -> i32 {
    if value == boolean::YES {
        boolean::YES
    } else {
        boolean::NO
    }
}

/// 分页后的目录映射。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFolderPage {
    pub items: Vec<SyncFolder>,
    pub total: i64,
}

/// 分页后的同步任务状态。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncStatusPage {
    pub items: Vec<crate::sync::FolderStatus>,
    pub total: i64,
}

/// limit 为 0 时返回全部，便于下拉选项等场景复用同一命令。
fn page_slice<T>(rows: Vec<T>, page: Option<u32>, limit: Option<u32>) -> Vec<T> {
    let limit = limit.unwrap_or(0) as usize;
    if limit == 0 {
        return rows;
    }

    let page = page.unwrap_or(1).max(1) as usize;
    rows.into_iter().skip((page - 1) * limit).take(limit).collect()
}

/// 列出本地目录映射。
#[tauri::command]
pub async fn sync_folder_list(
    state: tauri::State<'_, AppState>,
    page: Option<u32>,
    limit: Option<u32>,
) -> AppResult<SyncFolderPage> {
    let info = require_terminal(state.inner())?;
    let rows = crate::db::list_sync_folders(&state.db, info.terminal_id).await?;
    let total = rows.len() as i64;
    let mut items: Vec<SyncFolder> = page_slice(rows, page, limit)
        .into_iter()
        .map(SyncFolder::from)
        .collect();
    for item in &mut items {
        if let Ok(id) = item.id.parse::<i64>() {
            item.rules = crate::db::rules_text(&state.db, id)
                .await
                .unwrap_or_default();
        }
    }

    Ok(SyncFolderPage { items, total })
}

/// 同步文件列表里的一行，编号统一按字符串返回。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncFile {
    pub id: String,
    pub dir_id: String,
    pub name: String,
    /// 本地虚拟路径（`nas:/` 开头），预览时由前端拼成真实本地路径。
    pub path: String,
    /// 10 目录 / 20 文件。
    pub file_type: i32,
    pub kind: i32,
    pub size: i64,
    pub modify_time: i64,
}

/// 同步文件列表：读取本地资源台账 `nas_res_file`，不遍历文件系统。
/// 目录层级由 `dir_id` 表达（根为 1），软删除记录不参与展示。
#[tauri::command]
pub async fn sync_file_list(
    state: tauri::State<'_, AppState>,
    folder_id: String,
    dir_id: Option<String>,
    keyword: Option<String>,
) -> AppResult<Vec<SyncFile>> {
    let folder_id = parse_id(&folder_id)?;
    // 目录编号由调用方传入，同步目录根层固定为 1。
    let dir_id = match dir_id.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() => parse_i64(text, "目录")?,
        _ => crate::sync::model::NORMAL_ID,
    };
    // 1 表示根层：子记录的 dir_id 指向根记录自身的编号，
    // 而根记录上的 dir_id=1 只是它自己的占位值，不能直接拿来查子项。
    let dir_id = if dir_id > crate::sync::model::NORMAL_ID {
        dir_id
    } else {
        match crate::db::get_root_res(&state.db, folder_id).await? {
            Some(root) => root.id,
            // 尚未同步过，没有台账可展示。
            None => return Ok(Vec::new()),
        }
    };

    let mut query = crate::db::nas_res_file::Entity::find()
        .filter(crate::db::nas_res_file::Column::FolderId.eq(folder_id))
        .filter(crate::db::nas_res_file::Column::DirId.eq(dir_id))
        .filter(crate::db::nas_res_file::Column::IsDelete.eq(0));
    if let Some(keyword) = keyword
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        query = query.filter(crate::db::nas_res_file::Column::Name.like(format!("%{keyword}%")));
    }

    let rows = query
        // 目录（10）排在文件（20）前面，同级再按名称升序。
        .order_by_asc(crate::db::nas_res_file::Column::FileType)
        .order_by_asc(crate::db::nas_res_file::Column::Name)
        .all(&state.db)
        .await?;

    Ok(rows
        .into_iter()
        .map(|row| SyncFile {
            id: row.id.to_string(),
            dir_id: row.dir_id.to_string(),
            name: row.name,
            path: row.path,
            file_type: row.file_type,
            kind: row.kind,
            size: row.size,
            modify_time: row.modify_time,
        })
        .collect())
}

/// 新增或更新目录映射，返回记录编号。
#[tauri::command]
pub async fn sync_folder_save(
    state: tauri::State<'_, AppState>,
    input: SyncFolderInput,
) -> AppResult<String> {
    let info = require_terminal(state.inner())?;

    let local_path = normalize_local_path(&input.local_path);
    if local_path.is_empty() {
        return Err(AppError::Api("请选择本地目录".to_string()));
    }
    // 相册数据源以 media:// 标识，指向 MediaStore 而不是文件目录。
    let media_source = crate::sync::media::is_media_path(&local_path);
    if !media_source && !Path::new(&local_path).is_dir() {
        return Err(AppError::Api(format!("本地目录不存在: {local_path}")));
    }

    if !SYNC_NODES.contains(&input.remote_node) {
        return Err(AppError::Api(format!("不支持的远端节点: {}", input.remote_node)));
    }
    if !(sync_mode::UPLOAD..=sync_mode::BOTH).contains(&input.sync) {
        return Err(AppError::Api("请选择同步方向".to_string()));
    }
    if media_source && input.sync != sync_mode::UPLOAD {
        return Err(AppError::Api("相册备份仅支持上传方向".to_string()));
    }
    let feq = frequency::normalize(input.feq_type, input.feq_qty, input.feq_unit).map_err(|err| {
        AppError::Api(match err {
            frequency::Error::Type => "不支持的周期类型".to_string(),
            frequency::Error::Qty => format!("周期数量需在 1 到 {MAX_FEQ_QTY} 之间"),
            frequency::Error::Unit => "请选择周期单位".to_string(),
        })
    })?;
    if !(boolean::NO..=boolean::YES).contains(&input.inc) {
        return Err(AppError::Api("请选择同步策略".to_string()));
    }
    if matches!(input.sync, sync_mode::DOWNLOAD | sync_mode::BOTH)
        && !(dss::SKIP..=dss::PHYSICAL).contains(&input.dss)
    {
        return Err(AppError::Api("请选择删除策略".to_string()));
    }

    let mut name = input.name.trim().to_string();
    if name.is_empty() && media_source {
        name = "系统相册".to_string();
    }
    if name.is_empty() {
        name = Path::new(&local_path)
            .file_name()
            .map(|item| item.to_string_lossy().to_string())
            .filter(|item| !item.is_empty())
            .unwrap_or_else(|| local_path.clone());
    }

    let id = input.id.as_deref().map(parse_id).transpose()?;
    let rows = crate::db::list_sync_folders(&state.db, info.terminal_id).await?;

    // 本地目录不能相互包含，避免同一批文件被重复同步。
    let current = local_path_key(&local_path);
    for row in &rows {
        if Some(row.id) == id {
            continue;
        }
        let other = local_path_key(&row.local_path);
        if current.starts_with(&other) || other.starts_with(&current) {
            return Err(AppError::Api("已存在相同的本地路径".to_string()));
        }
    }

    // 名称重复时追加序号，与旧客户端行为一致。
    let base_name = name.clone();
    let mut index = 1;
    while rows
        .iter()
        .any(|row| Some(row.id) != id && row.name == name)
    {
        name = format!("{base_name}({index})");
        index += 1;
    }

    let mut remote_path = normalize_remote_path(&input.remote_path);
    if remote_path == "/" {
        remote_path = default_remote_path(input.remote_node, &info.terminal_codes, &name);
    }

    let include_all_input = normalize_bool(input.include_all);
    let include_cats: Vec<i32> = {
        let mut cats = Vec::new();
        for cat in &input.include_cats {
            if FILE_CATS.contains(cat) && !cats.contains(cat) {
                cats.push(*cat);
            }
        }
        cats
    };
    let include_exts = normalize_exts(&input.include_exts);
    if include_all_input != boolean::YES && include_cats.is_empty() && include_exts.is_empty() {
        return Err(AppError::Api("请选择包含文件类型".to_string()));
    }

    let include_docs = normalize_docs(&input.include_docs, false);
    let include_dirs = normalize_dirs(&input.include_dirs);
    let exclude_cats: Vec<i32> = {
        let mut cats = Vec::new();
        for cat in &input.exclude_cats {
            if FILE_CATS.contains(cat) && !cats.contains(cat) {
                cats.push(*cat);
            }
        }
        cats
    };
    let exclude_exts = normalize_exts(&input.exclude_exts);
    let exclude_docs = normalize_docs(&input.exclude_docs, true);
    let exclude_dirs = normalize_dirs(&input.exclude_dirs);

    // 旧字段只在本次保存里作为迁移输入；规则表是之后的唯一规则源。
    let legacy = LegacyRules {
        include_all: include_all_input,
        include_cats: encode_json_list(&include_cats),
        include_exts: encode_json_list(&include_exts),
        include_docs: encode_json_list(&include_docs),
        include_dirs: encode_json_list(&include_dirs),
        exclude_cats: encode_json_list(&exclude_cats),
        exclude_exts: encode_json_list(&exclude_exts),
        exclude_docs: encode_json_list(&exclude_docs),
        exclude_dirs: encode_json_list(&exclude_dirs),
    };
    let legacy_rules = legacy
        .has_any_value()
        .then(|| legacy.to_text())
        .filter(|text| !text.is_empty());
    let include_all = boolean::YES;

    // 目录以服务端登记为准：保存时登记配置，并取回服务端编号与远端根目录。
    let configs = api::list_sync_folder_configs(&state.http, &info).await?;
    let existing = id
        .and_then(|local| configs.iter().find(|item| item.id == local))
        .or_else(|| {
            configs.iter().find(|item| {
                item.remote_path.trim_end_matches('/') == remote_path.trim_end_matches('/')
            })
        });

    let mut payload = serde_json::json!({
        "name": name,
        "local_path": local_path,
        "remote_node": input.remote_node,
        "remote_path": remote_path,
        "sync": input.sync,
        "inc": input.inc,
        "css": input.css,
        "dss": input.dss,
        "feq_type": feq.feq_type,
        "feq_qty": feq.feq_qty,
        "feq_unit": feq.feq_unit,
        "days": input.keep_days.clamp(0, 365),
        "include_all": include_all,
        "include_cats": [],
        "include_exts": [],
        "include_docs": [],
        "include_dirs": [],
        "exclude_cats": [],
        "exclude_exts": [],
        "exclude_docs": [],
        "exclude_dirs": [],
        "min_size": input.min_size.max(0),
        "max_size": input.max_size.max(0),
        "res_id": existing.map(|item| item.res_id).unwrap_or(0),
        "row_status": row_status::ENABLED,
    });
    if let Some(item) = existing {
        payload["id"] = serde_json::json!(item.id);
    }

    let saved_config = api::save_sync_folder_config(&state.http, &info, &payload).await?;
    if saved_config.id <= 0 {
        return Err(AppError::Api("服务端未返回目录编号".to_string()));
    }
    if let Some(local) = id {
        if local != saved_config.id {
            crate::db::adopt_sync_folder_ids(
                &state.db,
                local,
                saved_config.id,
                saved_config.res_id,
            )
            .await?;
        }
    }

    let saved = crate::db::save_sync_folder(
        &state.db,
        info.terminal_id,
        crate::db::SyncFolderInput {
            id: Some(saved_config.id),
            watch: input.watch,
            res_id: saved_config.res_id,
            name,
            local_path,
            remote_node: input.remote_node,
            remote_path,
            sync: input.sync,
            inc: input.inc,
            css: input.css,
            dss: input.dss,
            feq_type: feq.feq_type,
            feq_qty: feq.feq_qty,
            feq_unit: feq.feq_unit,
            auto_clean: normalize_bool(input.auto_clean),
            keep_days: input.keep_days.clamp(0, 365),
            include_all,
            include_cats: None,
            include_exts: None,
            include_docs: None,
            include_dirs: None,
            exclude_cats: None,
            exclude_exts: None,
            exclude_docs: None,
            exclude_dirs: None,
            min_size: input.min_size.max(0),
            max_size: input.max_size.max(0),
        },
    )
    .await?;

    if let Some(text) = legacy_rules {
        let patterns = text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .map(str::to_string)
            .collect();
        crate::db::replace_rules(&state.db, saved, patterns).await?;
    } else {
        crate::db::clear_legacy_fields(&state.db, saved).await?;
    }

    Ok(saved.to_string())
}

/// 常用目录候选：名称用于展示与远端路径，path 为设备上真实存在的目录。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommonFolderCandidate {
    pub name: String,
    pub path: String,
}

/// 常用目录及其在设备上可能的目录名，顺序与原生客户端一致。
const COMMON_DIR_ALIASES: [(&str, &[&str]); 8] = [
    ("DCIM", &["DCIM"]),
    ("Documents", &["Documents"]),
    ("Videos", &["Movies", "Videos"]),
    ("Music", &["Music"]),
    ("Pictures", &["Pictures"]),
    ("Sounds", &["Sounds"]),
    ("Recording", &["Recordings", "Recording"]),
    ("Download", &["Download", "Downloads"]),
];

fn dir_key(path: &str) -> String {
    path.trim()
        .replace('\\', "/")
        .trim_end_matches('/')
        .to_lowercase()
}

/// 列出可一键添加的常用目录：仅包含真实存在且尚未配置同步的目录。
#[tauri::command]
pub async fn sync_common_folder_candidates(
    state: tauri::State<'_, AppState>,
) -> AppResult<Vec<CommonFolderCandidate>> {
    let info = require_terminal(state.inner())?;
    let existing = crate::db::list_sync_folders(&state.db, info.terminal_id).await?;
    let configured: std::collections::HashSet<String> = existing
        .iter()
        .map(|row| dir_key(&row.local_path))
        .collect();

    let home = crate::local_fs::home();
    let mut candidates = Vec::new();
    for (name, aliases) in COMMON_DIR_ALIASES {
        let path = aliases
            .iter()
            .map(|alias| Path::new(&home).join(alias))
            .find(|path| path.is_dir());
        let Some(path) = path else {
            continue;
        };

        let path = path.to_string_lossy().to_string();
        if configured.contains(&dir_key(&path)) {
            continue;
        }
        candidates.push(CommonFolderCandidate {
            name: name.to_string(),
            path,
        });
    }

    Ok(candidates)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRestoreResult {
    pub restored: usize,
    pub skipped: usize,
}

/// 恢复时的远端节点：优先用服务端返回值，缺失时按远端路径前缀推断。
fn restore_node(config: &api::SyncFolderConfig) -> i32 {
    if matches!(config.remote_node, 4 | 6 | 7) {
        return config.remote_node as i32;
    }

    let path = config.remote_path.trim();
    if path.starts_with("/Public") {
        7
    } else if path.starts_with("/Secret") {
        6
    } else {
        4
    }
}

/// 从服务端恢复的策略字段：只接受合法枚举值，缺失（0）或异常时回退默认，
/// 避免旧服务端 / 非法数据把本机配置写成无法编辑保存的值。
struct RestoredPolicy {
    css: i32,
    dss: i32,
    feq_type: i32,
    feq_qty: i32,
    feq_unit: i32,
    auto_clean: i32,
    keep_days: i32,
}

fn restore_policy(config: &api::SyncFolderConfig) -> RestoredPolicy {
    let css = if (css::LOCAL_FIRST as i64..=css::SMART as i64).contains(&config.css) {
        config.css as i32
    } else {
        css::SMART
    };
    let dss = if (dss::SKIP as i64..=dss::PHYSICAL as i64).contains(&config.dss) {
        config.dss as i32
    } else {
        dss::SKIP
    };
    // 与保存目录共用同一套频次校验口径；非法或定时参数不完整时回退实时。
    let feq = frequency::restore(config.feq_type, config.feq_qty, config.feq_unit);
    let keep_days = config.days.clamp(0, 365) as i32;
    RestoredPolicy {
        css,
        dss,
        feq_type: feq.feq_type,
        feq_qty: feq.feq_qty,
        feq_unit: feq.feq_unit,
        // 服务端 days > 0 即表示启用本地保留期限；同步引擎并不因 auto_clean 删除文件，
        // 这里用于让编辑界面显示并允许修改恢复出来的保留天数。
        auto_clean: if keep_days > 0 {
            boolean::YES
        } else {
            boolean::NO
        },
        keep_days,
    }
}

/// 从服务端恢复本机同步目录配置。
///
/// 与原生一致：跳过字段不完整和本机已存在的配置，恢复后保持未运行状态，
/// 由用户逐项确认方向后再启动，避免恢复即触发上传或下载。
#[tauri::command]
pub async fn sync_folder_restore(
    state: tauri::State<'_, AppState>,
) -> AppResult<SyncRestoreResult> {
    let info = require_terminal(state.inner())?;
    let configs = api::list_sync_folder_configs(&state.http, &info).await?;
    if configs.is_empty() {
        return Err(AppError::Api("服务端没有可恢复的同步目录".to_string()));
    }

    let local = crate::db::list_sync_folders(&state.db, info.terminal_id).await?;
    let existing: std::collections::HashSet<i64> = local.iter().map(|row| row.id).collect();

    let mut restored = 0;
    let mut skipped = 0;
    for config in configs {
        if config.name.trim().is_empty()
            || config.local_path.trim().is_empty()
            || config.remote_path.trim().is_empty()
            || existing.contains(&config.id)
        {
            skipped += 1;
            continue;
        }

        // 先算节点、策略与规则：下面的字面量会按字段移动 config，不能再整体借用。
        let remote_node = restore_node(&config);
        let policy = restore_policy(&config);
        let rules = config
            .rules
            .lines()
            .map(|line| line.to_string())
            .collect::<Vec<_>>();
        let rules_version = config.rules_version;
        let restored_id = config.id;
        crate::db::save_sync_folder(
            &state.db,
            info.terminal_id,
            crate::db::SyncFolderInput {
                id: Some(config.id),
                // 恢复的目录一律先落为已停止：巡检只跳过停止 / 暂停的目录，写入初值可避免被抢跑。
                watch: Some(crate::sync::model::watch::STOPPED),
                res_id: config.res_id,
                name: config.name,
                local_path: config.local_path,
                remote_node,
                remote_path: config.remote_path,
                // 服务端未返回方向时按备份场景默认仅上传。
                sync: if (1..=3).contains(&config.sync) {
                    config.sync as i32
                } else {
                    crate::sync::model::sync_mode::UPLOAD
                },
                inc: if config.inc == 1 { 1 } else { 2 },
                css: policy.css,
                dss: policy.dss,
                feq_type: policy.feq_type,
                feq_qty: policy.feq_qty,
                feq_unit: policy.feq_unit,
                auto_clean: policy.auto_clean,
                keep_days: policy.keep_days,
                include_all: crate::sync::model::boolean::YES,
                include_cats: None,
                include_exts: None,
                include_docs: None,
                include_dirs: None,
                exclude_cats: None,
                exclude_exts: None,
                exclude_docs: None,
                exclude_dirs: None,
                min_size: 0,
                max_size: 0,
            },
        )
        .await?;
        if !rules.is_empty() || rules_version > 0 {
            crate::db::restore_rules(&state.db, restored_id, rules, rules_version).await?;
        }
        // 覆盖已有行时插入初值不生效，这里再统一置一次：恢复的目录待用户确认方向后手动启动。
        crate::db::set_folder_watch(
            &state.db,
            config.id,
            crate::sync::model::watch::STOPPED,
        )
        .await?;
        restored += 1;
    }

    Ok(SyncRestoreResult { restored, skipped })
}

/// 启用或停用目录映射，并同步调整调度状态。
#[tauri::command]
pub async fn sync_folder_set_enabled(    state: tauri::State<'_, AppState>,
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    id: String,
    enabled: bool,
) -> AppResult<()> {
    let folder_id = parse_id(&id)?;
    crate::db::set_sync_folder_enabled(&state.db, folder_id, enabled).await?;
    if enabled {
        // 重新启用后立即恢复调度与文件侦听。
        engine.start(folder_id).await?;
    } else {
        engine.stop(folder_id).await?;
    }

    Ok(())
}

/// 删除目录映射。
#[tauri::command]
pub async fn sync_folder_delete(
    state: tauri::State<'_, AppState>,
    id: String,
) -> AppResult<()> {
    let folder_id = parse_id(&id)?;
    let folder = crate::db::get_sync_folder(&state.db, folder_id).await?;
    crate::db::delete_sync_folder(&state.db, folder_id).await?;
    // 配置移除后该 root 再无清理触发点，主动清除其保底副本，避免永久残留。
    if let Some(folder) = folder {
        let root = crate::sync::paths::native_root(&folder.local_path);
        crate::sync::download::purge_folder_nas(&root).await;
    }

    Ok(())
}

/// 同步日志列表项，编号类字段按字符串返回，避免前端精度丢失。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLog {
    pub id: String,
    pub folder_id: String,
    pub folder_name: String,
    pub name: String,
    pub path: String,
    pub size: i64,
    pub hash: String,
    pub r#type: i32,
    pub kind: i32,
    pub opt: i32,
    pub dir: i32,
    pub src: String,
    pub handle: i32,
    pub result: i32,
    pub retry_qty: i32,
    pub message: String,
    /// 日志来源，见 sync::model::source：1 系统事件 / 2 用户事件。
    pub source: i32,
    /// 来源备注，与系统自用的 message 区分。
    pub remark: String,
    pub row_status: i32,
    pub modify_time: i64,
    pub update_time: i64,
    pub create_time: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncLogPage {
    pub total: u64,
    pub page: u32,
    pub limit: u32,
    pub items: Vec<SyncLog>,
}

/// 过滤无效的枚举条件，0 与未知值均视为“所有”。
fn normalize_filter(value: Option<i32>, allowed: &[i32]) -> Option<i32> {
    value.filter(|item| allowed.contains(item))
}

/// 分页查询同步日志。
#[tauri::command]
pub async fn sync_log_list(
    state: tauri::State<'_, AppState>,
    folder_id: Option<String>,
    dir: Option<i32>,
    opt: Option<i32>,
    handle: Option<i32>,
    result: Option<i32>,
    keyword: Option<String>,
    page: u32,
    limit: u32,
) -> AppResult<SyncLogPage> {
    let folder_id = match folder_id.as_deref().map(str::trim) {
        Some(text) if !text.is_empty() && text != "0" => Some(parse_id(text)?),
        _ => None,
    };

    let filter = crate::db::LogFilter {
        folder_id,
        dir: normalize_filter(dir, &[direction::UPLOAD, direction::DOWNLOAD]),
        opt: normalize_filter(
            opt,
            &[
                opt::DELETE,
                opt::RESTORE,
                opt::CREATE,
                opt::CHANGE,
                opt::RENAME,
                opt::MOVE,
                opt::COPY,
                opt::COMPRESS,
                opt::EXTRACT,
                opt::SHARE,
                opt::UNSHARE,
                opt::PRIVATE,
                opt::UNPRIVATE,
            ],
        ),
        handle: normalize_filter(
            handle,
            &[
                handle::PENDING,
                handle::PAUSED,
                handle::RUNNING,
                handle::DONE,
            ],
        ),
        result: normalize_filter(result, &[result::FAILURE, result::SUCCESS]),
        keyword,
    };

    let page = page.max(1);
    let limit = limit.clamp(1, 200);
    let (rows, total) = crate::db::list_sync_logs(&state.db, &filter, page, limit).await?;

    // 目录名称用于列表展示，未绑定终端时保持为空。
    let mut names = std::collections::HashMap::new();
    if let Some(info) = crate::session::load_cached(&state.data_dir).filter(|info| info.is_bound()) {
        match crate::db::list_sync_folders(&state.db, info.terminal_id).await {
            Ok(items) => {
                for item in items {
                    names.insert(item.id, item.name);
                }
            }
            Err(error) => {
                crate::logger::warn("同步", format!("读取同步目录名称失败：{error}"));
            }
        }
    }

    let items = rows
        .into_iter()
        .map(|model| SyncLog {
            id: model.id.to_string(),
            folder_id: model.folder_id.to_string(),
            folder_name: names.get(&model.folder_id).cloned().unwrap_or_default(),
            name: model.name,
            path: model.path,
            size: model.size,
            hash: model.hash.unwrap_or_default(),
            r#type: model.file_type,
            kind: model.kind,
            opt: model.opt,
            dir: model.dir,
            src: model.src.unwrap_or_default(),
            handle: model.handle,
            result: model.result,
            retry_qty: model.retry_qty,
            message: model.message.unwrap_or_default(),
            source: model.source,
            remark: model.remark.unwrap_or_default(),
            row_status: model.row_status,
            modify_time: model.modify_time,
            update_time: model.update_time,
            create_time: model.create_time,
        })
        .collect();

    Ok(SyncLogPage {
        total,
        page,
        limit,
        items,
    })
}

/// 删除选中的同步日志。
#[tauri::command]
pub async fn sync_log_delete(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要删除的日志".to_string()));
    }

    Ok(crate::db::delete_sync_logs(&state.db, &ids).await? as u32)
}

/// 清理同步日志：keep_days 为空时清空全部。
#[tauri::command]
pub async fn sync_log_clear(
    state: tauri::State<'_, AppState>,
    keep_days: Option<i32>,
) -> AppResult<u32> {
    Ok(crate::db::clear_sync_logs(&state.db, keep_days).await? as u32)
}

/// 将选中日志重置为待处理。
#[tauri::command]
pub async fn sync_log_retry(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
) -> AppResult<u32> {
    let ids = parse_ids(&ids)?;
    if ids.is_empty() {
        return Err(AppError::Api("请选择要重新同步的日志".to_string()));
    }

    Ok(crate::db::retry_sync_logs(&state.db, &ids).await? as u32)
}

/// 分页返回同步目录的运行状态，limit 为 0 时返回全部。
#[tauri::command]
pub async fn sync_status(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    page: Option<u32>,
    limit: Option<u32>,
) -> AppResult<SyncStatusPage> {
    let (items, total) = engine
        .status_page(page.unwrap_or(1), limit.unwrap_or(0))
        .await;

    Ok(SyncStatusPage { items, total })
}

/// 当前同步闸门状态：是否在线、是否计费、是否仅 WiFi、是否被暂停及原因。
#[tauri::command]
pub async fn sync_net_state(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
) -> AppResult<crate::sync::gate::GateSnapshot> {
    Ok(engine.net_state())
}

/// 读取相册授权范围，未授权时由前端引导用户开启。
#[tauri::command]
pub async fn media_access_status(
    app: tauri::AppHandle,
) -> AppResult<crate::plugins::media_plugin::MediaAccess> {
    crate::plugins::media_plugin::MediaBridge::new(&app).access_state().await
}

/// 弹出系统相册授权对话框，返回授权后的范围。
#[tauri::command]
pub async fn media_request_access(
    app: tauri::AppHandle,
) -> AppResult<crate::plugins::media_plugin::MediaAccess> {
    crate::plugins::media_plugin::MediaBridge::new(&app)
        .request_access()
        .await
}

/// 检查文件访问权限（Android 所有文件访问 / 旧版读写），其他平台恒为已授权。
#[tauri::command]
pub async fn storage_permission_check(
    app: tauri::AppHandle,
) -> AppResult<crate::plugins::storage_plugin::StoragePermission> {
    crate::plugins::storage_plugin::StorageBridge::new(&app).check().await
}

/// 引导用户开启文件访问权限，返回当前授权状态。
#[tauri::command]
pub async fn storage_permission_request(
    app: tauri::AppHandle,
) -> AppResult<crate::plugins::storage_plugin::StoragePermission> {
    crate::plugins::storage_plugin::StorageBridge::new(&app)
        .request()
        .await
}

/// 启动指定同步目录。
#[tauri::command]
pub async fn sync_start(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
) -> AppResult<()> {
    engine.start(parse_id(&folder_id)?).await
}

/// 停止指定同步目录。
#[tauri::command]
pub async fn sync_stop(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
) -> AppResult<()> {
    engine.stop(parse_id(&folder_id)?).await
}

const MAX_RULE_TEXT: usize = 256 * 1024;
const MAX_RULE_LINES: usize = 10000;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRuleSaveResult {
    pub version: i64,
    pub backed_up: bool,
}

fn validate_rules(text: &str) -> AppResult<Vec<String>> {
    if text.len() > MAX_RULE_TEXT {
        return Err(AppError::Api("规则文本不能超过 256 KB".to_string()));
    }
    let lines: Vec<String> = text.lines().map(|line| line.to_string()).collect();
    if lines.len() > MAX_RULE_LINES {
        return Err(AppError::Api("规则条数不能超过 10000 行".to_string()));
    }
    RuleSet::parse(text).map_err(AppError::Api)?;
    Ok(lines)
}

/// 规则备份走服务端专用接口 POST /NasFolder/Rules，版本字段为 rules_version。
async fn backup_rules(
    state: &AppState,
    folder: &crate::db::nas_cfg_folder::Model,
    rules_text: &str,
    version: i64,
) -> AppResult<()> {
    let info = require_terminal(state)?;
    let final_version = api::save_sync_rules(&state.http, &info, folder, rules_text, version).await?;
    crate::db::set_backup_version(&state.db, folder.id, final_version).await?;
    Ok(())
}

#[tauri::command]
pub async fn sync_rule_list(
    state: tauri::State<'_, AppState>,
    folder_id: String,
) -> AppResult<String> {
    let id = parse_id(&folder_id)?;
    crate::db::migrate_legacy_rules_for_folder(&state.db, id).await?;
    crate::db::rules_text(&state.db, id).await.map_err(Into::into)
}

/// 替换某目录的规则：本地立即生效，随后尝试备份到服务端。
/// 目录仅在停止状态可编辑，不主动触发扫描；运行中的调度下轮或下次启动后首轮扫描都会重新读取规则。
#[tauri::command]
pub async fn sync_rule_save(
    state: tauri::State<'_, AppState>,
    folder_id: String,
    text: String,
) -> AppResult<SyncRuleSaveResult> {
    let id = parse_id(&folder_id)?;
    let lines = validate_rules(&text)?;
    let version = crate::db::replace_rules(&state.db, id, lines).await?;

    let rules_text = crate::db::rules_text(&state.db, id).await.unwrap_or_default();
    let backed_up = match crate::db::get_sync_folder(&state.db, id).await? {
        Some(folder) => match backup_rules(&state, &folder, &rules_text, version).await {
            Ok(()) => true,
            Err(error) => {
                crate::logger::warn("同步规则", format!("规则备份失败，待联网重试：{error}"));
                false
            }
        },
        None => false,
    };

    Ok(SyncRuleSaveResult { version, backed_up })
}

/// 「加规则时删除」的日志备注，来源枚举为 source::USER。
const RULE_DELETE_REMARK: &str = "添加规则时删除";
/// 单次按规则批量删除的命中上限，避免误写过宽规则一次删掉大量远端文件。
const MAX_RULE_DELETE: usize = 5000;

/// 加规则时勾选用到的删除：按台账记录入队一条上传方向的删除日志，只移除远端文件，
/// 不碰本地文件；入队后尽力触发一次同步让删除尽快生效（触发失败不影响，日志仍在队列）。
/// 返回是否成功入队（台账记录不存在时为 false）。
#[tauri::command]
pub async fn sync_rule_delete_file(
    state: tauri::State<'_, AppState>,
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
    res_id: String,
) -> AppResult<bool> {
    let folder = parse_id(&folder_id)?;
    let record = parse_id(&res_id)?;
    let log_id =
        crate::db::enqueue_rule_delete(&state.db, folder, record, source::USER, RULE_DELETE_REMARK)
            .await?;
    let Some(log_id) = log_id else {
        return Ok(false);
    };

    crate::logger::info(
        "规则",
        format!("加规则时删除已入队（日志 {log_id}），将在同步时移除远端文件"),
    );
    if let Err(error) = engine.submit_run(folder).await {
        // 闸门关闭 / 目录忙时不能立即触发，日志已入队，后续同步会消费。
        crate::logger::warn(
            "规则",
            format!("删除日志已入队，但未能立即触发同步：{error}"),
        );
    }
    Ok(true)
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRuleDeletePreview {
    pub matched: i64,
    pub dirs: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncRuleDeleteResult {
    pub matched: i64,
    pub queued: i64,
    pub skipped: i64,
}

fn rule_set_for_delete(rule: &str) -> AppResult<RuleSet> {
    validate_rules(rule)?;
    let set = RuleSet::parse(rule).map_err(AppError::Api)?;
    if set.is_empty() {
        return Err(AppError::Api("规则为空，无法批量删除".to_string()));
    }
    Ok(set)
}

/// 预览本次生成的规则会命中多少条台账记录，供前端做强提示。
#[tauri::command]
pub async fn sync_rule_delete_preview(
    state: tauri::State<'_, AppState>,
    folder_id: String,
    rule: String,
) -> AppResult<SyncRuleDeletePreview> {
    let folder = parse_id(&folder_id)?;
    let set = rule_set_for_delete(&rule)?;
    let targets = crate::db::list_rule_delete_targets(&state.db, folder, &set).await?;
    Ok(SyncRuleDeletePreview {
        matched: targets.len() as i64,
        dirs: targets.iter().filter(|item| item.is_dir).count() as i64,
    })
}

/// 按本次生成的规则批量入队远端删除；只删远端与台账，不碰本地文件。
#[tauri::command]
pub async fn sync_rule_delete_matching(
    state: tauri::State<'_, AppState>,
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
    rule: String,
) -> AppResult<SyncRuleDeleteResult> {
    let folder = parse_id(&folder_id)?;
    let set = rule_set_for_delete(&rule)?;
    let targets = crate::db::list_rule_delete_targets(&state.db, folder, &set).await?;
    let matched = targets.len();
    if matched > MAX_RULE_DELETE {
        return Err(AppError::Api(format!(
            "命中 {matched} 项，超过单次上限 {MAX_RULE_DELETE}，请缩小规则范围"
        )));
    }
    let remark = format!("{RULE_DELETE_REMARK}：{rule}");
    let (queued, skipped) =
        crate::db::enqueue_rule_delete_batch(&state.db, folder, &targets, &remark).await?;
    if queued > 0 {
        crate::logger::info(
            "规则",
            format!("按规则批量入队删除日志 {queued} 条，跳过 {skipped} 条：{rule}"),
        );
        if let Err(error) = engine.submit_run(folder).await {
            crate::logger::warn(
                "规则",
                format!("删除日志已入队，但未能立即触发同步：{error}"),
            );
        }
    }
    Ok(SyncRuleDeleteResult {
        matched: matched as i64,
        queued,
        skipped,
    })
}

/// 从用户选择的本地文本文件中读取规则内容，仅作为导入入口，不参与运行时读取。
#[tauri::command]
pub async fn sync_rule_import(path: String) -> AppResult<String> {
    let checked = crate::local_fs::checked_path(&path, true)?;
    let file = crate::local_fs::read_text(&checked.to_string_lossy())?;
    validate_rules(&file.content)?;
    Ok(file.content)
}

/// 立即对指定目录执行一次扫描（只把变化写入队列，不处理上传/下载）。
/// 提交后立即返回，实际扫描在后台执行，进度由同步状态轮询体现。
#[tauri::command]
pub async fn sync_scan(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
) -> AppResult<()> {
    engine.submit_scan(parse_id(&folder_id)?).await
}

/// 立即处理指定目录的待同步队列（只同步，不扫描）。
/// 提交后立即返回，实际传输在后台执行，进度由同步状态轮询体现。
#[tauri::command]
pub async fn sync_run(
    engine: tauri::State<'_, crate::sync::SyncEngine>,
    folder_id: String,
) -> AppResult<()> {
    engine.submit_run(parse_id(&folder_id)?).await
}

#[cfg(test)]
mod path_tests {
    use super::{local_path_key, normalize_local_path};

    #[test]
    fn preserves_drive_root_when_trimming_separators() {
        let raw = format!("D:{}", std::path::MAIN_SEPARATOR);
        let expected = if cfg!(windows) {
            raw.clone()
        } else {
            "D:".to_string()
        };
        assert_eq!(normalize_local_path(&format!(" {raw} ")), expected);
        assert_eq!(normalize_local_path("D:/Photos/"), "D:/Photos");
        assert_eq!(normalize_local_path("/"), "/");
    }

    #[test]
    fn path_key_keeps_drive_root_separator() {
        let raw = format!("D:{}", std::path::MAIN_SEPARATOR);
        let key = local_path_key(&raw);
        assert!(key.ends_with(std::path::MAIN_SEPARATOR));
        assert_eq!(key, format!("d:{}", std::path::MAIN_SEPARATOR));
    }
}

#[cfg(test)]
mod restore_tests {
    use super::{restore_node, restore_policy};
    use crate::api::SyncFolderConfig;
    use crate::sync::model::{boolean, css, dss, feq_type, feq_unit, remote_node};

    fn config_from_json(json: &str) -> SyncFolderConfig {
        serde_json::from_str(json).expect("parse SyncFolderConfig")
    }

    #[test]
    fn restores_server_policy_and_rules_together() {
        let config = config_from_json(
            r#"{
                "id": 123,
                "res_id": 0,
                "name": "照片",
                "local_path": "D:/Photos",
                "remote_node": 7,
                "remote_path": "/Public/Photos",
                "sync": 3,
                "inc": "2",
                "css": "2",
                "dss": 3,
                "feq_type": 2,
                "feq_qty": 15,
                "feq_unit": 3,
                "days": 30,
                "rules": "*.tmp\n!keep.tmp",
                "rules_version": 7
            }"#,
        );
        assert_eq!(restore_node(&config), remote_node::PUBLIC);
        assert_eq!(config.rules, "*.tmp\n!keep.tmp");
        assert_eq!(config.rules_version, 7);

        let policy = restore_policy(&config);
        assert_eq!(policy.css, css::LOCAL_FIRST);
        assert_eq!(policy.dss, dss::PHYSICAL);
        assert_eq!(policy.feq_type, feq_type::INTERVAL);
        assert_eq!(policy.feq_qty, 15);
        assert_eq!(policy.feq_unit, feq_unit::HOUR);
        assert_eq!(policy.auto_clean, boolean::YES);
        assert_eq!(policy.keep_days, 30);
    }

    #[test]
    fn falls_back_to_defaults_when_server_omits_or_invalidates_policy() {
        // 旧服务端不返回策略字段。
        let legacy = config_from_json(
            r#"{
                "id": 1, "name": "旧目录", "local_path": "D:/A",
                "remote_path": "/Devices/A", "rules": "", "rules_version": 0
            }"#,
        );
        let policy = restore_policy(&legacy);
        assert_eq!(policy.css, css::SMART);
        assert_eq!(policy.dss, dss::SKIP);
        assert_eq!(policy.feq_type, feq_type::REALTIME);
        assert_eq!(policy.feq_qty, 0);
        assert_eq!(policy.feq_unit, 0);
        assert_eq!(policy.auto_clean, boolean::NO);
        assert_eq!(policy.keep_days, 0);

        // 非法枚举与不完整的定时参数不能写入数据库。
        let invalid = config_from_json(
            r#"{
                "id": 2, "name": "异常目录", "local_path": "D:/B",
                "remote_path": "/Public/B", "css": 99, "dss": -1,
                "feq_type": 2, "feq_qty": 0, "feq_unit": 0, "days": 9999
            }"#,
        );
        let policy = restore_policy(&invalid);
        assert_eq!(policy.css, css::SMART);
        assert_eq!(policy.dss, dss::SKIP);
        assert_eq!(policy.feq_type, feq_type::REALTIME);
        assert_eq!(policy.feq_qty, 0);
        assert_eq!(policy.feq_unit, 0);
        assert_eq!(policy.auto_clean, boolean::YES);
        assert_eq!(policy.keep_days, 365);
    }

    #[test]
    fn frequency_round_trips_between_remote_and_local_payload() {
        use crate::sync::model::frequency;

        // 远端返回的每个合法周期单位（含周/月/季/年）在恢复与保存时都应原样往返。
        for unit in feq_unit::SECOND..=feq_unit::YEAR {
            let json = format!(
                r#"{{
                    "id": 9, "name": "周期目录", "local_path": "D:/C",
                    "remote_path": "/Public/C", "sync": "3", "inc": 2,
                    "css": 4, "dss": 3, "feq_type": "2",
                    "feq_qty": "15", "feq_unit": "{unit}", "days": "30"
                }}"#
            );
            let config = config_from_json(&json);
            let policy = restore_policy(&config);
            assert_eq!(policy.feq_type, feq_type::INTERVAL);
            assert_eq!(policy.feq_qty, 15);
            assert_eq!(policy.feq_unit, unit);

            let normalized = frequency::normalize(policy.feq_type, policy.feq_qty, policy.feq_unit)
                .expect("valid remote frequency");
            let payload = serde_json::json!({
                "feq_type": normalized.feq_type,
                "feq_qty": normalized.feq_qty,
                "feq_unit": normalized.feq_unit,
            });
            assert_eq!(payload["feq_type"].as_i64(), Some(config.feq_type));
            assert_eq!(payload["feq_qty"].as_i64(), Some(config.feq_qty));
            assert_eq!(payload["feq_unit"].as_i64(), Some(config.feq_unit));
        }

        assert_eq!(
            frequency::normalize(feq_type::INTERVAL, 1, 9),
            Err(frequency::Error::Unit)
        );
        assert_eq!(
            frequency::normalize(feq_type::AT, 0, feq_unit::DAY),
            Err(frequency::Error::Qty)
        );
        let manual = frequency::normalize(feq_type::MANUAL, 15, feq_unit::DAY).expect("manual");
        assert_eq!(
            (manual.feq_type, manual.feq_qty, manual.feq_unit),
            (feq_type::MANUAL, 0, 0)
        );
    }
}
