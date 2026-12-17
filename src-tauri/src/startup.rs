//! 启动目录与实例占用：从哪个目录启动就用哪一套数据库、令牌与日志，
//! 不同目录的实例互不干扰，同一目录重复启动会被占用挡下。

use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::path::{Path, PathBuf};

const ENV_APP_ENV: &str = "NAS_ENV";

/// 应用运行环境，与 Debug/Release 构建形态相互独立。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AppEnvironment {
    Development,
    Production,
}

impl AppEnvironment {
    fn from_build() -> Self {
        if cfg!(debug_assertions) {
            Self::Development
        } else {
            Self::Production
        }
    }

    pub fn default_log_level(self) -> &'static str {
        match self {
            Self::Development => "DEBUG",
            Self::Production => "INFO",
        }
    }

    fn parse(value: Option<&str>) -> AppResult<Self> {
        match value.map(str::trim) {
            None => Ok(Self::from_build()),
            Some(value) if value.eq_ignore_ascii_case("development") => Ok(Self::Development),
            Some(value) if value.eq_ignore_ascii_case("production") => Ok(Self::Production),
            Some(value) => Err(AppError::Startup(format!(
                "无效的 {ENV_APP_ENV}: {value}，仅支持 development 或 production"
            ))),
        }
    }
}

/// 显式 NAS_ENV 优先；缺省时 Debug 构建为开发环境，Release 构建为生产环境。
pub fn detect_environment() -> AppResult<AppEnvironment> {
    AppEnvironment::parse(std::env::var(ENV_APP_ENV).ok().as_deref())
}

/// 启动目录下的默认数据目录名。
#[cfg(desktop)]
const DATA_DIR_NAME: &str = "data";
/// 指定数据目录的命令行参数，`--app-data <path>` 与 `--app-data=<path>` 等价。
const ARG_DATA_DIR: &str = "--app-data";
/// 指定数据目录的环境变量，优先级低于命令行参数。
const ENV_DATA_DIR: &str = "NAS_DATA_DIR";
/// 实例占用文件，进程退出即释放。
const LOCK_FILE: &str = "instance.lock";

/// 已认领的数据目录，须存活到进程结束，否则第二个实例就能挤进来。
pub struct Instance {
    #[cfg(windows)]
    _handle: std::fs::File,
    #[cfg(unix)]
    _socket: std::os::unix::net::UnixListener,
}

/// 开机自启使用的参数，保证系统拉起时仍落在同一个数据目录。
/// 路径带空格时靠引号保持成一个参数，命令行解析会自动去掉引号。
#[cfg(desktop)]
pub fn autostart_arg(root: &Path) -> String {
    format!("{ARG_DATA_DIR}=\"{}\"", root.display())
}

/// 报告启动失败：控制台可见；发布构建还要弹窗，否则双击的用户只会觉得没反应。
/// Debug 构建不弹窗，避免开发调试时模态框卡住 tauri dev。
pub fn report(error: &AppError) {
    let text = error.to_string();
    eprintln!("启动失败：{text}");
    if !cfg!(debug_assertions) {
        popup(&text);
    }
}

/// 发布构建没有控制台，启动错误必须能被看见。
#[cfg(all(desktop, windows))]
fn popup(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_OK, MessageBoxW};

    let text = windows::core::HSTRING::from(text);
    let caption = windows::core::HSTRING::from("松果（Nas.Net）");
    unsafe { MessageBoxW(None, &text, &caption, MB_OK) };
}

/// Linux 桌面通知走 notify-send；缺失或无桌面会话时静默，不影响启动失败退出。
#[cfg(all(desktop, unix, not(target_os = "macos")))]
fn popup(text: &str) {
    let _ = std::process::Command::new("notify-send")
        .arg("松果（Nas.Net）启动失败")
        .arg(text)
        .status();
}

