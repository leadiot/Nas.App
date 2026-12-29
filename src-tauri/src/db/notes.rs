use sea_orm::{
    ActiveModelTrait, ColumnTrait, Condition, ConnectionTrait, DatabaseConnection, DbErr,
    EntityTrait, QueryFilter, QueryOrder, Set,
};
use crate::sync::model::{note_handle, result, row_delete, row_status};

use super::entities::{nas_app_notes, nas_app_notes_cat};
use super::{next_id, now_millis};

// =================== Notes ===================

/// 便签的可编辑字段。
pub struct NoteInput {
    pub id: Option<i64>,
    /// 内容类型：1 纯文本 / 2 HTML / 3 Markdown。
    pub types: i32,
    pub title: String,
    pub content: String,
    pub folder: Option<String>,
    /// 所属目录编号，0 表示未分类。
    pub cat_id: i64,
    pub source: Option<String>,
    pub color: i32,
    pub pinned: bool,
    pub archived: bool,
    pub priority: i32,
    pub reminder_time: i64,
    pub source_id: Option<String>,
}

/// 远端便签落库所需的字段。
pub struct RemoteNote {
    pub nas_id: i64,
    pub client: i32,
    pub types: i32,
    pub title: String,
    pub content: String,
    pub folder: String,
    pub cat_id: i64,
    pub source: String,
    pub color: i32,
    pub date_created: i64,
    pub date_modified: i64,
    pub reminder_time: i64,
    pub pinned: bool,
    pub archived: bool,
    pub priority: i32,
    pub source_id: String,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

/// 生成便签预览：取正文第一行、去掉回车，超过 32 字符时截取前 29 字符加省略号。
/// HTML 类型先去标签并把块级换行还原，避免列表摘要里出现原始标签。
fn note_preview(content: &str, types: i32) -> String {
    let first_line = if types == 2 {
        html_first_line(content)
    } else {
        content.split('\n').next().unwrap_or_default().replace('\r', "")
    };
    if first_line.chars().count() > 32 {
        first_line.chars().take(29).collect::<String>() + "…"
    } else {
        first_line
    }
}

/// 去掉 HTML 标签，把块级结束标签与 <br> 还原成换行，解码常用实体后取首行非空文本。
fn html_first_line(content: &str) -> String {
    let normalized = content
        .replace("</div>", "\n")
        .replace("</p>", "\n")
        .replace("</li>", "\n")
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");

    let mut text = String::with_capacity(normalized.len());
    let mut in_tag = false;
    for ch in normalized.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(ch),
            _ => {}
        }
    }

    let decoded = text
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"");

    decoded
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .replace('\r', "")
}

/// 把非法 types 归一为纯文本（1），仅接受 1/2/3。
fn normalize_note_type(value: i32) -> i32 {
    match value {
        2 | 3 => value,
        _ => 1,
    }
}

fn note_folder(value: Option<&str>) -> String {
    let text = value.unwrap_or_default().trim();
    if text.is_empty() {
        "default".to_string()
    } else {
        text.to_string()
    }
}

fn note_source(value: Option<&str>) -> String {
    crate::api::app_source::normalize(value)
}

fn note_title(value: &str) -> String {
    // 原生端允许空标题，列表展示时再显示“未命名便签”。
    value.trim().to_string()
}

pub async fn list_notes(
    conn: &DatabaseConnection,
    keyword: Option<&str>,
) -> Result<Vec<nas_app_notes::Model>, DbErr> {
    let mut query = nas_app_notes::Entity::find()
        .filter(nas_app_notes::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_notes::Column::RowDelete.ne(row_delete::YES))
        .order_by_desc(nas_app_notes::Column::Pinned)
        .order_by_desc(nas_app_notes::Column::DateModified);

    if let Some(keyword) = keyword.map(str::trim).filter(|text| !text.is_empty()) {
        let pattern = format!("%{keyword}%");
        query = query.filter(
            Condition::any()
                .add(nas_app_notes::Column::Title.like(pattern.clone()))
                .add(nas_app_notes::Column::Preview.like(pattern.clone()))
                .add(nas_app_notes::Column::Content.like(pattern)),
        );
    }

    query.all(conn).await
}

pub async fn get_note(conn: &DatabaseConnection, id: i64) -> Result<Option<nas_app_notes::Model>, DbErr> {
    nas_app_notes::Entity::find_by_id(id).one(conn).await
}

