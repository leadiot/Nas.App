use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, DbErr, EntityTrait, QueryFilter, QueryOrder,
    Set,
};
use std::collections::{HashMap as Map, HashSet};

use crate::sync::model::{note_handle, result, row_delete, row_status};

use super::entities::nas_app_otp;
use super::{next_id, now_millis};

// =================== Otp ===================

/// 密钥存储算法，见 NasAppOtpDao.SECRET_ALG_PLAIN：当前仅支持明文。
pub const SECRET_ALG_PLAIN: i32 = 1;
/// 算法取值范围，见 NasAppOtpDao.ALGORITHM_*：1 SHA1 / 2 SHA256 / 3 SHA512。
const MIN_ALGORITHM: i32 = 1;
const MAX_ALGORITHM: i32 = 3;
const DEFAULT_ALGORITHM: i32 = 1;
/// 默认验证码位数，与 NasAppOtpDao 的字段默认值一致。
const DEFAULT_DIGITS: i32 = 6;
/// 界面只提供 4 / 6 / 8 三种位数。
const DIGITS_OPTIONS: [i32; 3] = [4, 6, 8];
/// 默认周期（秒）。
const DEFAULT_PERIOD: i32 = 30;
/// 周期上限，达到后按默认值处理。
const MAX_PERIOD: i32 = 1000;
/// 新增时密钥重复的错误文案，命令层据此转换成可直接展示的提示。
pub const SECRET_EXISTS: &str = "该令牌已存在";

/// 令牌的可编辑字段；nas_id / sync_time 仅供旧缓存导入恢复远端身份。
#[derive(Clone, Debug, Default)]
pub struct OtpInput {
    pub id: Option<i64>,
    /// 仅供旧缓存导入恢复远端身份，普通保存忽略。
    pub nas_id: i64,
    /// 仅供旧缓存导入恢复同步基线，普通保存忽略。
    pub sync_time: i64,
    pub issuer: String,
    pub account: String,
    pub secret: String,
    pub algorithm: i32,
    pub digits: i32,
    pub period: i32,
}

/// 远端令牌落库所需的字段。
#[derive(Clone, Debug, Default)]
pub struct RemoteOtp {
    pub nas_id: i64,
    pub issuer: String,
    pub account: String,
    pub secret: String,
    pub algorithm: i32,
    pub digits: i32,
    pub period: i32,
    pub row_delete: i32,
    pub modify_time: i64,
    pub sync_time: i64,
}

/// 密钥统一转大写并去掉空白，与原生保存前的处理一致。
pub fn normalize_secret(value: &str) -> String {
    value
        .chars()
        .filter(|ch| !ch.is_whitespace())
        .collect::<String>()
        .to_ascii_uppercase()
}

/// Base32 解码（RFC 4648）：只接受 A-Z 与 2-7，允许 = 填充与空白。
/// 返回 None 表示不是合法密钥。
pub fn decode_base32(text: &str) -> Option<Vec<u8>> {
    let mut buffer = 0u32;
    let mut bits = 0u32;
    let mut bytes = Vec::new();
    let mut padded = false;

    for ch in text.chars() {
        if ch.is_whitespace() {
            continue;
        }
        if ch == '=' {
            padded = true;
            continue;
        }
        // 填充之后不允许再出现数据字符。
        if padded {
            return None;
        }

        let upper = ch.to_ascii_uppercase();
        let value = match upper {
            'A'..='Z' => upper as u32 - 'A' as u32,
            '2'..='7' => upper as u32 - '2' as u32 + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | value;
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            bytes.push((buffer >> bits) as u8);
        }
    }

    if bytes.is_empty() { None } else { Some(bytes) }
}

fn otp_issuer(value: &str) -> Option<String> {
    let issuer = value.trim();
    if issuer.is_empty() {
        None
    } else {
        Some(issuer.to_string())
    }
}

fn clamp_algorithm(value: i32) -> i32 {
    if (MIN_ALGORITHM..=MAX_ALGORITHM).contains(&value) {
        value
    } else {
        DEFAULT_ALGORITHM
    }
}

fn clamp_digits(value: i32) -> i32 {
    if DIGITS_OPTIONS.contains(&value) {
        value
    } else {
        DEFAULT_DIGITS
    }
}

/// 周期非整数、小于 1 或超过上限时回落 30，与原生编辑页 parsePeriod 一致。
fn clamp_period(value: i32) -> i32 {
    if (1..MAX_PERIOD).contains(&value) {
        value
    } else {
        DEFAULT_PERIOD
    }
}

