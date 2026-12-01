use chrono::Local;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::sync::OnceLock;

/// 同步日志目录名，位于应用数据目录下。
const LOG_DIR: &str = "logs";
/// 同步日志文件名前缀，按天生成 nas-YYYY-MM-DD.log。
const LOG_PREFIX: &str = "nas";

struct Logger {
    tx: Sender<String>,
}

struct Writer {
    date: String,
    file: Option<File>,
}

static LOGGER: OnceLock<Logger> = OnceLock::new();

/// 初始化同步日志，重复调用会被忽略。
///
/// 文件写入放在独立线程上：调度器等 async 上下文只往通道发一行文本，
/// 不再在 tokio 工作线程里做同步磁盘 I/O。
pub fn init(data_dir: &Path) {
    if LOGGER.get().is_some() {
        return;
    }

    let dir = data_dir.join(LOG_DIR);
    let _ = fs::create_dir_all(&dir);
    let (tx, rx) = mpsc::channel::<String>();
    if std::thread::Builder::new()
        .name("nas-log".to_string())
        .spawn(move || {
            let mut writer = Writer {
                date: String::new(),
                file: None,
            };
            for line in rx {
                writer.append(&dir, &line);
            }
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

fn write(level: &str, scope: &str, message: &str) {
    let line = format!(
        "{} [{}] [{}] {}",
        Local::now().format("%Y-%m-%d %H:%M:%S%.3f"),
        level,
        scope,
        message
    );

    if let Some(logger) = LOGGER.get() {
        // 无界通道只做内存拷贝，调用方不阻塞在磁盘上。
        let _ = logger.tx.send(line);
    } else {
        eprintln!("{line}");
    }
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

#[cfg(test)]
mod tests {
    use super::write;

    #[test]
    fn logging_without_initialization_is_safe() {
        // 单元测试可能未初始化全局 logger；此时只写 stderr，不应做文件 I/O。
        write("DEBUG", "test", "before init");
    }
}