/// 新增或更新便签；更新后重置为待同步状态。
pub async fn save_note(
    conn: &DatabaseConnection,
    input: NoteInput,
) -> Result<nas_app_notes::Model, DbErr> {
    let types = normalize_note_type(input.types);
    let title = note_title(&input.title);
    let preview = note_preview(&input.content, types);
    let folder = note_folder(input.folder.as_deref());
    let source = note_source(input.source.as_deref());
    let source_id = input.source_id.as_deref().unwrap_or_default().trim().to_string();
    let time = now_millis();

    if let Some(id) = input.id {
        if let Some(existing) = nas_app_notes::Entity::find_by_id(id).one(conn).await? {
            let mut model: nas_app_notes::ActiveModel = existing.into();
            model.types = Set(types);
            model.title = Set(title);
            model.content = Set(Some(input.content));
            model.preview = Set(preview);
            model.folder = Set(folder);
            model.cat_id = Set(input.cat_id);
            model.source = Set(Some(source));
            model.source_id = Set(source_id);
            model.color = Set(input.color);
            model.pinned = Set(input.pinned);
            model.archived = Set(input.archived);
            model.priority = Set(input.priority);
            model.reminder_time = Set(input.reminder_time);
            model.date_modified = Set(time);
            model.modify_time = Set(time);
            model.update_time = Set(time);
            model.sync_handle = Set(note_handle::TODO);
            model.sync_result = Set(result::NONE);
            model.sync_message = Set(String::new());
            model.update(conn).await?;

            return get_note(conn, id)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("便签 {id} 不存在")));
        }
    }

    nas_app_notes::ActiveModel {
        id: Set(next_id()),
        source_id: Set(source_id),
        client: Set(crate::platform::client_type()),
        types: Set(types),
        title: Set(title),
        content: Set(Some(input.content)),
        preview: Set(preview),
        folder: Set(folder),
        cat_id: Set(input.cat_id),
        source: Set(Some(source)),
        color: Set(input.color),
        date_created: Set(time),
        date_modified: Set(time),
        reminder_time: Set(input.reminder_time),
        pinned: Set(input.pinned),
        archived: Set(input.archived),
        priority: Set(input.priority),
        nas_id: Set(0),
        modify_time: Set(time),
        row_delete: Set(row_delete::NO),
        sync_time: Set(0),
        sync_handle: Set(note_handle::TODO),
        sync_result: Set(result::NONE),
        sync_message: Set(String::new()),
        row_status: Set(row_status::ENABLED),
        create_time: Set(time),
        update_time: Set(time),
    }
    .insert(conn)
    .await
}

/// 删除便签：未上传的物理删除，已上传的标记为待同步的逻辑删除。
pub async fn delete_notes(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut affected = 0u64;

    for id in ids {
        let Some(existing) = nas_app_notes::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            affected += nas_app_notes::Entity::delete_by_id(*id).exec(conn).await?.rows_affected;
            continue;
        }

        let time = now_millis();
        let mut model: nas_app_notes::ActiveModel = existing.into();
        model.row_delete = Set(row_delete::YES);
        model.sync_handle = Set(note_handle::TODO);
        model.sync_result = Set(result::NONE);
        model.sync_message = Set(String::new());
        model.modify_time = Set(time);
        model.update_time = Set(time);
        model.update(conn).await?;
        affected += 1;
    }

    Ok(affected)
}

/// 需要上传的便签（含逻辑删除的记录）。
pub async fn list_notes_todo(conn: &DatabaseConnection) -> Result<Vec<nas_app_notes::Model>, DbErr> {
    nas_app_notes::Entity::find()
        .filter(nas_app_notes::Column::SyncHandle.eq(note_handle::TODO))
        .filter(nas_app_notes::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_notes::Column::UpdateTime)
        .all(conn)
        .await
}

sync_mark_fns!(
    entity: nas_app_notes,
    failure: mark_note_sync_failure,
    terminal: mark_note_sync_terminal_failure,
    done: mark_note_sync_done,
    handle: note_handle::DONE,
);