/// 写入全部可编辑字段；新增、编辑和远端覆盖共用同一套取值规则。
fn set_otp_fields(model: &mut nas_app_otp::ActiveModel, input: &OtpInput) {
    model.issuer = Set(otp_issuer(&input.issuer));
    model.account = Set(input.account.trim().to_string());
    model.secret = Set(normalize_secret(&input.secret));
    model.secret_alg = Set(SECRET_ALG_PLAIN);
    model.algorithm = Set(clamp_algorithm(input.algorithm));
    model.digits = Set(clamp_digits(input.digits));
    model.period = Set(clamp_period(input.period));
}

fn remote_input(remote: &RemoteOtp) -> OtpInput {
    OtpInput {
        id: None,
        nas_id: 0,
        sync_time: 0,
        issuer: remote.issuer.clone(),
        account: remote.account.clone(),
        secret: remote.secret.clone(),
        algorithm: remote.algorithm,
        digits: remote.digits,
        period: remote.period,
    }
}

/// 本地令牌列表，按修改时间倒序，与原生 NasAppTotpManager 一致。
pub async fn list_otp(conn: &DatabaseConnection) -> Result<Vec<nas_app_otp::Model>, DbErr> {
    nas_app_otp::Entity::find()
        .filter(nas_app_otp::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_otp::Column::RowDelete.ne(row_delete::YES))
        .order_by_desc(nas_app_otp::Column::ModifyTime)
        .order_by_desc(nas_app_otp::Column::Id)
        .all(conn)
        .await
}

pub async fn get_otp(
    conn: &DatabaseConnection,
    id: i64,
) -> Result<Option<nas_app_otp::Model>, DbErr> {
    nas_app_otp::Entity::find_by_id(id).one(conn).await
}

/// 按密钥查询未删除的令牌，用于新增去重。
pub async fn get_otp_by_secret(
    conn: &DatabaseConnection,
    secret: &str,
) -> Result<Option<nas_app_otp::Model>, DbErr> {
    nas_app_otp::Entity::find()
        .filter(nas_app_otp::Column::Secret.eq(normalize_secret(secret)))
        .filter(nas_app_otp::Column::RowStatus.ne(row_status::DELETED))
        .filter(nas_app_otp::Column::RowDelete.ne(row_delete::YES))
        .one(conn)
        .await
}

/// 新增或更新令牌；更新后重置为待同步状态，新增时按密钥去重。
pub async fn save_otp(
    conn: &DatabaseConnection,
    input: OtpInput,
) -> Result<nas_app_otp::Model, DbErr> {
    let time = now_millis();

    if let Some(id) = input.id {
        if let Some(existing) = nas_app_otp::Entity::find_by_id(id).one(conn).await? {
            let mut model: nas_app_otp::ActiveModel = existing.into();
            set_otp_fields(&mut model, &input);
            model.modify_time = Set(time);
            model.update_time = Set(time);
            model.sync_handle = Set(note_handle::TODO);
            model.sync_result = Set(result::NONE);
            model.sync_message = Set(String::new());
            model.update(conn).await?;

            return get_otp(conn, id)
                .await?
                .ok_or_else(|| DbErr::RecordNotFound(format!("令牌 {id} 不存在")));
        }
    }

    let secret = normalize_secret(&input.secret);
    if get_otp_by_secret(conn, &secret).await?.is_some() {
        return Err(DbErr::Custom(SECRET_EXISTS.to_string()));
    }

    let mut model = nas_app_otp::ActiveModel {
        id: Set(next_id()),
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
        ..Default::default()
    };
    set_otp_fields(&mut model, &input);
    model.insert(conn).await
}

