use chrono::Local;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU8, AtomicU64, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::OnceLock;
use std::time::Instant;

/// 同步日志目录名，位于应用数据目录下。
const LOG_DIR: &str = "logs";
/// 同步日志文件名前缀，按天生成 nas-YYYY-MM-DD.log。
const LOG_PREFIX: &str = "nas";
/// 有界队列：磁盘卡住时丢弃日志而不是无限增长内存。
const QUEUE_CAPACITY: usize = 4096;
/// 单文件超过 20MB 轮转，保留最近 3 个历史文件。
const MAX_LOG_BYTES: u64 = 20 * 1024 * 1024;
const MAX_LOG_FILES: u32 = 3;
/// 每 256 行或 1 秒刷盘一次，不再逐行 flush。
const FLUSH_LINES: u64 = 256;
const FLUSH_INTERVAL: std::time::Duration = std::time::Duration::from_secs(1);

fn level_of(name: &str) -> u8 {
    match name.trim().to_ascii_uppercase().as_str() {
        "DEBUG" => 0,
        "WARN" => 2,
        "ERROR" => 3,
        _ => 1,
    }
}

/// 启动早期按构建形态过滤；识别运行环境后立即应用环境默认值与 NAS_LOG_LEVEL 覆盖。
#[cfg(debug_assertions)]
const BUILD_LOG_LEVEL: u8 = 0;
#[cfg(not(debug_assertions))]
const BUILD_LOG_LEVEL: u8 = 1;
static LOG_LEVEL: AtomicU8 = AtomicU8::new(BUILD_LOG_LEVEL);
static DROPPED: AtomicU64 = AtomicU64::new(0);

struct Logger {
    tx: SyncSender<String>,
}

struct Writer {
    date: String,
    file: Option<File>,
    /// 当前日志文件的累计字节数，轮转判断不再逐行读元数据。
    size: u64,
    pending: u64,
    last_flush: Instant,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

/// 设置最低输出级别（DEBUG/INFO/WARN/ERROR）。
pub fn set_level(name: &str) {
    LOG_LEVEL.store(level_of(name), Ordering::Relaxed);
}

/// 按环境默认级别初始化，显式 NAS_LOG_LEVEL 始终优先。
/// 启动早期与运行时改配置都走这里，保证优先级一致。
pub fn configure_level(default_level: &str) {
    set_level(default_level);
    if let Ok(level) = std::env::var("NAS_LOG_LEVEL") {
        set_level(&level);
    }
}

/// 当前配置下是否会输出指定级别：调用方可据此跳过昂贵的日志准备。
pub fn enabled(level: &str) -> bool {
    level_of(level) >= LOG_LEVEL.load(Ordering::Relaxed)
}

/// 初始化同步日志，重复调用会被忽略。
///
/// 文件写入放在独立线程上：调度器等 async 上下文只往通道发一行文本，
/// 不再在 tokio 工作线程里做同步磁盘 I/O。
pub fn init(data_dir: &Path, default_level: &str) {
    if LOGGER.get().is_some() {
        return;
    }

    configure_level(default_level);
    let dir = data_dir.join(LOG_DIR);
    let _ = fs::create_dir_all(&dir);
    let (tx, rx) = mpsc::sync_channel::<String>(QUEUE_CAPACITY);
    if std::thread::Builder::new()
        .name("nas-log".to_string())
        .spawn(move || {
            let mut writer = Writer {
                date: String::new(),
                file: None,
                size: 0,
                pending: 0,
                last_flush: Instant::now(),
            };
            for line in rx {
                writer.append(&dir, &line);
            }
            writer.flush();
        })
        .is_err()
    {
        return;
    }

    let _ = LOGGER.set(Logger { tx });
}

pub fn debug(scope: &str, message: impl AsRef<str>) {
    write("DEBUG", scope, message.as_ref());
}

pub fn info(scope: &str, message: impl AsRef<str>) {
    write("INFO", scope, message.as_ref());
}

pub fn warn(scope: &str, message: impl AsRef<str>) {
    write("WARN", scope, message.as_ref());
}

pub fn error(scope: &str, message: impl AsRef<str>) {
    write("ERROR", scope, message.as_ref());
}

/// 开发环境默认输出原始 Authorization 头值；显式设置 NAS_LOG_RAW_AUTH 时优先。
///
/// 开发环境按 startup::detect_environment() 判定：Debug 构建或 NAS_ENV=development。
/// NAS_LOG_RAW_AUTH=1（true/yes/on）可强制开启，=0 可强制关闭。
/// 原始值含终端/用户验证码与令牌哈希，仅用于本地排查鉴权问题，生产环境请勿开启。
/// 进程启动时读取一次并缓存，运行时修改环境变量不生效。
pub(crate) fn raw_auth_enabled() -> bool {
    static RAW_AUTH: OnceLock<bool> = OnceLock::new();
    *RAW_AUTH.get_or_init(|| {
        if let Ok(value) = std::env::var("NAS_LOG_RAW_AUTH") {
            return matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            );
        }
        matches!(
            crate::startup::detect_environment(),
            Ok(crate::startup::AppEnvironment::Development)
        )
    })
}

