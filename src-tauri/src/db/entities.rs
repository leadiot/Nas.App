// =================== Entity Definition ===================

pub mod scm_config {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 本地键值配置，记录创建与更新时间（毫秒）。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "scm_config")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub key: String,
        pub value: String,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_cfg_config {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasCfgConfigDao 保持一致：id / key / value。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_cfg_config")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        #[sea_orm(column_type = "String(StringLen::N(64))")]
        pub key: String,
        #[sea_orm(column_type = "String(StringLen::N(512))")]
        pub value: String,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_cfg_folder {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasCfgFolderDao（nas_cfg_folder）字段保持一致，便于直接复用旧库。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_cfg_folder")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub terminal_id: i64,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub name: String,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub local_path: String,
        /// 远端节点，见 NasNodeEnums：4 设备 / 6 私密 / 7 公共。
        pub remote_node: i32,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub remote_path: String,
        /// 同步方向，见 NasSyncEnums。
        pub sync: i32,
        /// 增量同步，见 ScmBoolEnum。
        pub inc: i32,
        /// 冲突策略，见 NasCssEnum。
        pub css: i32,
        /// 删除策略，见 NasDssEnum。
        pub dss: i32,
        /// 周期类型，见 ScmFeqTypeEnum。
        pub feq_type: i32,
        pub feq_qty: i32,
        /// 周期单位，见 ScmFeqUnitEnum。
        pub feq_unit: i32,
        pub last_time: i64,
        pub next_time: i64,
        /// 是否自动清理，见 ScmBoolEnum。
        pub auto_clean: i32,
        pub keep_days: i32,
        /// 是否包含所有类型，见 ScmBoolEnum。
        pub include_all: i32,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub include_cats: Option<String>,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub include_exts: Option<String>,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub include_docs: Option<String>,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub include_dirs: Option<String>,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub exclude_cats: Option<String>,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub exclude_exts: Option<String>,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub exclude_docs: Option<String>,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub exclude_dirs: Option<String>,
        pub min_size: i64,
        pub max_size: i64,
        /// 本地规则版本，nas_cfg_sync_rule 每次变更递增。
        pub rules_version: i64,
        /// 最近一次成功备份到服务端的规则版本。
        pub rules_backup_version: i64,
        /// 监控状态，见 NasWatchEnums。
        pub watch: i32,
        pub res_id: i64,
        pub log_id: i64,
        pub error_code: i32,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub error_message: Option<String>,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_cfg_sync_rule {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 同步目录的过滤规则，一行一条；按 sort_order 决定后匹配覆盖先匹配。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_cfg_sync_rule")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub folder_id: i64,
        #[sea_orm(column_type = "Text")]
        pub pattern: String,
        pub sort_order: i32,
        pub enabled: i32,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_media_cursor {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 相册备份水位线，仅存在于本地，记录 MediaStore 的增量与校准进度。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_media_cursor")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub folder_id: i64,
        /// MediaStore volume，目前固定 external_primary。
        pub volume: String,
        /// 上次校准时的 MediaStore.getGeneration()，0 表示尚未校准。
        pub generation: i64,
        /// 增量查询见过的最大 _id。
        pub max_id: i64,
        /// 增量查询见过的最大 DATE_MODIFIED，单位为秒，与 MediaStore 一致。
        pub max_date_modified: i64,
        pub last_reconcile: i64,
        /// Android 14 部分照片授权：1 表示只能看到用户选中的媒体。
        pub partial_access: i32,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_media_item {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 相册媒体索引：键为 MediaStore._id，用于幂等判定与删除检测。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_media_item")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub folder_id: i64,
        pub media_id: i64,
        pub uri: String,
        pub name: String,
        /// 远端映射键，等于 RELATIVE_PATH + DISPLAY_NAME 的虚拟路径。
        pub virtual_path: String,
        pub size: i64,
        /// 秒级，与 MediaStore.DATE_MODIFIED 对齐。
        pub date_modified: i64,
        /// 1 图片 / 2 视频。
        pub media_type: i32,
        /// 标记-清除法的批次号：小于当前 generation 的行即为消失的行。
        pub seen_generation: i64,
        pub res_id: i64,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_log_file {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasLogFileDao（nas_log_file）字段保持一致，便于直接复用旧库。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_log_file")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub folder_id: i64,
        pub dir_id: i64,
        pub res_id: i64,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub name: String,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub path: String,
        #[sea_orm(column_type = "String(StringLen::N(64))")]
        pub hash: Option<String>,
        pub size: i64,
        pub modify_time: i64,
        /// 文件类型，见 ScmFileTypeEnum：10 目录 / 20 文件。
        #[sea_orm(column_name = "type")]
        pub file_type: i32,
        /// 文档分类，见 ScmFileKindEnum。
        pub kind: i32,
        /// 操作，见 NasOptEnums。
        pub opt: i32,
        /// 方向，见 NasDirEnums。
        pub dir: i32,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub src: Option<String>,
        /// 同步状态，见 ScmHandleEnum。
        pub handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub result: i32,
        pub chunk_qty: i32,
        pub retry_qty: i32,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub message: Option<String>,
        /// 日志来源，见 sync::model::source：1 系统事件 / 2 用户事件。
        pub source: i32,
        /// 来源备注，记录可读的来源说明（区别于系统自用的 message）。
        #[sea_orm(column_type = "String(StringLen::N(512))")]
        pub remark: Option<String>,
        pub ver: i64,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub update_time: i64,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_res_file {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasResFileDao（nas_res_file）字段保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_res_file")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub folder_id: i64,
        pub dir_id: i64,
        /// 10 目录 / 20 文件。
        #[sea_orm(column_name = "type")]
        pub file_type: i32,
        /// 文档分类，见 ScmFileKindEnum。
        pub kind: i32,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub name: String,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub label: String,
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub path: String,
        #[sea_orm(column_type = "String(StringLen::N(64))")]
        pub hash: Option<String>,
        pub size: i64,
        pub modify_time: i64,
        /// 扫描状态，见 NasScanEnum。
        pub scan: i32,
        /// 处理状态，对应 ScmHandleEnum：1 待处理、2 暂停、3 进行中、4 已完成。
        pub handle: i32,
        pub p_delete: i32,
        pub s_delete: i32,
        pub is_delete: i32,
        pub is_conflict: i32,
        pub nas_id: i64,
        pub ver: i64,
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_notes {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 本地便签，字段与旧版 NasAppNotesDao（nas_app_notes）保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_notes")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 来源系统中的真实 ID，用于恢复时更新指定系统记录；与文件 res_id 区分。
        pub source_id: String,
        /// 终端类型，见 ScmClientType。
        pub client: i32,
        /// 便签类型：1 纯文本 / 2 HTML / 3 Markdown。
        pub types: i32,
        pub title: String,
        pub content: Option<String>,
        pub preview: String,
        pub folder: String,
        /// 便签目录编号，0 表示未分类；组织口径以此为准，folder 仅兼容透传。
        pub cat_id: i64,
        pub source: Option<String>,
        pub color: i32,
        pub date_created: i64,
        pub date_modified: i64,
        pub reminder_time: i64,
        pub pinned: bool,
        pub archived: bool,
        /// 优先级：0 普通 / 1 重要 / 2 紧急。
        pub priority: i32,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        pub modify_time: i64,
        /// 删除标记，见 ScmRowDeleteEnum。
        pub row_delete: i32,
        pub sync_time: i64,
        /// 同步状态，见旧版 ScmConstats。
        pub sync_handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub sync_result: i32,
        pub sync_message: String,
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_notes_cat {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 便签目录主档：目录名与颜色随 /NasSyncNotesCat 跨设备同步。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_notes_cat")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub name: String,
        /// 预设色板十六进制（如 #6BA8A0），空表示无色条。
        pub color: String,
        pub od: i32,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        pub modify_time: i64,
        /// 删除标记，见 ScmRowDeleteEnum。
        pub row_delete: i32,
        pub sync_time: i64,
        /// 同步状态，见 note_handle。
        pub sync_handle: i32,
        pub sync_result: i32,
        pub sync_message: String,
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_contacts {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 本地联系人，字段与旧版 NasAppContactsDao（nas_app_contacts）保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_contacts")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 来源系统中的真实 ID，配合 source 去重，用于恢复时更新指定系统记录。
        pub source_id: String,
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
        /// List<Map<String, String>> 的 JSON 字符串。
        pub phones: String,
        pub emails: String,
        pub addresses: String,
        pub im_addresses: String,
        pub dates: String,
        pub source: Option<String>,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        pub modify_time: i64,
        pub row_delete: i32,
        pub sync_time: i64,
        /// 同步状态：1 待同步 / 3 已完成。
        pub sync_handle: i32,
        pub sync_result: i32,
        pub sync_message: String,
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_sms {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 本地短信，字段与旧版 NasAppSmsDao（nas_app_sms）保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_sms")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 来源系统中的真实 ID（如系统短信 _ID），配合 source 去重，用于恢复时更新指定系统记录。
        pub source_id: String,
        /// 对方号码。
        pub address: String,
        /// 短信正文。
        pub body: String,
        /// 接收/发送时间戳（毫秒）。
        pub date: i64,
        /// 短信类型：1 收件箱 2 已发送 3 草稿 4 发件箱 5 发送失败 6 待发送。
        #[sea_orm(column_name = "type")]
        pub sms_type: i32,
        /// 联系人编号（系统通讯录 raw contact id）。
        pub person: String,
        /// 会话编号。
        pub thread_id: String,
        /// 协议：0 SMS 1 MMS。
        pub protocol: i32,
        /// 是否已读：0 未读 1 已读。
        pub read: i32,
        /// 状态：-1 接收 0 完整 2 待发送 3 队列 5 发送中 6 待发送。
        pub status: i32,
        /// 用户是否已查看：0 未查看 1 已查看。
        pub seen: i32,
        pub subject: String,
        /// 短信服务中心。
        pub service_center: String,
        /// 是否锁定：0 否 1 是。
        pub locked: i32,
        pub error_code: i32,
        /// 发送时间戳（毫秒）。
        pub date_sent: i64,
        pub creator: String,
        pub priority: i32,
        pub reply_path_present: String,
        /// 送达日期（毫秒）。
        pub delivery_date: i64,
        /// 锁定状态。
        pub locked_as: i32,
        /// 来源应用，新建固定为 nas。
        pub source: Option<String>,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        pub modify_time: i64,
        pub row_delete: i32,
        pub sync_time: i64,
        /// 同步状态：1 待同步 / 3 已完成。
        pub sync_handle: i32,
        pub sync_result: i32,
        pub sync_message: String,
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_otp {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 本地 TOTP 令牌，字段与旧版 NasAppOtpDao（nas_app_otp）保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_otp")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 发行方（如 Google、GitHub），允许为空。
        pub issuer: Option<String>,
        /// 账号。
        pub account: String,
        /// 密钥，Base32 编码。
        pub secret: String,
        /// 密钥存储算法：1 表示明文，见 NasAppOtpDao.SECRET_ALG_PLAIN。
        pub secret_alg: i32,
        /// 算法：1=SHA1 2=SHA256 3=SHA512。
        pub algorithm: i32,
        /// 验证码位数：4 / 6 / 8。
        pub digits: i32,
        /// 周期（秒）。
        pub period: i32,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        pub modify_time: i64,
        pub row_delete: i32,
        pub sync_time: i64,
        /// 同步状态：1 待同步 / 3 已完成。
        pub sync_handle: i32,
        pub sync_result: i32,
        pub sync_message: String,
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_gtd_header {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasAppGtdHeaderDao（nas_app_gtd_header）字段保持一致。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_gtd_header")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 分类编号，当前没有分类接口，固定为 0。
        pub cat_id: i64,
        pub title: String,
        pub remark: Option<String>,
        /// 紧要性：1 紧急且重要，4 不重要不紧急。
        pub criticality: i32,
        /// 优先级：1 低 / 2 中 / 3 高。
        pub priority: i32,
        /// 提醒，见 ScmGtdRemindEnum。
        pub remind: i32,
        /// 周期表达式。
        pub cron: Option<String>,
        /// 通知方式，见 ScmGtdNoticeEnum。
        pub notice: i32,
        /// 上次执行时间（毫秒）。
        pub last_time: i64,
        /// 下次/截止时间（毫秒）。
        pub next_time: i64,
        /// 任务状态，见 ScmGtdHandleEnum。
        pub handle: i32,
        /// 来源，新建固定为 nas。
        pub source: Option<String>,
        /// 服务端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        /// 删除标记，见 ScmRowDeleteEnum。
        pub row_delete: i32,
        /// 本地修改时间（毫秒）。
        pub modify_time: i64,
        /// 服务端同步基线时间（毫秒）。
        pub sync_time: i64,
        /// 同步状态：1 待同步 / 3 已完成。
        pub sync_handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub sync_result: i32,
        pub sync_message: String,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_gtd_detail {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 与旧版 NasAppGtdDetailDao（nas_app_gtd_detail）字段保持一致，仅本地保存。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_gtd_detail")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub header_id: i64,
        /// 明细时间（毫秒）。
        pub time: i64,
        pub title: Option<String>,
        pub remark: Option<String>,
        pub priority: i32,
        pub remind: i32,
        pub notice: i32,
        /// 任务状态，见 ScmGtdHandleEnum。
        pub handle: i32,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_music_header {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 本地歌单头档：默认歌单「我喜欢」随同步一起上传，靠 is_default 标记。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_music_header")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub name: String,
        /// 是否为默认歌单（我喜欢），见 ScmBoolEnum。
        pub is_default: i32,
        /// 展示排序（order of display），默认歌单固定 0。
        pub od: i32,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        /// 删除标记，见 ScmRowDeleteEnum。
        pub row_delete: i32,
        /// 同步状态：1 待同步 / 3 已完成。
        pub sync_handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub sync_result: i32,
        #[sea_orm(column_type = "String(StringLen::N(512))")]
        pub sync_message: String,
        /// 业务更新时间（毫秒）。
        pub modify_time: i64,
        /// 同步成功时间（毫秒）。
        pub sync_time: i64,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_app_music_detail {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 歌单曲目：res_id 指向远端文件编号，本地文件用 url 记录真实路径。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_app_music_detail")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 远端记录编号，0 表示尚未上传。
        pub nas_id: i64,
        /// 所属歌单的本地编号。
        pub header_id: i64,
        /// 远端文件编号，本地文件为 0。
        pub res_id: i64,
        #[sea_orm(column_type = "String(StringLen::N(256))")]
        pub name: String,
        /// 是否为本地文件，见 ScmBoolEnum。
        pub local: i32,
        /// 本地文件路径；远端文件留空，播放时按 res_id 取直链。
        #[sea_orm(column_type = "String(StringLen::N(1024))")]
        pub url: String,
        /// 展示排序（order of display）。
        pub od: i32,
        /// 数据状态，见 ScmRowStatusEnum。
        pub row_status: i32,
        /// 删除标记，见 ScmRowDeleteEnum。
        pub row_delete: i32,
        /// 同步状态：1 待同步 / 3 已完成。
        pub sync_handle: i32,
        /// 同步结果，见 ScmResultEnum。
        pub sync_result: i32,
        #[sea_orm(column_type = "String(StringLen::N(512))")]
        pub sync_message: String,
        /// 业务更新时间（毫秒）。
        pub modify_time: i64,
        /// 同步成功时间（毫秒）。
        pub sync_time: i64,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_log_access {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 首页「最近看过」：记录用户实际打开过的文件（对齐旧客户端 nas_log_access）。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_log_access")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        /// 0=本地文件，1=远端文件
        pub res_type: i32,
        /// 远端资源编号（本地文件为空）
        pub res_id: String,
        pub kind: i32,
        pub name: String,
        /// 展示用相对路径
        pub path: String,
        /// 可打开的真实路径或远端标识
        pub real_path: String,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_log_search {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 首页搜索页的历史关键字（最多保留 20 条）。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_log_search")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        pub id: i64,
        pub keyword: String,
        pub create_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}

pub mod nas_cfg_quick_entry {
    use sea_orm::entity::prelude::*;
    use serde::{Deserialize, Serialize};

    /// 首页快捷入口的本地个性化状态：显隐、置顶、自定义顺序与累计使用频次。
    /// code 为不透明主键：内置 builtin:<slug>，未来市场为全局唯一码；来源由目录 source 表达。
    #[derive(Clone, Debug, PartialEq, DeriveEntityModel, Serialize, Deserialize)]
    #[sea_orm(table_name = "nas_cfg_quick_entry")]
    pub struct Model {
        #[sea_orm(primary_key, auto_increment = false)]
        #[sea_orm(column_type = "String(StringLen::N(64))")]
        pub code: String,
        /// 是否由用户在管理面板显式保存过（区分仅由统计产生的行），见 ScmBoolEnum。
        pub managed: i32,
        /// 是否在首页显示，见 ScmBoolEnum（1 否 / 2 是）。
        pub visible: i32,
        /// 是否置顶，见 ScmBoolEnum（1 否 / 2 是）。
        pub pinned: i32,
        /// 自定义排序值（升序），未设置时为 0。
        pub sort_order: i32,
        /// 累计打开次数（首页与全部应用入口均计入）。
        pub use_count: i64,
        /// 最近一次打开时间（毫秒），0 表示从未打开。
        pub last_use_time: i64,
        pub create_time: i64,
        pub update_time: i64,
    }

    #[derive(Copy, Clone, Debug, EnumIter, DeriveRelation)]
    pub enum Relation {}

    impl ActiveModelBehavior for ActiveModel {}
}
