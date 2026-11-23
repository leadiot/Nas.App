use chrono::Local;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

/// 同步日志目录名，位于应用数据目录下。
const LOG_DIR: &str = "logs";
/// 同步日志文件名前缀，按天生成 nas-YYYY-MM-DD.log。
const LOG_PREFIX: &str = "nas";

struct Logger {
    dir: PathBuf,
    writer: Mutex<Writer>,
}

struct Writer {
    date: String,
    file: Option<File>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

/// 初始化同步日志，重复调用会被忽略。
pub fn init(data_dir: &Path) {
    let dir = data_dir.join(LOG_DIR);
    let _ = fs::create_dir_all(&dir);
    let _ = LOGGER.set(Logger {
        dir,
        writer: Mutex::new(Writer {
            date: String::new(),
            file: None,
        }),
    });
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

fn write(level: &str, scope: &str, message: &str) {
    let line = format!(
        "{} [{}] [{}] {}",
        Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
        level,
        scope,
        message
    );
    eprintln!("{line}");

    let Some(logger) = LOGGER.get() else {
        return;
    };
    let Ok(mut writer) = logger.writer.lock() else {
        return;
    };
    writer.append(&logger.dir, &line);
}

impl Writer {
    fn append(&mut self, dir: &Path, line: &str) {
        let date = Local::now().format("%Y-%m-%d").to_string();
        if self.date != date || self.file.is_none() {
            let path = dir.join(format!("{LOG_PREFIX}-{date}.log"));
            match OpenOptions::new().create(true).append(true).open(&path) {
                Ok(file) => {
                    self.file = Some(file);
                    self.date = date;
                }
                Err(_) => return,
            }
        }

        if let Some(file) = self.file.as_mut() {
            let _ = writeln!(file, "{line}");
            let _ = file.flush();
        }
    }
}