/// 落库远端便签：新增或按同步时间覆盖；本地待同步且非强制时保留本地。
pub async fn apply_remote_note(
    conn: &DatabaseConnection,
    remote: &RemoteNote,
    force: bool,
) -> Result<bool, DbErr> {
    let title = note_title(&remote.title);
    let preview = note_preview(&remote.content, remote.types);
    let folder = note_folder(Some(&remote.folder));
    let source = note_source(Some(&remote.source));
    let now = now_millis();

    let existing = nas_app_notes::Entity::find()
        .filter(nas_app_notes::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        nas_app_notes::ActiveModel {
            id: Set(next_id()),
            source_id: Set(remote.source_id.clone()),
            client: Set(remote.client),
            types: Set(remote.types),
            title: Set(title),
            content: Set(Some(remote.content.clone())),
            preview: Set(preview),
            folder: Set(folder),
            cat_id: Set(remote.cat_id),
            source: Set(Some(source)),
            color: Set(remote.color),
            date_created: Set(remote.date_created),
            date_modified: Set(remote.date_modified),
            reminder_time: Set(remote.reminder_time),
            pinned: Set(remote.pinned),
            archived: Set(remote.archived),
            priority: Set(remote.priority),
            nas_id: Set(remote.nas_id),
            modify_time: Set(remote.modify_time),
            row_delete: Set(remote.row_delete),
            sync_time: Set(remote.sync_time),
            sync_handle: Set(note_handle::DONE),
            sync_result: Set(result::SUCCESS),
            sync_message: Set(String::new()),
            row_status: Set(row_status::ENABLED),
            create_time: Set(now),
            update_time: Set(now),
        }
        .insert(conn)
        .await?;

        return Ok(true);
    };

    if !force && remote.sync_time == local.sync_time {
        return Ok(false);
    }
    if remote.sync_time < local.sync_time
        && local.sync_handle == note_handle::TODO
        && !force
    {
        return Ok(false);
    }

    let mut model: nas_app_notes::ActiveModel = local.into();
    model.client = Set(remote.client);
    model.types = Set(remote.types);
    model.title = Set(title);
    model.content = Set(Some(remote.content.clone()));
    model.preview = Set(preview);
    model.folder = Set(folder);
    model.cat_id = Set(remote.cat_id);
    model.source = Set(Some(source));
    model.source_id = Set(remote.source_id.clone());
    model.color = Set(remote.color);
    model.date_created = Set(remote.date_created);
    model.date_modified = Set(remote.date_modified);
    model.reminder_time = Set(remote.reminder_time);
    model.pinned = Set(remote.pinned);
    model.archived = Set(remote.archived);
    model.priority = Set(remote.priority);
    model.nas_id = Set(remote.nas_id);
    model.modify_time = Set(remote.modify_time);
    model.row_delete = Set(remote.row_delete);
    model.sync_time = Set(remote.sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(String::new());
    model.row_status = Set(row_status::ENABLED);
    model.update_time = Set(now);
    model.update(conn).await?;

    Ok(true)
}

// =================== Notes Cat ===================

/// 远端目录落库所需的字段。
#[derive(Clone)]
pub struct RemoteNoteCat {
    pub nas_id: i64,
    pub name: String,
    pub color: String,
    pub od: i32,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

fn normalize_cat_name(value: &str) -> String {
    value.trim().chars().take(64).collect()
}

fn normalize_cat_color(value: &str) -> String {
    let text = value.trim();
    if text.is_empty() || text.eq_ignore_ascii_case("#000000") {
        String::new()
    } else {
        text.chars().take(16).collect()
    }
}

/// 按归一化后的目录名查找未删除目录；用于双端保证目录名唯一。
pub async fn find_active_cat_by_name(
    conn: &DatabaseConnection,
    name: &str,
    exclude_id: Option<i64>,
) -> Result<Option<nas_app_notes_cat::Model>, DbErr> {
    let normalized = normalize_cat_name(name);
    let mut query = nas_app_notes_cat::Entity::find()
        .filter(nas_app_notes_cat::Column::Name.eq(&normalized))
        .filter(nas_app_notes_cat::Column::RowDelete.ne(row_delete::YES));
    if let Some(id) = exclude_id {
        query = query.filter(nas_app_notes_cat::Column::Id.ne(id));
    }
    query.one(conn).await
}

pub async fn list_note_cats(
    conn: &DatabaseConnection,
) -> Result<Vec<nas_app_notes_cat::Model>, DbErr> {
    nas_app_notes_cat::Entity::find()
        .filter(nas_app_notes_cat::Column::RowDelete.ne(row_delete::YES))
        .order_by_asc(nas_app_notes_cat::Column::Od)
        .order_by_asc(nas_app_notes_cat::Column::Id)
        .all(conn)
        .await
}

pub async fn get_note_cat(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<nas_app_notes_cat::Model>, DbErr> {
    nas_app_notes_cat::Entity::find_by_id(id).one(conn).await
}

/// 按服务端目录编号查找本地记录；目录在线创建后以 nas_id 作为跨端关联键。
pub async fn get_note_cat_by_nas_id(
    conn: &DatabaseConnection,
    nas_id: i64,
) -> Result<Option<nas_app_notes_cat::Model>, DbErr> {
    nas_app_notes_cat::Entity::find()
        .filter(nas_app_notes_cat::Column::NasId.eq(nas_id))
        .one(conn)
        .await
}

/// 把若干目录编号下的便签改挂到目标目录（0 表示未分类），并标记为待同步。
/// 本地便签历史上可能存本地目录 id，也可能存服务端 nas_id，故调用方同时传两者兼容。
pub(crate) async fn reassign_notes_cat<C>(
    conn: &C,
    cat_ids: &[i64],
    target_cat_id: i64,
) -> Result<u64, DbErr>
where
    C: ConnectionTrait,
{
    let time = now_millis();
    let models = nas_app_notes::Entity::find()
        .filter(nas_app_notes::Column::CatId.is_in(cat_ids.iter().copied()))
        .all(conn)
        .await?;
    let affected = models.len() as u64;
    for model in models {
        let mut active: nas_app_notes::ActiveModel = model.into();
        active.cat_id = Set(target_cat_id);
        active.modify_time = Set(time);
        active.update_time = Set(time);
        active.sync_handle = Set(note_handle::TODO);
        active.sync_result = Set(result::NONE);
        active.sync_message = Set(String::new());
        active.update(conn).await?;
    }
    Ok(affected)
}

/// 把某目录下便签的 cat_id 重置为 0（未分类），并标记为待同步。
pub async fn reset_notes_cat_id(
    conn: &DatabaseConnection,
    cat_id: i64,
    nas_id: i64,
) -> Result<u64, DbErr> {
    let mut ids = vec![cat_id];
    if nas_id > 0 && nas_id != cat_id {
        ids.push(nas_id);
    }
    reassign_notes_cat(conn, &ids, 0).await
}

/// 落库远端目录：新增或按同步时间覆盖；远端标记删除时同步清理本地及其下便签关联。
pub async fn apply_remote_note_cat(
    conn: &DatabaseConnection,
    remote: &RemoteNoteCat,
    force: bool,
) -> Result<bool, DbErr> {
    let name = normalize_cat_name(&remote.name);
    let color = normalize_cat_color(&remote.color);
    let now = now_millis();

    let existing = nas_app_notes_cat::Entity::find()
        .filter(nas_app_notes_cat::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        if remote.row_delete == row_delete::YES {
            return Ok(false);
        }
        // 多设备并发创建同名目录时以远端为准：本地同名旧目录标删、其下便签迁到远端目录，
        // 保证本地目录名唯一索引不被触发。
        if let Some(dup) = find_active_cat_by_name(conn, &name, None).await? {
            let dup_ids = [dup.id, dup.nas_id];
            reassign_notes_cat(conn, &dup_ids, remote.nas_id).await?;
            let mut dup_model: nas_app_notes_cat::ActiveModel = dup.into();
            dup_model.row_delete = Set(row_delete::YES);
            dup_model.modify_time = Set(now);
            dup_model.sync_time = Set(now);
            dup_model.update_time = Set(now);
            dup_model.update(conn).await?;
        }
        nas_app_notes_cat::ActiveModel {
            id: Set(next_id()),
            name: Set(name),
            color: Set(color),
            od: Set(remote.od),
            nas_id: Set(remote.nas_id),
            modify_time: Set(remote.modify_time),
            row_delete: Set(row_delete::NO),
            sync_time: Set(remote.sync_time),
            sync_handle: Set(note_handle::DONE),
            sync_result: Set(result::SUCCESS),
            sync_message: Set(String::new()),
            row_status: Set(row_status::ENABLED),
            create_time: Set(now),
            update_time: Set(now),
        }
        .insert(conn)
        .await?;
        return Ok(true);
    };

    if !force && remote.sync_time == local.sync_time {
        return Ok(false);
    }
    if remote.sync_time < local.sync_time
        && local.sync_handle == note_handle::TODO
        && !force
    {
        return Ok(false);
    }

    if remote.row_delete == row_delete::YES && local.row_delete != row_delete::YES {
        reset_notes_cat_id(conn, local.id, local.nas_id).await?;
    }

    let mut model: nas_app_notes_cat::ActiveModel = local.into();
    model.name = Set(name);
    model.color = Set(color);
    model.od = Set(remote.od);
    model.modify_time = Set(remote.modify_time);
    model.row_delete = Set(remote.row_delete);
    model.sync_time = Set(remote.sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(String::new());
    model.update_time = Set(now);
    model.update(conn).await?;

    Ok(true)
}

#[cfg(test)]
mod note_tests {
    use super::*;

    use sea_orm::Database;

    use super::super::schema::{
        ensure_version_table, exec_sql, has_table, init, remove_test_database, setup_schema,
        write_db_version,
    };

    fn note_input(title: &str, content: &str) -> NoteInput {
        NoteInput {
            id: None,
            types: 1,
            title: title.to_string(),
            content: content.to_string(),
            folder: None,
            cat_id: 0,
            source: None,
            color: 0,
            pinned: false,
            archived: false,
            priority: 0,
            reminder_time: 0,
            source_id: None,
        }
    }

    fn remote_note(nas_id: i64, sync_time: i64, title: &str, content: &str) -> RemoteNote {
        RemoteNote {
            nas_id,
            client: crate::platform::client_type(),
            types: 1,
            title: title.to_string(),
            content: content.to_string(),
            folder: "default".to_string(),
            cat_id: 0,
            source: "nas".to_string(),
            color: 0,
            date_created: sync_time,
            date_modified: sync_time,
            reminder_time: 0,
            pinned: false,
            archived: false,
            priority: 0,
            source_id: String::new(),
            row_delete: row_delete::NO,
            modify_time: sync_time,
            sync_time,
        }
    }

    #[test]
    fn preview_takes_first_line_and_limits_length() {
        assert_eq!(note_preview("第一行\r\n第二行", 1), "第一行");
        assert_eq!(note_preview("短内容", 1), "短内容");
        assert_eq!(note_preview(&"甲".repeat(40), 1).chars().count(), 30);
        assert!(note_preview(&"甲".repeat(40), 1).ends_with('…'));
    }

    #[test]
    fn html_preview_strips_tags_and_takes_first_line() {
        assert_eq!(
            note_preview("<div>首行</div><div>第二行</div>", 2),
            "首行"
        );
        assert_eq!(
            note_preview("<p><strong>加粗</strong>&nbsp;正文</p>", 2),
            "加粗 正文"
        );
        // 非 HTML 类型不去标签，保留原始首行
        assert_eq!(note_preview("<div>保留</div>", 1), "<div>保留</div>");
    }

    #[tokio::test]
    async fn saves_lists_and_deletes_notes() {
        let path = std::env::temp_dir().join(format!("nas-note-test-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_note(&conn, note_input("第一条", "甲".repeat(100).as_str()))
            .await
            .expect("insert note");
        assert_eq!(saved.preview.chars().count(), 30);
        assert_eq!(saved.folder, "default");
        assert_eq!(saved.source.as_deref(), Some("nas"));
        assert_eq!(saved.types, 1);
        assert_eq!(saved.nas_id, 0);
        assert_eq!(saved.row_delete, row_delete::NO);
        assert_eq!(saved.sync_handle, note_handle::TODO);

        let updated = save_note(
            &conn,
            NoteInput {
                id: Some(saved.id),
                types: 2,
                title: String::new(),
                content: "<div>修改后的内容</div>".to_string(),
                folder: Some("工作".to_string()),
                cat_id: 0,
                source: None,
                color: 0,
                pinned: true,
                archived: true,
                priority: 2,
                reminder_time: 0,
                source_id: None,
            },
        )
        .await
        .expect("update note");
        assert_eq!(updated.types, 2);
        assert_eq!(updated.preview, "修改后的内容");
        assert_eq!(updated.title, "");
        assert_eq!(updated.folder, "工作");
        assert!(updated.pinned);
        assert!(updated.archived);
        assert_eq!(updated.priority, 2);
        assert!(updated.date_modified >= saved.date_modified);
        assert_eq!(updated.sync_handle, note_handle::TODO);

        let matched = list_notes(&conn, Some("修改")).await.expect("search");
        assert_eq!(matched.len(), 1);
        assert!(list_notes(&conn, Some("不存在"))
            .await
            .expect("search")
            .is_empty());

        assert_eq!(delete_notes(&conn, &[saved.id]).await.expect("delete"), 1);
        assert!(list_notes(&conn, None).await.expect("list").is_empty());

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn uploaded_note_delete_is_logical() {
        let path = std::env::temp_dir().join(format!("nas-note-delete-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_note(&conn, note_input("待删除", "内容"))
            .await
            .expect("insert note");
        mark_note_sync_done(&conn, saved.id, 7001, 1000, "数据同步完成！")
            .await
            .expect("mark done");

        assert_eq!(delete_notes(&conn, &[saved.id]).await.expect("delete"), 1);
        let row = get_note(&conn, saved.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.row_delete, row_delete::YES);
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert!(list_notes(&conn, None).await.expect("list").is_empty());

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn terminal_sync_failure_finishes_todo_state() {
        let path = std::env::temp_dir().join(format!("nas-note-failure-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_note(&conn, note_input("待同步", "内容"))
            .await
            .expect("insert note");
        mark_note_sync_terminal_failure(&conn, saved.id, "服务端返回找不到数据！")
            .await
            .expect("mark terminal failure");

        let row = get_note(&conn, saved.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.sync_handle, note_handle::DONE);
        assert_eq!(row.sync_result, result::FAILURE);
        assert!(list_notes_todo(&conn).await.expect("todo").is_empty());

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn applies_remote_note_by_sync_time() {
        let path = std::env::temp_dir().join(format!("nas-note-remote-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        assert!(apply_remote_note(&conn, &remote_note(9001, 1000, "远端一", "内容一"), false)
            .await
            .expect("create remote"));
        let rows = list_notes(&conn, None).await.expect("list");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].nas_id, 9001);
        assert_eq!(rows[0].preview, "内容一");
        assert_eq!(rows[0].sync_handle, note_handle::DONE);

        // 同步时间相同直接跳过
        assert!(!apply_remote_note(&conn, &remote_note(9001, 1000, "改标题", "改内容"), false)
            .await
            .expect("same sync time"));

        // 本地存在待同步修改时保留本地
        let local = save_note(
            &conn,
            NoteInput {
                id: Some(rows[0].id),
                ..note_input("本地标题", "本地内容")
            },
        )
        .await
        .expect("local edit");
        assert_eq!(local.sync_handle, note_handle::TODO);
        assert!(!apply_remote_note(&conn, &remote_note(9001, 500, "旧远端", "旧内容"), false)
            .await
            .expect("protect local"));
        assert_eq!(
            get_note(&conn, local.id).await.expect("read").expect("kept").title,
            "本地标题"
        );

        // 远端较新时覆盖
        assert!(apply_remote_note(&conn, &remote_note(9001, 2000, "远端二", "内容二"), false)
            .await
            .expect("remote newer"));
        let refreshed = get_note(&conn, local.id).await.expect("read").expect("kept");
        assert_eq!(refreshed.title, "远端二");
        assert_eq!(refreshed.sync_handle, note_handle::DONE);

        // force 时即使远端较旧也覆盖
        assert!(apply_remote_note(&conn, &remote_note(9001, 1500, "服务端", "服务端内容"), true)
            .await
            .expect("force"));
        assert_eq!(
            get_note(&conn, local.id).await.expect("read").expect("kept").title,
            "服务端"
        );

        // REJECTED 使用 force；即使 sync_time 相同也必须采用服务端内容。
        assert!(apply_remote_note(&conn, &remote_note(9001, 1500, "同时间服务端", "同时间内容"), true)
            .await
            .expect("force same sync time"));
        assert_eq!(
            get_note(&conn, local.id).await.expect("read").expect("kept").title,
            "同时间服务端"
        );

        conn.close().await.ok();
        std::fs::remove_file(&path).ok();
    }

    #[tokio::test]
    async fn migrates_nas_note_to_nas_app_notes() {
        let path = std::env::temp_dir().join(format!("nas-note-migrate-{}.db", next_id()));
        let url = format!("sqlite://{}?mode=rwc", path.to_string_lossy());
        let conn = Database::connect(&url).await.expect("open temp database");
        ensure_version_table(&conn).await.expect("version table");
        exec_sql(
            &conn,
            "CREATE TABLE nas_note (
                id integer NOT NULL PRIMARY KEY,
                types integer NOT NULL DEFAULT 1,
                title varchar(256) NOT NULL DEFAULT '',
                summary text NOT NULL DEFAULT '',
                content text NOT NULL DEFAULT '',
                cat_id bigint NOT NULL DEFAULT 0,
                fav integer NOT NULL DEFAULT 0,
                ver integer NOT NULL DEFAULT 1,
                row_status integer NOT NULL DEFAULT 1,
                update_time bigint NOT NULL DEFAULT 0,
                create_time bigint NOT NULL DEFAULT 0
            )",
        )
        .await
        .expect("legacy table");
        exec_sql(
            &conn,
            "INSERT INTO nas_note (id, types, title, summary, content, update_time, create_time) \
             VALUES (9, 1, '旧标题', '旧摘要', '旧正文', 1700000000000, 1600000000000)",
        )
        .await
        .expect("legacy row");
        write_db_version(&conn, 11, "2026-11-24")
            .await
            .expect("write version");

        setup_schema(&conn, &path).await.expect("upgrade schema");

        assert!(has_table(&conn, "nas_app_notes").await.expect("new table"));
        assert!(!has_table(&conn, "nas_note").await.expect("old table dropped"));

        let row = get_note(&conn, 9)
            .await
            .expect("read note")
            .expect("migrated");
        assert_eq!(row.title, "旧标题");
        assert_eq!(row.content.as_deref(), Some("旧正文"));
        assert_eq!(row.preview, "旧摘要");
        assert_eq!(row.folder, "default");
        assert_eq!(row.source.as_deref(), Some("nas"));
        assert_eq!(row.date_created, 1600000000000);
        assert_eq!(row.date_modified, 1700000000000);
        assert_eq!(row.row_delete, row_delete::NO);
        assert_eq!(row.sync_handle, note_handle::TODO);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn note_cat_remote_apply_and_reset() {
        let path = std::env::temp_dir().join(format!("nas-cat-test-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        let remote = RemoteNoteCat {
            nas_id: 7000,
            name: "  工作  ".to_string(),
            color: "#6BA8A0".to_string(),
            od: 1,
            row_delete: row_delete::NO,
            modify_time: 1000,
            sync_time: 1000,
        };
        assert!(apply_remote_note_cat(&conn, &remote, false)
            .await
            .expect("apply remote cat"));
        let cat = find_active_cat_by_name(&conn, "工作", None)
            .await
            .expect("find cat")
            .expect("exists");
        assert_eq!(cat.color, "#6BA8A0");
        assert_eq!(cat.nas_id, 7000);

        let note = save_note(
            &conn,
            NoteInput {
                id: None,
                types: 1,
                title: "随手记".to_string(),
                content: "第一行\n第二行".to_string(),
                folder: None,
                cat_id: cat.nas_id,
                source: None,
                color: 0,
                pinned: false,
                archived: false,
                priority: 0,
                reminder_time: 0,
                source_id: None,
            },
        )
        .await
        .expect("save note");
        assert_eq!(note.cat_id, 7000);

        let other = RemoteNoteCat {
            nas_id: 7001,
            name: "灵感".to_string(),
            color: "#D4A574".to_string(),
            od: 2,
            sync_time: 1000,
            ..remote.clone()
        };
        assert!(apply_remote_note_cat(&conn, &other, false)
            .await
            .expect("apply other cat"));
        assert!(!apply_remote_note_cat(&conn, &other, false)
            .await
            .expect("same sync time"));
        assert_eq!(list_note_cats(&conn).await.expect("list cats").len(), 2);

        let deleted_other = RemoteNoteCat {
            nas_id: 7001,
            row_delete: row_delete::YES,
            sync_time: 2000,
            ..other
        };
        assert!(apply_remote_note_cat(&conn, &deleted_other, false)
            .await
            .expect("apply deleted cat"));
        assert_eq!(list_note_cats(&conn).await.expect("list cats").len(), 1);

        let deleted = RemoteNoteCat {
            nas_id: 7000,
            row_delete: row_delete::YES,
            sync_time: 2000,
            ..remote
        };
        assert!(apply_remote_note_cat(&conn, &deleted, false)
            .await
            .expect("apply deleted work cat"));
        let reloaded = get_note(&conn, note.id)
            .await
            .expect("read note")
            .expect("exists");
        assert_eq!(reloaded.cat_id, 0);
        assert_eq!(reloaded.sync_handle, note_handle::TODO);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn note_cat_name_conflict_and_upgrade_merge() {
        let path = std::env::temp_dir().join(format!("nas-cat-unique-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");
        let first = RemoteNoteCat {
            nas_id: 8001,
            name: "工作".to_string(),
            color: "#6BA8A0".to_string(),
            od: 1,
            row_delete: row_delete::NO,
            modify_time: 1000,
            sync_time: 1000,
        };
        assert!(apply_remote_note_cat(&conn, &first, false)
            .await
            .expect("first cat"));
        let first_local = find_active_cat_by_name(&conn, "  工作  ", None)
            .await
            .expect("find by normalized name")
            .expect("exists");
        assert!(find_active_cat_by_name(&conn, "工作", Some(first_local.id))
            .await
            .expect("exclude self")
            .is_none());

        assert!(apply_remote_note_cat(
            &conn,
            &RemoteNoteCat {
                nas_id: 8002,
                name: "灵感".to_string(),
                color: String::new(),
                od: 2,
                sync_time: 1000,
                ..first.clone()
            },
            false,
        )
        .await
        .expect("other cat"));

        // 多设备并发创建同名目录：远端目录胜出，本地同名旧目录标删。
        let conflict = RemoteNoteCat {
            nas_id: 8003,
            name: "工作".to_string(),
            color: "#D4A574".to_string(),
            od: 3,
            sync_time: 2000,
            ..first.clone()
        };
        assert!(apply_remote_note_cat(&conn, &conflict, false)
            .await
            .expect("remote wins name conflict"));
        let cats = list_note_cats(&conn).await.expect("list cats");
        assert_eq!(cats.len(), 2);
        assert_eq!(cats.iter().filter(|c| c.name == "工作").count(), 1);
        let kept = find_active_cat_by_name(&conn, "工作", None)
            .await
            .expect("find kept cat")
            .expect("exists");
        assert_eq!(kept.nas_id, 8003);

        // 模拟 DB_VER 33 存量同名目录与挂在重复目录下的便签
        exec_sql(&conn, "DROP INDEX IF EXISTS IDX_nas_app_notes_cat_name")
            .await
            .expect("drop unique index");
        let dup_id = next_id();
        let time = now_millis();
        exec_sql(
            &conn,
            &format!(
                "INSERT INTO nas_app_notes_cat \
                 (id, name, color, od, nas_id, modify_time, row_delete, sync_time, \
                  sync_handle, sync_result, sync_message, row_status, create_time, update_time) \
                 VALUES ({dup_id}, '工作', '#336699', 4, 0, {time}, 0, 0, {}, {}, '', {}, {time}, {time})",
                crate::sync::model::note_handle::TODO,
                crate::sync::model::result::NONE,
                crate::sync::model::row_status::ENABLED,
            ),
        )
        .await
        .expect("legacy duplicate cat");
        let note = save_note(
            &conn,
            NoteInput {
                id: None,
                types: 1,
                title: "重复目录便签".to_string(),
                content: "正文".to_string(),
                folder: None,
                cat_id: dup_id,
                source: None,
                color: 0,
                pinned: false,
                archived: false,
                priority: 0,
                reminder_time: 0,
                source_id: None,
            },
        )
        .await
        .expect("legacy note");
        write_db_version(&conn, 33, "2026-12-29")
            .await
            .expect("write old version");

        setup_schema(&conn, &path).await.expect("upgrade to 34");

        let cats = list_note_cats(&conn).await.expect("list cats");
        assert_eq!(cats.len(), 2);
        assert_eq!(cats.iter().filter(|c| c.name == "工作").count(), 1);
        let reloaded = get_note(&conn, note.id)
            .await
            .expect("read note")
            .expect("exists");
        // 迁移保留 id 最小的一条（即远端目录 8003，其本地 id 也最小）
        assert_eq!(reloaded.cat_id, 8003);
        assert_eq!(reloaded.sync_handle, note_handle::TODO);
        assert_eq!(
            list_note_cats(&conn)
                .await
                .expect("list cats")
                .into_iter()
                .find(|c| c.name == "工作")
                .expect("kept work cat")
                .id,
            kept.id
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
