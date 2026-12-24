use serde::Serialize;

/// 与旧版 NasEnv 一致的同步常量。
pub const VIRTUAL_TAG: &str = "nas:/";
pub const NORMAL_ID: i64 = 1;
pub const NONE_ID: i64 = 0;
pub const DEFAULT_VER: i64 = 1;
pub const DEFAULT_BATCH: usize = 20;
/// 默认分块大小（MB）。
pub const DEFAULT_CHUNK: u32 = 4;
/// 失败重试次数上限；配合指数退避，短暂断网不会在几秒内被判死。
pub const MAX_RETRY: i32 = 8;
/// 失败重试的基础退避（毫秒）：第 n 次为 base × 3^(n-1)，封顶 5 分钟。
pub const RETRY_BACKOFF_BASE: i64 = 5_000;
pub const RETRY_BACKOFF_MAX: i64 = 5 * 60 * 1000;
/// 网络不可达类失败的固定重试间隔（毫秒）：这类失败不计入重试次数，避免断网把任务判死。
pub const NETWORK_RETRY_MILLIS: i64 = 60_000;
/// 定时周期的数量上限，防止超大值相乘溢出后变成「每次调度都到期」。
pub const MAX_FEQ_QTY: i32 = 366;
/// RUNNING 日志的领取超时（毫秒），超过即视为上次执行被中断，可重新领取。
pub const STALE_LOG_MILLIS: i64 = 10 * 60 * 1000;

/// 指数退避 + 按日志 id 的固定抖动，避免同一批失败日志同时重试打爆服务端。
pub fn retry_backoff_millis(retry: i32, id: i64) -> i64 {
    let step = (retry.max(1) - 1).clamp(0, 10) as u32;
    let base = RETRY_BACKOFF_BASE.saturating_mul(3i64.saturating_pow(step));
    let jitter = id.abs() % 997;
    base.min(RETRY_BACKOFF_MAX).saturating_add(jitter)
}

/// 是否为可重试的临时故障。
///
/// 默认可重试，只把明确的协议/内容级永久错误直接判死；令牌失效、权限、磁盘、
/// 网络超时等都可能自行恢复，一律保留重试机会，避免误丢弃任务。
pub fn is_transient_error(message: &str) -> bool {
    const PERMANENT: [&str; 6] = [
        "摘要校验失败",
        "校验失败",
        "参数错误",
        "格式错误",
        "不支持",
        "越界",
    ];
    let text = message.to_lowercase();
    !PERMANENT.iter().any(|key| text.contains(key))
}

/// 时间戳统一为毫秒：秒级时间戳自动乘以 1000。
pub fn normalize_time(value: i64) -> i64 {
    if value > 0 && value < 10_000_000_000 {
        value * 1000
    } else {
        value
    }
}

#[cfg(test)]
mod tests {
    use super::{is_transient_error, normalize_time, retry_backoff_millis, RETRY_BACKOFF_MAX};

    #[test]
    fn normalizes_timestamps_to_millis() {
        assert_eq!(normalize_time(1_782_483_305_710), 1_782_483_305_710);
        assert_eq!(normalize_time(1_795_353_254), 1_795_353_254_000);
        assert_eq!(normalize_time(0), 0);
    }

    #[test]
    fn retry_backoff_grows_exponentially_and_caps() {
        let first = retry_backoff_millis(1, 0);
        let second = retry_backoff_millis(2, 0);
        let third = retry_backoff_millis(3, 0);
        assert!(first >= 5_000 && first < 6_000);
        assert!(second > first * 2);
        assert!(third > second * 2);
        assert!(retry_backoff_millis(100, 0) <= RETRY_BACKOFF_MAX + 997);
        // 抖动按 id 分散，但不超过 1 秒
        assert!(retry_backoff_millis(2, 7) - second < 1_000);
    }

    #[test]
    fn classifies_only_permanent_errors_as_final() {
        assert!(is_transient_error("网络错误: 连接超时"));
        assert!(is_transient_error("未授权: 令牌已过期"));
        assert!(is_transient_error("IO 错误: 权限不足"));
        assert!(is_transient_error("接口错误: 503 Service Unavailable"));
        assert!(!is_transient_error("分片下载摘要校验失败：hash 不匹配"));
        assert!(!is_transient_error("接口错误: 参数错误"));
    }
}

/// 扫描状态，见 NasScanEnum。
pub mod scan {
    pub const NORMAL: i32 = 2;
    pub const DELETE: i32 = 3;
    pub const CREATE: i32 = 4;
    pub const CHANGE: i32 = 5;
    // pub const UPLOAD: i32 = 6;
    pub const DOWNLOAD: i32 = 7;
    pub const ERROR: i32 = 8;
}