/// 删除令牌：未上传的物理删除，已上传的标记为待同步的逻辑删除。
pub async fn delete_otp(conn: &DatabaseConnection, ids: &[i64]) -> Result<u64, DbErr> {
    let mut affected = 0u64;

    for id in ids {
        let Some(existing) = nas_app_otp::Entity::find_by_id(*id).one(conn).await? else {
            continue;
        };

        if existing.nas_id == 0 {
            affected += nas_app_otp::Entity::delete_by_id(*id)
                .exec(conn)
                .await?
                .rows_affected;
            continue;
        }

        let time = now_millis();
        let mut model: nas_app_otp::ActiveModel = existing.into();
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

/// 批量导入按密钥去重 upsert，返回实际处理数量。
pub async fn import_otp(conn: &DatabaseConnection, inputs: &[OtpInput]) -> Result<u32, DbErr> {
    let existing = nas_app_otp::Entity::find()
        .filter(nas_app_otp::Column::RowStatus.ne(row_status::DELETED))
        .all(conn)
        .await?;
    let mut existing_by_secret: Map<String, nas_app_otp::Model> = Map::new();
    let mut nas_ids = HashSet::new();
    for item in existing {
        if item.nas_id > 0 {
            nas_ids.insert(item.nas_id);
        }
        existing_by_secret.insert(normalize_secret(&item.secret), item);
    }

    let mut affected = 0u32;
    for input in inputs {
        let secret = normalize_secret(&input.secret);
        // 没有密钥的旧缓存无法去重，与原生一样跳过。
        if secret.is_empty() {
            continue;
        }
        let existing_id = existing_by_secret
            .get(&secret)
            .map(|item: &nas_app_otp::Model| item.id);

        let cache_nas_id = input.nas_id;
        let cache_sync_time = input.sync_time;
        // 服务端编号已被其他本地记录占用时丢弃，避免两条记录指向同一远端数据。
        if existing_id.is_none() && cache_nas_id > 0 && nas_ids.contains(&cache_nas_id) {
            continue;
        }

        let mut item_input = input.clone();
        item_input.id = existing_id;
        item_input.secret = secret.clone();
        let saved = save_otp(conn, item_input).await?;

        // 旧缓存只在新插入且 nasId 尚未绑定其他本地记录时恢复同步基线。
        let saved = if existing_id.is_none() && cache_nas_id > 0 {
            let mut model: nas_app_otp::ActiveModel = saved.into();
            model.nas_id = Set(cache_nas_id);
            model.sync_time = Set(cache_sync_time);
            model.sync_handle = Set(note_handle::DONE);
            model.sync_result = Set(result::SUCCESS);
            model.sync_message = Set(String::new());
            model.update(conn).await?
        } else {
            saved
        };
        if saved.nas_id > 0 {
            nas_ids.insert(saved.nas_id);
        }
        existing_by_secret.insert(secret, saved);
        affected += 1;
    }

    Ok(affected)
}

/// 需要上传的令牌（含逻辑删除的记录），按本地编号升序与原生一致。
pub async fn list_otp_todo(conn: &DatabaseConnection) -> Result<Vec<nas_app_otp::Model>, DbErr> {
    nas_app_otp::Entity::find()
        .filter(nas_app_otp::Column::SyncHandle.eq(note_handle::TODO))
        .filter(nas_app_otp::Column::RowStatus.ne(row_status::DELETED))
        .order_by_asc(nas_app_otp::Column::Id)
        .all(conn)
        .await
}

/// 网络或未知结果失败时保留 TODO，等待下次重试。
pub async fn mark_otp_sync_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_otp::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_otp::ActiveModel = existing.into();
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

/// NOT_FOUND 不再重试，与原生端一样结束待同步状态。
pub async fn mark_otp_sync_terminal_failure(
    conn: &DatabaseConnection,
    id: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_otp::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_otp::ActiveModel = existing.into();
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::FAILURE);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

pub async fn mark_otp_sync_done(
    conn: &DatabaseConnection,
    id: i64,
    nas_id: i64,
    sync_time: i64,
    message: &str,
) -> Result<(), DbErr> {
    let Some(existing) = nas_app_otp::Entity::find_by_id(id).one(conn).await? else {
        return Ok(());
    };

    let mut model: nas_app_otp::ActiveModel = existing.into();
    model.nas_id = Set(nas_id);
    model.sync_time = Set(sync_time);
    model.sync_handle = Set(note_handle::DONE);
    model.sync_result = Set(result::SUCCESS);
    model.sync_message = Set(message.to_string());
    model.update(conn).await?;
    Ok(())
}

/// 落库远端令牌：普通拉取保留本地 TODO，REJECTED 通过 force 强制覆盖。
pub async fn apply_remote_otp(
    conn: &DatabaseConnection,
    remote: &RemoteOtp,
    force: bool,
) -> Result<bool, DbErr> {
    let input = remote_input(remote);
    let now = now_millis();

    let existing = nas_app_otp::Entity::find()
        .filter(nas_app_otp::Column::NasId.eq(remote.nas_id))
        .one(conn)
        .await?;

    let Some(local) = existing else {
        let mut model = nas_app_otp::ActiveModel {
            id: Set(next_id()),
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
            ..Default::default()
        };
        set_otp_fields(&mut model, &input);
        model.insert(conn).await?;
        return Ok(true);
    };

    if !force && local.sync_handle == note_handle::TODO {
        return Ok(false);
    }
    if !force && remote.sync_time == local.sync_time {
        return Ok(false);
    }

    let mut model: nas_app_otp::ActiveModel = local.into();
    set_otp_fields(&mut model, &input);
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

#[cfg(test)]
mod otp_tests {
    use super::super::schema::{init, remove_test_database};
    use super::*;

    fn input(account: &str, secret: &str) -> OtpInput {
        OtpInput {
            account: account.to_string(),
            secret: secret.to_string(),
            ..Default::default()
        }
    }

    fn remote(nas_id: i64, sync_time: i64, issuer: &str) -> RemoteOtp {
        RemoteOtp {
            nas_id,
            issuer: issuer.to_string(),
            account: "user@example.com".to_string(),
            secret: "JBSWY3DPEHPK3PXP".to_string(),
            algorithm: 1,
            digits: 6,
            period: 30,
            row_delete: row_delete::NO,
            modify_time: sync_time,
            sync_time,
            ..Default::default()
        }
    }

    #[tokio::test]
    async fn saves_edits_and_sorts_otp() {
        let path = std::env::temp_dir().join(format!("nas-otp-save-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_otp(&conn, input("user@example.com", "jbswy3dpehpk3pxp"))
            .await
            .expect("insert otp");
        assert_eq!(saved.secret, "JBSWY3DPEHPK3PXP");
        assert_eq!(saved.secret_alg, SECRET_ALG_PLAIN);
        assert_eq!(saved.algorithm, DEFAULT_ALGORITHM);
        assert_eq!(saved.digits, DEFAULT_DIGITS);
        assert_eq!(saved.period, DEFAULT_PERIOD);
        assert_eq!(saved.issuer, None);
        assert_eq!(saved.sync_handle, note_handle::TODO);
        assert_eq!(saved.sync_result, result::NONE);
        assert_eq!(saved.nas_id, 0);
        assert_eq!(saved.sync_time, 0);
        assert_eq!(saved.row_delete, row_delete::NO);

        let first_modify = saved.modify_time;
        let mut edit = input("other@example.com", "JBSWY3DPEHPK3PXP");
        edit.id = Some(saved.id);
        edit.issuer = " GitHub ".to_string();
        edit.algorithm = 2;
        edit.digits = 8;
        edit.period = 60;
        let edited = save_otp(&conn, edit).await.expect("edit otp");
        assert_eq!(edited.id, saved.id);
        assert_eq!(edited.issuer.as_deref(), Some("GitHub"));
        assert_eq!(edited.account, "other@example.com");
        assert_eq!(edited.algorithm, 2);
        assert_eq!(edited.digits, 8);
        assert_eq!(edited.period, 60);
        assert_eq!(edited.sync_handle, note_handle::TODO);
        assert_eq!(edited.sync_result, result::NONE);
        assert_eq!(edited.sync_message, "");
        assert!(edited.modify_time >= first_modify);
        assert_eq!(edited.modify_time, edited.update_time);

        let later = save_otp(&conn, input("third@example.com", "MFRGGZDFMZTWQ2LK"))
            .await
            .expect("insert later otp");
        let ids: Vec<i64> = list_otp(&conn)
            .await
            .expect("list otp")
            .into_iter()
            .map(|item| item.id)
            .collect();
        assert_eq!(ids, vec![later.id, edited.id]);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn clamps_algorithm_digits_and_period() {
        let path = std::env::temp_dir().join(format!("nas-otp-clamp-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut bad = input("user@example.com", "JBSWY3DPEHPK3PXP");
        bad.algorithm = 9;
        bad.digits = 5;
        bad.period = 0;
        let saved = save_otp(&conn, bad).await.expect("insert otp");
        assert_eq!(saved.algorithm, DEFAULT_ALGORITHM);
        assert_eq!(saved.digits, DEFAULT_DIGITS);
        assert_eq!(saved.period, DEFAULT_PERIOD);

        let mut over = input("second@example.com", "MFRGGZDFMZTWQ2LK");
        over.period = 1000;
        let over = save_otp(&conn, over).await.expect("insert otp");
        assert_eq!(over.period, DEFAULT_PERIOD);

        let mut valid = input("third@example.com", "GEZDGNBVGY3TQOJQ");
        valid.digits = 4;
        valid.period = 999;
        let valid = save_otp(&conn, valid).await.expect("insert otp");
        assert_eq!(valid.digits, 4);
        assert_eq!(valid.period, 999);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn rejects_duplicate_secret() {
        let path = std::env::temp_dir().join(format!("nas-otp-dup-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        save_otp(&conn, input("user@example.com", "jbswy3dpehpk3pxp"))
            .await
            .expect("insert otp");
        let error = save_otp(&conn, input("other@example.com", " JBSWY3DP EHPK3PXP "))
            .await
            .expect_err("duplicate secret");
        assert!(matches!(error, DbErr::Custom(ref message) if message == SECRET_EXISTS));
        assert_eq!(list_otp(&conn).await.expect("list").len(), 1);

        // 已删除的令牌不再占用密钥。
        let saved = list_otp(&conn).await.expect("list").remove(0);
        delete_otp(&conn, &[saved.id]).await.expect("delete");
        save_otp(&conn, input("other@example.com", "JBSWY3DPEHPK3PXP"))
            .await
            .expect("reuse deleted secret");

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[test]
    fn validates_base32_secret() {
        assert_eq!(
            decode_base32("JBSWY3DPEHPK3PXP").expect("decode"),
            b"Hello!\xDE\xAD\xBE\xEF"
        );
        assert_eq!(decode_base32("jbswy3dp ehpk3pxp").expect("decode"), {
            let mut bytes = b"Hello!".to_vec();
            bytes.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF]);
            bytes
        });
        assert!(decode_base32("MZXW6===").is_some());
        assert!(decode_base32("MZXW6YQ=").is_some());

        assert!(decode_base32("").is_none());
        assert!(decode_base32("   ").is_none());
        assert!(decode_base32("JBSW1YDP").is_none());
        assert!(decode_base32("JBSW8YDP").is_none());
        assert!(decode_base32("JBSW-YDP").is_none());
        assert!(decode_base32("MZXW6===MZXW6").is_none());
    }

    #[tokio::test]
    async fn local_otp_delete_is_physical_and_uploaded_is_logical() {
        let path = std::env::temp_dir().join(format!("nas-otp-delete-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let local = save_otp(&conn, input("user@example.com", "JBSWY3DPEHPK3PXP"))
            .await
            .expect("insert otp");
        assert_eq!(
            delete_otp(&conn, &[local.id])
                .await
                .expect("physical delete"),
            1
        );
        assert!(get_otp(&conn, local.id).await.expect("read").is_none());

        let uploaded = save_otp(&conn, input("second@example.com", "MFRGGZDFMZTWQ2LK"))
            .await
            .expect("insert otp");
        mark_otp_sync_done(&conn, uploaded.id, 7001, 1000, "数据同步完成！")
            .await
            .expect("mark done");
        assert_eq!(delete_otp(&conn, &[uploaded.id]).await.expect("delete"), 1);

        let row = get_otp(&conn, uploaded.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.row_delete, row_delete::YES);
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert_eq!(row.sync_result, result::NONE);
        assert!(list_otp(&conn).await.expect("list").is_empty());
        assert!(
            list_otp_todo(&conn)
                .await
                .expect("todo")
                .iter()
                .any(|item| item.id == uploaded.id)
        );

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn import_upserts_by_secret_and_restores_legacy_identity() {
        let path = std::env::temp_dir().join(format!("nas-otp-import-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let mut cached = input("cached@example.com", "JBSWY3DPEHPK3PXP");
        cached.issuer = "GitHub".to_string();
        cached.nas_id = 9001;
        cached.sync_time = 12345;
        let mut fresh = input("fresh@example.com", "MFRGGZDFMZTWQ2LK");
        fresh.sync_time = 23456;
        let mut duplicate_remote = input("duplicate@example.com", "GEZDGNBVGY3TQOJQ");
        duplicate_remote.nas_id = 9001;
        duplicate_remote.sync_time = 34567;
        let blank = input("blank@example.com", "  ");

        assert_eq!(
            import_otp(&conn, &[cached, fresh, duplicate_remote, blank])
                .await
                .expect("import"),
            2
        );

        let rows = list_otp(&conn).await.expect("list");
        assert_eq!(rows.len(), 2);
        let cached = rows
            .iter()
            .find(|row| row.secret == "JBSWY3DPEHPK3PXP")
            .expect("cached row");
        assert_eq!(cached.nas_id, 9001);
        assert_eq!(cached.sync_time, 12345);
        assert_eq!(cached.sync_handle, note_handle::DONE);
        assert_eq!(cached.sync_result, result::SUCCESS);

        let fresh = rows
            .iter()
            .find(|row| row.secret == "MFRGGZDFMZTWQ2LK")
            .expect("fresh row");
        assert_eq!(fresh.nas_id, 0);
        assert_eq!(fresh.sync_time, 0);
        assert_eq!(fresh.sync_handle, note_handle::TODO);

        // 重复导入按密钥 upsert，不会新增记录。
        assert_eq!(
            import_otp(&conn, &[input("cached@example.com", "jbswy3dp ehpk3pxp")])
                .await
                .expect("reimport"),
            1
        );
        let rows = list_otp(&conn).await.expect("list");
        assert_eq!(rows.len(), 2);
        let cached = rows
            .iter()
            .find(|row| row.secret == "JBSWY3DPEHPK3PXP")
            .expect("cached row");
        assert_eq!(cached.sync_handle, note_handle::TODO);
        assert_eq!(cached.nas_id, 9001);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn pull_preserves_todo_and_rejected_force_overwrites() {
        let path = std::env::temp_dir().join(format!("nas-otp-remote-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let saved = save_otp(&conn, input("user@example.com", "JBSWY3DPEHPK3PXP"))
            .await
            .expect("insert otp");
        mark_otp_sync_done(&conn, saved.id, 9001, 1000, "数据同步完成！")
            .await
            .expect("mark done");
        let mut edit = input("user@example.com", "JBSWY3DPEHPK3PXP");
        edit.id = Some(saved.id);
        edit.issuer = "本地修改".to_string();
        save_otp(&conn, edit).await.expect("local edit");

        assert!(
            !apply_remote_otp(&conn, &remote(9001, 2000, "远端较新"), false)
                .await
                .expect("protect todo")
        );
        let local = get_otp(&conn, saved.id).await.expect("read").expect("kept");
        assert_eq!(local.issuer.as_deref(), Some("本地修改"));
        assert_eq!(local.sync_handle, note_handle::TODO);

        assert!(
            apply_remote_otp(&conn, &remote(9001, 1000, "服务端版本"), true)
                .await
                .expect("force rejected version")
        );
        let overwritten = get_otp(&conn, saved.id).await.expect("read").expect("kept");
        assert_eq!(overwritten.issuer.as_deref(), Some("服务端版本"));
        assert_eq!(overwritten.sync_handle, note_handle::DONE);
        assert_eq!(overwritten.sync_result, result::SUCCESS);
        assert_eq!(overwritten.sync_time, 1000);

        assert!(
            !apply_remote_otp(&conn, &remote(9001, 1000, "重复数据"), false)
                .await
                .expect("same baseline")
        );
        assert_eq!(list_otp(&conn).await.expect("list").len(), 1);

        // 新远端记录直接落库，不需要本地待上传记录。
        assert!(
            apply_remote_otp(&conn, &remote(9002, 3000, "远端新增"), false)
                .await
                .expect("insert remote")
        );
        let rows = list_otp(&conn).await.expect("list");
        assert_eq!(rows.len(), 2);
        let inserted = rows
            .iter()
            .find(|row| row.nas_id == 9002)
            .expect("remote row");
        assert_eq!(inserted.issuer.as_deref(), Some("远端新增"));
        assert_eq!(inserted.sync_handle, note_handle::DONE);

        conn.close().await.ok();
        remove_test_database(&path);
    }

    #[tokio::test]
    async fn network_failure_keeps_todo_but_not_found_finishes_it() {
        let path = std::env::temp_dir().join(format!("nas-otp-failure-{}.db", next_id()));
        let conn = init(&path).await.expect("open temp database");

        let network = save_otp(&conn, input("user@example.com", "JBSWY3DPEHPK3PXP"))
            .await
            .expect("insert otp");
        mark_otp_sync_failure(&conn, network.id, "网络错误")
            .await
            .expect("network failure");
        let row = get_otp(&conn, network.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.sync_handle, note_handle::TODO);
        assert_eq!(row.sync_result, result::FAILURE);
        assert_eq!(row.sync_message, "网络错误");

        mark_otp_sync_terminal_failure(&conn, network.id, "服务端返回找不到数据！")
            .await
            .expect("terminal failure");
        let row = get_otp(&conn, network.id)
            .await
            .expect("read")
            .expect("kept");
        assert_eq!(row.sync_handle, note_handle::DONE);
        assert_eq!(row.sync_result, result::FAILURE);
        assert!(list_otp_todo(&conn).await.expect("todo").is_empty());

        conn.close().await.ok();
        remove_test_database(&path);
    }
}