/// macOS 用 osascript 弹系统对话框，效果与 Windows 模态框一致。
#[cfg(all(desktop, target_os = "macos"))]
fn popup(text: &str) {
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ");
    let script = format!(
        "display dialog \"{escaped}\" buttons {{\"确定\"}} with title \"松果（Nas.Net）\""
    );
    let _ = std::process::Command::new("osascript")
        .arg("-e")
        .arg(script)
        .status();
}

/// 移动端没有桌面弹窗能力，控制台输出由调用方负责。
#[cfg(not(desktop))]
fn popup(_text: &str) {}

/// 解析并创建数据目录，同时认领实例；失败时调用方应直接退出。
#[cfg(desktop)]
pub fn claim() -> AppResult<(PathBuf, Instance)> {
    let args: Vec<String> = std::env::args().collect();
    let env_dir = std::env::var(ENV_DATA_DIR).ok();
    let cwd = std::env::current_dir()?;
    let root = resolve(&args, env_dir.as_deref(), &cwd);
    claim_at(&root)
}

/// 认领调用方已经确定的数据目录，移动端用它接收应用沙箱路径。
pub fn claim_at(root: &Path) -> AppResult<(PathBuf, Instance)> {
    std::fs::create_dir_all(root).map_err(|error| {
        AppError::Startup(format!(
            "无法创建数据目录 {}\n{error}\n可用 {ARG_DATA_DIR} <path> 或 {ENV_DATA_DIR} 指定位置",
            root.display()
        ))
    })?;

    Ok((root.to_path_buf(), claim_dir(root)?))
}

/// 数据目录优先级：`--app-data` > `NAS_DATA_DIR` > 启动目录下的 `data`。
#[cfg(desktop)]
fn resolve(args: &[String], env_dir: Option<&str>, cwd: &Path) -> PathBuf {
    let explicit = arg_value(args)
        .or_else(|| env_dir.map(str::to_string))
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty());

    match explicit {
        Some(value) => {
            let path = PathBuf::from(value);
            // 相对路径按启动目录展开，保证写法与工作目录的关系唯一。
            if path.is_absolute() {
                path
            } else {
                cwd.join(path)
            }
        }
        None => cwd.join(DATA_DIR_NAME),
    }
}

/// 取 `--app-data` 的值，两种写法都支持。
#[cfg(desktop)]
fn arg_value(args: &[String]) -> Option<String> {
    let mut rest = args.iter().skip(1);
    while let Some(arg) = rest.next() {
        if arg == ARG_DATA_DIR {
            return rest.next().cloned();
        }
        if let Some(value) = arg
            .strip_prefix(ARG_DATA_DIR)
            .and_then(|tail| tail.strip_prefix('='))
        {
            return Some(value.to_string());
        }
    }

    None
}

/// Windows 用独占打开的句柄占住文件，崩溃或结束任务都会由系统回收，无需判断残留锁。
#[cfg(windows)]
fn claim_dir(root: &Path) -> AppResult<Instance> {
    use std::os::windows::fs::OpenOptionsExt;

    let handle = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .share_mode(0)
        .open(root.join(LOCK_FILE))
        .map_err(|error| match error.raw_os_error() {
            // 32 = ERROR_SHARING_VIOLATION，只有被别的进程独占时才算已有实例。
            Some(32) => occupied(root),
            _ => AppError::Startup(format!("数据目录占用失败：{error}")),
        })?;

    Ok(Instance { _handle: handle })
}

/// Unix 用套接字文件占用：能连上说明有实例活着，连不上就是上次崩溃留下的残骸。
#[cfg(unix)]
fn claim_dir(root: &Path) -> AppResult<Instance> {
    use std::os::unix::net::{UnixListener, UnixStream};

    let socket = root.join(LOCK_FILE);
    if UnixStream::connect(&socket).is_ok() {
        return Err(occupied(root));
    }
    std::fs::remove_file(&socket).ok();
    let _socket = UnixListener::bind(&socket)
        .map_err(|error| AppError::Startup(format!("数据目录占用失败：{error}")))?;

    Ok(Instance { _socket })
}