/// 同步操作，见 NasOptEnums。
pub mod opt {
    pub const NONE: i32 = 0;
    pub const DELETE: i32 = 1;
    pub const RESTORE: i32 = 2;
    pub const CREATE: i32 = 11;
    pub const CHANGE: i32 = 12;
    pub const RENAME: i32 = 13;
    pub const MOVE: i32 = 14;
    pub const COPY: i32 = 15;
    pub const COMPRESS: i32 = 21;
    pub const EXTRACT: i32 = 22;
    pub const SHARE: i32 = 23;
    pub const UNSHARE: i32 = 24;
    pub const PRIVATE: i32 = 25;
    pub const UNPRIVATE: i32 = 26;
}

/// 同步方向，见 NasDirEnums。
pub mod direction {
    pub const UPLOAD: i32 = 1;
    pub const DOWNLOAD: i32 = 2;
}

/// 处理状态，见 ScmHandleEnum。
pub mod handle {
    pub const PENDING: i32 = 1;
    pub const PAUSED: i32 = 2;
    pub const RUNNING: i32 = 3;
    pub const DONE: i32 = 4;
}

/// 旧版处理状态，仅用于历史数据迁移。
pub mod legacy_handle {
    pub const TODO: i32 = 10;
    pub const DOING: i32 = 20;
    pub const DONE: i32 = 30;
}

/// 数据状态，见 ScmRowStatusEnum。
pub mod row_status {
    pub const DELETED: i32 = -1;
    pub const ENABLED: i32 = 1;
    pub const DISABLED: i32 = 2;
}

/// 布尔枚举，见 ScmBoolEnum：1 否、2 是。
pub mod boolean {
    pub const NO: i32 = 1;
    pub const YES: i32 = 2;
}

/// 删除标记，见 ScmRowDeleteEnum：1 未删除、2 已删除。
pub mod row_delete {
    pub const NO: i32 = 1;
    pub const YES: i32 = 2;
}

/// 便签同步状态，与旧版 ScmConstats 保持一致：1 待同步、3 已完成。
pub mod note_handle {
    pub const TODO: i32 = 1;
    pub const DONE: i32 = 3;
}

/// 待办同步状态，与旧版 ScmConstats 保持一致：1 待同步、3 已完成。
pub mod gtd_sync {
    pub const TODO: i32 = 1;
    pub const DONE: i32 = 3;
}

/// 同步结果，见 ScmResultEnum。
pub mod result {
    pub const NONE: i32 = 0;
    pub const FAILURE: i32 = 1;
    pub const SUCCESS: i32 = 2;
}

/// 同步方向配置，见 NasSyncEnums。
pub mod sync_mode {
    pub const UPLOAD: i32 = 1;
    pub const DOWNLOAD: i32 = 2;
    pub const BOTH: i32 = 3;
}

/// 冲突策略，见 NasCssEnum。
pub mod css {
    // pub const TIME_FIRST: i32 = 1;
    pub const LOCAL_FIRST: i32 = 2;
    pub const REMOTE_FIRST: i32 = 3;
    pub const SMART: i32 = 4;
}

/// 删除策略，见 NasDssEnum。
pub mod dss {
    pub const SKIP: i32 = 1;
    pub const LOGICAL: i32 = 2;
    pub const PHYSICAL: i32 = 3;
}

/// 监控状态，见 NasWatchEnums。
pub mod watch {
    pub const IDLE: i32 = 0;
    pub const RUNNING: i32 = 1;
    pub const PAUSED: i32 = 2;
    pub const STOPPED: i32 = 3;
}

/// 手动任务的执行状态（仅存于内存，进程重启即清空）。
pub mod manual {
    pub const NONE: i32 = 0;
    pub const SCAN: i32 = 1;
    pub const RUN: i32 = 2;
}

/// 日志来源：系统事件 / 用户显式操作，明细写在 nas_log_file.remark。
pub mod source {
    pub const SYSTEM: i32 = 1;
    pub const USER: i32 = 2;
}

/// 周期类型，见 ScmFeqTypeEnum。
pub mod feq_type {
    pub const REALTIME: i32 = 1;
    pub const INTERVAL: i32 = 2;
    pub const AT: i32 = 3;
    pub const MANUAL: i32 = 5;
}

/// 周期单位，见 ScmFeqUnitEnum。
pub mod feq_unit {
    pub const SECOND: i32 = 1;
    pub const MINUTE: i32 = 2;
    pub const HOUR: i32 = 3;
    pub const DAY: i32 = 4;
    pub const WEEK: i32 = 5;
    pub const MONTH: i32 = 6;
    pub const QUARTER: i32 = 7;
    pub const YEAR: i32 = 8;

    /// 返回单位对应的秒数。
    pub fn seconds(unit: i32) -> i64 {
        match unit {
            SECOND => 1,
            MINUTE => 60,
            HOUR => 3_600,
            DAY => 86_400,
            WEEK => 604_800,
            MONTH => 2_592_000,
            QUARTER => 7_776_000,
            YEAR => 31_536_000,
            _ => 60,
        }
    }
}