/// SQL 语句日志开关：`NAS_LOG_SQL=1` 开启后由 sql_log 接管 sqlx 的语句事件。
///
/// 独立于 `NAS_LOG_LEVEL`：全量语句量很大，与常规级别过滤混用会把业务日志淹没，
/// 因此单独开关、默认关闭。进程启动时读取一次并缓存，运行时修改环境变量不生效。
pub fn sql_enabled() -> bool {
    static SQL: OnceLock<bool> = OnceLock::new();
    *SQL.get_or_init(|| {
        std::env::var("NAS_LOG_SQL")
            .map(|v| {
                matches!(
                    v.to_ascii_lowercase().as_str(),
                    "1" | "true" | "yes" | "on"
                )
            })
            .unwrap_or(false)
    })
}

/// 兜底脱敏：即使调用方把完整 URL 或响应原文写进日志，也不落盘令牌。
pub(crate) fn redact(message: &str) -> String {
    const KEYS: [&str; 7] = [
        "authorization", "token", "secret", "password", "passcode", "pwd", "auth",
    ];
    let lower = message.to_ascii_lowercase();
    let mut out = String::with_capacity(message.len());
    let mut index = 0usize;
    while index < message.len() {
        let mut masked = false;
        if lower[index..].starts_with("bearer ") {
            let rest = &message[index + 7..];
            let end = rest
                .find(|c: char| c.is_whitespace() || matches!(c, '&' | ',' | ';'))
                .unwrap_or(rest.len());
            out.push_str("Bearer ***");
            index += 7 + end;
            masked = true;
        }
        // 调试开关开启时跳过 authorization 脱敏，其余敏感字段照常兜底。
        let skip_auth = raw_auth_enabled();
        if !masked {
            for key in KEYS {
                if key == "authorization" && skip_auth {
                    continue;
                }
                if lower[index..].starts_with(key) {
                    let after = index + key.len();
                    let Some(sep) = message[after..].chars().next() else {
                        continue;
                    };
                    if sep != '=' && sep != ':' {
                        continue;
                    }
                    let value_start = after + sep.len_utf8();
                    let rest = &message[value_start..];
                    let end = rest
                        .find(|c: char| c.is_whitespace() || matches!(c, '&' | ',' | ';'))
                        .unwrap_or(rest.len());
                    out.push_str(key);
                    out.push(sep);
                    out.push_str("***");
                    index = value_start + end;
                    masked = true;
                    break;
                }
            }
        }
        if !masked {
            let ch = message[index..].chars().next().expect("index in range");
            out.push(ch);
            index += ch.len_utf8();
        }
    }
    out
}

fn write(level: &str, scope: &str, message: &str) {
    if level_of(level) < LOG_LEVEL.load(Ordering::Relaxed) {
        return;
    }
    let line = format!(
        "{} [{}] [{}] {}",
        Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
        level,
        scope,
        redact(message)
    );

    if let Some(logger) = LOGGER.get() {
        // 有界通道：队列满时丢弃本行，避免磁盘阻塞把内存撑爆。
        if logger.tx.try_send(line).is_err() {
            DROPPED.fetch_add(1, Ordering::Relaxed);
        }
    } else {
        eprintln!("{line}");
    }
}

impl Writer {
    fn open(&mut self, dir: &Path, date: &str) -> Option<File> {
        let path = dir.join(format!("{LOG_PREFIX}-{date}.log"));
        let file = OpenOptions::new().create(true).append(true).open(&path).ok()?;
        self.date = date.to_string();
        self.size = file.metadata().map(|meta| meta.len()).unwrap_or(0);
        Some(file)
    }

    fn rotate(&self, dir: &Path) {
        let path = dir.join(format!("{LOG_PREFIX}-{}.log", self.date));
        for index in (1..MAX_LOG_FILES).rev() {
            let from = dir.join(format!("{LOG_PREFIX}-{}.{index}.log", self.date));
            let to = dir.join(format!("{LOG_PREFIX}-{}.{}.log", self.date, index + 1));
            if from.exists() {
                let _ = fs::rename(from, to);
            }
        }
        let _ = fs::rename(&path, dir.join(format!("{LOG_PREFIX}-{}.1.log", self.date)));
    }

    fn flush(&mut self) {
        if let Some(file) = self.file.as_mut() {
            let _ = file.flush();
        }
        self.pending = 0;
        self.last_flush = Instant::now();
    }

    fn append(&mut self, dir: &Path, line: &str) {
        let date = Local::now().format("%Y-%m-%d").to_string();
        if self.date != date || self.file.is_none() {
            self.flush();
            self.file = self.open(dir, &date);
        }
        if self.file.is_none() {
            return;
        }
        if self.size > MAX_LOG_BYTES {
            self.flush();
            self.file = None;
            self.rotate(dir);
            self.file = self.open(dir, &date);
        }

        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{line}");
            self.size = self.size.saturating_add(line.len() as u64 + 1);
            self.pending += 1;
            if self.pending >= FLUSH_LINES || self.last_flush.elapsed() >= FLUSH_INTERVAL {
                let _ = file.flush();
                self.pending = 0;
                self.last_flush = Instant::now();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::write;

    #[test]
    fn logging_without_initialization_is_safe() {
        // 单元测试可能未初始化全局 logger；此时只写 stderr，不应做文件 I/O。
        write("DEBUG", "test", "before init");
    }
}