fn occupied(root: &Path) -> AppError {
    AppError::Startup(format!(
        "该数据目录已有实例在运行，请先关闭另一个窗口\n{}",
        root.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::{AppEnvironment, DATA_DIR_NAME, arg_value, claim_dir, resolve};
    use std::path::Path;

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| item.to_string()).collect()
    }

    fn absolute(name: &str) -> String {
        if cfg!(windows) {
            format!("D:/{name}")
        } else {
            format!("/{name}")
        }
    }

    #[test]
    fn prefers_command_line_over_environment_and_cwd() {
        let cwd = Path::new("D:/nas");
        let first = absolute("data-a");
        let second = absolute("data-b");

        assert_eq!(
            resolve(
                &args(&["nas.exe", "--app-data", &first]),
                Some(&absolute("env")),
                cwd
            ),
            Path::new(&first)
        );
        assert_eq!(
            resolve(
                &args(&["nas.exe", &format!("--app-data={first}")]),
                None,
                cwd
            ),
            Path::new(&first)
        );
        assert_eq!(
            resolve(&args(&["nas.exe"]), Some(&second), cwd),
            Path::new(&second)
        );
        assert_eq!(
            resolve(&args(&["nas.exe"]), None, cwd),
            cwd.join(DATA_DIR_NAME)
        );
    }

    #[test]
    fn expands_relative_path_from_cwd() {
        let cwd = Path::new("D:/nas");

        assert_eq!(
            resolve(&args(&["nas.exe", "--app-data", "data/other"]), None, cwd),
            cwd.join("data/other")
        );
    }

    #[test]
    fn ignores_other_arguments_and_blank_values() {
        // 缺值、前缀相近的参数、空白值都不该被当成数据目录。
        assert_eq!(arg_value(&args(&["nas.exe", "bind", "--app-data"])), None);
        assert_eq!(arg_value(&args(&["nas.exe", "--app-datab=x"])), None);

        let cwd = Path::new("D:/nas");
        assert_eq!(
            resolve(&args(&["nas.exe", "--app-data", "  "]), None, cwd),
            cwd.join(DATA_DIR_NAME)
        );
        assert_eq!(
            resolve(&args(&["nas.exe"]), Some("   "), cwd),
            cwd.join(DATA_DIR_NAME)
        );
    }

    #[test]
    fn parses_explicit_environment_and_rejects_unknown_values() {
        assert_eq!(
            AppEnvironment::parse(Some(" development ")).unwrap(),
            AppEnvironment::Development
        );
        assert_eq!(
            AppEnvironment::parse(Some("PRODUCTION")).unwrap(),
            AppEnvironment::Production
        );
        assert_eq!(
            AppEnvironment::parse(None).unwrap(),
            AppEnvironment::from_build()
        );
        assert!(AppEnvironment::parse(Some("")).is_err());
        assert!(AppEnvironment::parse(Some("test")).is_err());
    }

    #[test]
    fn environment_controls_default_log_level_and_serialization() {
        assert_eq!(AppEnvironment::Development.default_log_level(), "DEBUG");
        assert_eq!(AppEnvironment::Production.default_log_level(), "INFO");
        assert_eq!(
            serde_json::to_string(&AppEnvironment::Development).unwrap(),
            "\"development\""
        );
        assert_eq!(
            serde_json::to_string(&AppEnvironment::Production).unwrap(),
            "\"production\""
        );
    }

    #[test]
    fn refuses_to_claim_the_same_directory_twice() {
        let root = std::env::temp_dir().join(format!("nas-startup-{}", std::process::id()));
        std::fs::create_dir_all(&root).expect("create root");

        let first = claim_dir(&root).expect("首次认领");
        assert!(claim_dir(&root).is_err(), "同一目录不该被两个实例认领");
        // 占用随句柄释放，崩溃由系统回收，因此不该有需要手工清理的死锁。
        drop(first);
        assert!(claim_dir(&root).is_ok(), "释放后应能重新认领");

        std::fs::remove_dir_all(&root).ok();
    }
}