/// 频次三元组的统一校验与归一化：保存目录与从远端恢复共用同一套口径。
pub mod frequency {
    use super::{feq_type, feq_unit, MAX_FEQ_QTY};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Normalized {
        pub feq_type: i32,
        pub feq_qty: i32,
        pub feq_unit: i32,
    }

    impl Normalized {
        pub fn realtime() -> Self {
            Self {
                feq_type: feq_type::REALTIME,
                feq_qty: 0,
                feq_unit: 0,
            }
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Error {
        Type,
        Qty,
        Unit,
    }

    /// 定时类型要求数量在 1..=MAX_FEQ_QTY 且单位在合法枚举内；
    /// 非定时类型清空数量与单位，避免残留 invalid 组合。
    pub fn normalize(kind: i32, qty: i32, unit: i32) -> Result<Normalized, Error> {
        if !matches!(
            kind,
            feq_type::REALTIME | feq_type::INTERVAL | feq_type::AT | feq_type::MANUAL
        ) {
            return Err(Error::Type);
        }
        if matches!(kind, feq_type::INTERVAL | feq_type::AT) {
            if !(1..=MAX_FEQ_QTY).contains(&qty) {
                return Err(Error::Qty);
            }
            if !(feq_unit::SECOND..=feq_unit::YEAR).contains(&unit) {
                return Err(Error::Unit);
            }
            Ok(Normalized {
                feq_type: kind,
                feq_qty: qty,
                feq_unit: unit,
            })
        } else {
            Ok(Normalized {
                feq_type: kind,
                feq_qty: 0,
                feq_unit: 0,
            })
        }
    }

    /// 从远端恢复：先把 i64 安全降为 i32，再按同一口径归一化，非法时回退实时。
    pub fn restore(kind: i64, qty: i64, unit: i64) -> Normalized {
        let kind = i32::try_from(kind).unwrap_or(0);
        let qty = i32::try_from(qty).unwrap_or(0);
        let unit = i32::try_from(unit).unwrap_or(0);
        normalize(kind, qty, unit).unwrap_or_else(|_| Normalized::realtime())
    }
}

/// 远端节点，见 NasNodeEnums。
pub mod remote_node {
    pub const DEVICE: i32 = 4;
    pub const SECRET: i32 = 6;
    pub const PUBLIC: i32 = 7;
}

/// 待办任务状态，见 ScmGtdHandleEnum。
pub mod gtd_handle {
    pub const TODO: i32 = 1;
    #[allow(dead_code)]
    pub const DOING: i32 = 2;
    pub const DONE: i32 = 3;
}

/// 待办任务优先级，见 ScmGtdPriorityEnum：1 最紧急，4 最不重要。
/// 与 `ScmGtdPriorityEnum` 对齐保留完整取值，前端当前只用到部分级别，故不告警。
#[allow(dead_code)]
pub mod gtd_priority {
    pub const LEVEL_1: i32 = 1;
    pub const LEVEL_2: i32 = 2;
    pub const LEVEL_3: i32 = 3;
    pub const LEVEL_4: i32 = 4;
}

/// 待办提醒，见 ScmGtdRemindEnum。
pub mod gtd_remind {
    pub const CLOSE: i32 = 1;
    pub const OPEN: i32 = 2;
}

/// 待办通知方式，见 ScmGtdNoticeEnum。
/// 与 `ScmGtdNoticeEnum` 对齐保留完整取值，客户端暂不支持发送通知，故不告警。
#[allow(dead_code)]
pub mod gtd_notice {
    pub const NONE: i32 = 0;
    pub const SMS: i32 = 1;
    pub const EMAIL: i32 = 2;
    pub const ALERT: i32 = 3;
}

/// 文件分类，见 ScmFileKindEnum。
pub mod kind {
    pub const NONE: i32 = 0;
    pub const IMAGE: i32 = 41;
    pub const AUDIO: i32 = 42;
    pub const VIDEO: i32 = 43;
    pub const OFFICE: i32 = 50;
    pub const ARCHIVE: i32 = 60;
}

/// 文件类型，见 ScmFileTypeEnum。
pub mod file_type {
    pub const DIR: i32 = 10;
    pub const DOC: i32 = 20;
}

pub fn allows_upload(sync: i32) -> bool {
    sync == sync_mode::UPLOAD || sync == sync_mode::BOTH
}

pub fn allows_download(sync: i32) -> bool {
    sync == sync_mode::DOWNLOAD || sync == sync_mode::BOTH
}

/// 前端展示的目录同步状态。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderStatus {
    pub folder_id: String,
    pub name: String,
    pub local_path: String,
    pub sync: i32,
    pub watch: i32,
    pub pending_upload: u64,
    pub pending_download: u64,
    pub error: String,
    pub last_time: i64,
    /// 该目录正在执行的手动任务，见 `manual` 模块，0 表示空闲。
    pub manual: i32,
}
