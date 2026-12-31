use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::ffi::OsString;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

/// 本地文件或目录。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: i64,
    pub modified: i64,
}

/// 本地目录列表。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalList {
    pub path: String,
    pub parent: String,
    pub entries: Vec<LocalEntry>,
}

pub fn home() -> String {
    #[cfg(target_os = "android")]
    {
        return PRIMARY_STORAGE.to_string();
    }

    #[cfg(not(target_os = "android"))]
    {
        std::env::var("USERPROFILE")
            .or_else(|_| std::env::var("HOME"))
            .unwrap_or_else(|_| "/".to_string())
    }
}

/// 文本编辑器允许读取的最大文件大小。
const MAX_TEXT_SIZE: u64 = 5 * 1024 * 1024;

/// 去掉 Windows `\\?\` 扩展前缀（canonicalize、资源管理器复制路径都会产生）。
/// `\\?\UNC\server\share` 还原为 `\\server\share`。
pub fn strip_verbatim_prefix(raw: &str) -> String {
    let text = raw.trim();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return format!(r"\\{rest}");
    }
    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return rest.to_string();
    }
    text.to_string()
}

/// 供界面展示与回写的路径：去扩展前缀、去多余分隔符，保留盘符根 `D:\` 与 `/`。
/// 不改变用户输入的字母大小写（Windows 文件系统不区分大小写）。
pub fn display_path(raw: &str) -> String {
    let text = strip_verbatim_prefix(raw);
    let trimmed = text.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return if text.starts_with('/') {
            "/".to_string()
        } else {
            text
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

/// 本地文件命令的统一路径校验。
///
/// 前端只负责选择路径，Rust 侧拒绝相对路径、`..` 回溯、NUL 以及解析后落在
/// 可见存储根之外的路径；符号链接也按最终目标判断，不能借链接越界读写。
/// `must_exist` 为真时目标必须已经存在（读取/删除），为假时允许写入新文件。
pub fn checked_path(raw: &str, must_exist: bool) -> AppResult<PathBuf> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(AppError::Api("文件路径无效".to_string()));
    }

    let target = Path::new(trimmed);
    if !target.is_absolute() {
        return Err(AppError::Api("文件路径必须为绝对路径".to_string()));
    }
    if target.components().any(|part| {
        matches!(part, Component::CurDir | Component::ParentDir)
            || matches!(part, Component::Normal(name) if name.to_string_lossy().contains('\0'))
    }) {
        return Err(AppError::Api("文件路径不允许包含相对跳转".to_string()));
    }

    let resolved = if must_exist || fs::symlink_metadata(target).is_ok() {
        fs::canonicalize(target)
            .map_err(|e| AppError::Io(format!("{}: {e}", target.display())))?
    } else {
        let (ancestor, tail) = nearest_existing_ancestor(target)?;
        let base = fs::canonicalize(&ancestor)
            .map_err(|e| AppError::Io(format!("{}: {e}", ancestor.display())))?;
        tail.into_iter().fold(base, |path, name| path.join(name))
    };

    let inside_root = roots().iter().any(|root| {
        fs::canonicalize(root)
            .map(|root| resolved.starts_with(root))
            .unwrap_or(false)
    });
    if !inside_root {
        return Err(AppError::Api("文件路径超出允许的本机目录".to_string()));
    }

    Ok(resolved)
}

/// 删除本机单个文件的统一入口：先过 checked_path 白名单校验，
/// 文件不存在时视为已删除（幂等），不抛异常；只接受普通文件，不递归删目录。
/// 前端 local_delete 命令与后续所有"删除本机文件"的功能都应走这里。
pub fn delete_file(raw: &str) -> AppResult<()> {
    let target = checked_path(raw, false)?;
    match fs::symlink_metadata(&target) {
        Ok(metadata) if metadata.is_file() => match fs::remove_file(&target) {
            Ok(()) => Ok(()),
            // 校验与删除之间被其它进程删掉：同样按成功处理。
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(AppError::Io(format!("{}: {error}", target.display()))),
        },
        Ok(_) => Err(AppError::Api("只能删除文件，不支持删除目录".to_string())),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(AppError::Io(format!("{}: {error}", target.display()))),
    }
}

/// 找到最接近目标且已经存在的祖先，返回其路径与需要补回的尾部名称。
fn nearest_existing_ancestor(path: &Path) -> AppResult<(PathBuf, Vec<OsString>)> {
    let mut current = path;
    let mut tail = Vec::new();
    loop {
        if let Ok(metadata) = fs::symlink_metadata(current) {
            // 损坏的符号链接：不能借它把新文件写到链接目标之外。
            if metadata.file_type().is_symlink() && fs::canonicalize(current).is_err() {
                return Err(AppError::Io(format!(
                    "{}: 符号链接目标无效",
                    current.display()
                )));
            }
            tail.reverse();
            return Ok((current.to_path_buf(), tail));
        }

        let name = current
            .file_name()
            .ok_or_else(|| AppError::Api("文件路径无效".to_string()))?;
        tail.push(name.to_os_string());
        current = current
            .parent()
            .ok_or_else(|| AppError::Api("文件路径无效".to_string()))?;
        if current.as_os_str().is_empty() {
            return Err(AppError::Api("文件路径无效".to_string()));
        }
    }
}

/// 文本文件内容。
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TextFile {
    pub path: String,
    pub content: String,
    pub size: i64,
}

/// 读取本机文本文件，非 UTF-8 字节按替换字符处理。
pub fn read_text(path: &str) -> AppResult<TextFile> {
    let path = path.trim();
    if path.is_empty() {
        return Err(AppError::Io("文件路径不能为空".to_string()));
    }

    let target = Path::new(path);
    let meta = fs::metadata(target)
        .map_err(|e| AppError::Io(format!("{}: {e}", target.display())))?;
    if !meta.is_file() {
        return Err(AppError::Io("目标不是文件".to_string()));
    }
    if meta.len() > MAX_TEXT_SIZE {
        return Err(AppError::Io("文件超过 5 MB 限制，无法在文本编辑器中打开".to_string()));
    }

    let bytes = fs::read(target)
        .map_err(|e| AppError::Io(format!("{}: {e}", target.display())))?;

    // 非 UTF-8 内容不能无损转成字符串：直接拒绝打开，避免保存时不可逆损坏原文件。
    let content = String::from_utf8(bytes)
        .map_err(|_| AppError::Api("文件不是 UTF-8 文本，无法在文本编辑器中打开".to_string()))?;

    Ok(TextFile {
        path: target.to_string_lossy().to_string(),
        size: content.len() as i64,
        content,
    })
}

/// 以 UTF-8 写入本机文本文件，父目录不存在时自动创建。
pub fn write_text(path: &str, content: &str) -> AppResult<TextFile> {
    let path = path.trim();
    if path.is_empty() {
        return Err(AppError::Io("文件路径不能为空".to_string()));
    }

    let target = Path::new(path);
    if let Some(parent) = target.parent().filter(|dir| !dir.as_os_str().is_empty()) {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::Io(format!("{}: {e}", parent.display())))?;
    }

    // 先写同目录临时文件再原子替换：写入中途失败不会把原文件截断成空。
    let temp = target.with_file_name(format!(
        "{}.nas-tmp",
        target.file_name().unwrap_or_default().to_string_lossy()
    ));
    if let Err(error) = fs::write(&temp, content.as_bytes()) {
        let _ = fs::remove_file(&temp);
        return Err(AppError::Io(format!("{}: {error}", target.display())));
    }
    if let Err(error) = fs::rename(&temp, target) {
        let _ = fs::remove_file(&temp);
        return Err(AppError::Io(format!("{}: {error}", target.display())));
    }

    Ok(TextFile {
        path: target.to_string_lossy().to_string(),
        content: content.to_string(),
        size: content.len() as i64,
    })
}

/// 枚举本机磁盘根目录。
#[cfg(not(target_os = "android"))]
pub fn roots() -> Vec<String> {
    if cfg!(windows) {
        ('A'..='Z')
            .map(|letter| format!("{letter}:\\"))
            .filter(|root| Path::new(root).exists())
            .collect()
    } else {
        vec!["/".to_string()]
    }
}

#[cfg(target_os = "android")]
const PRIMARY_STORAGE: &str = "/storage/emulated/0";

/// Android 上应用无权列出 /storage 本身，根目录固定为主存储加外置卡。
#[cfg(target_os = "android")]
pub fn roots() -> Vec<String> {
    android_volumes()
}

/// Android 共享存储挂载点：主存储固定为 /storage/emulated/0，外置卡从 /storage 枚举。
#[cfg(target_os = "android")]
fn android_volumes() -> Vec<String> {
    let mut volumes = Vec::new();

    if let Ok(dir) = fs::read_dir("/storage") {
        for item in dir.flatten() {
            let name = item.file_name().to_string_lossy().to_string();
            if name == "emulated" || name == "self" {
                continue;
            }
            volumes.push(item.path().to_string_lossy().to_string());
        }
    }

    volumes.sort();
    volumes.insert(0, PRIMARY_STORAGE.to_string());
    volumes.dedup();
    volumes
}

/// /、/storage、/storage/emulated 无法直接读取，改为展示可用存储卷。
#[cfg(target_os = "android")]
fn android_ancestor_listing(target: &Path) -> LocalList {
    LocalList {
        path: target.to_string_lossy().to_string(),
        parent: target
            .parent()
            .map(|parent| parent.to_string_lossy().to_string())
            .unwrap_or_default(),
        entries: android_volumes()
            .into_iter()
            .map(|path| {
                let name = if path == PRIMARY_STORAGE {
                    "内部存储".to_string()
                } else {
                    path.rsplit('/').next().unwrap_or(path.as_str()).to_string()
                };

                LocalEntry {
                    name,
                    path,
                    is_dir: true,
                    size: 0,
                    modified: 0,
                }
            })
            .collect(),
    }
}

/// Android 端按实际路径列出目录（不走 checked_path，展示文本由路径本身生成）。
#[cfg(target_os = "android")]
pub fn list(path: &str) -> AppResult<LocalList> {
    let target = if path.trim().is_empty() {
        PathBuf::from(home())
    } else {
        PathBuf::from(path.trim())
    };
    list_target(target, None)
}

/// 目录选择器用：`target` 是校验后的规范路径（Windows 上可能带 `\\?\`），
/// `display` 是用户选中的原始写法。列表里的路径沿用原始写法，保证回显与再进入一致。
#[cfg(not(target_os = "android"))]
pub fn list_with_display(target: &Path, display: &str) -> AppResult<LocalList> {
    list_target(target.to_path_buf(), Some(display_path(display)))
}

/// `display` 为 None 时按实际路径生成展示文本。
fn list_target(target: PathBuf, display: Option<String>) -> AppResult<LocalList> {
    #[cfg(target_os = "android")]
    {
        let normalized = target.to_string_lossy();
        let normalized = normalized.trim_end_matches('/');
        if normalized.is_empty()
            || normalized == "/storage"
            || normalized == "/storage/emulated"
        {
            return Ok(android_ancestor_listing(&target));
        }
    }

    let root_text = display.unwrap_or_else(|| display_path(&target.to_string_lossy()));

    let dir = match fs::read_dir(&target) {
        Ok(dir) => dir,
        Err(e) => {
            if cfg!(target_os = "android") && e.kind() == std::io::ErrorKind::PermissionDenied {
                return Err(AppError::Io(format!(
                    "无权访问 {}，请在系统设置中为本应用开启「所有文件访问权限」",
                    target.display()
                )));
            }

            return Err(AppError::Io(format!("{}: {e}", target.display())));
        }
    };

    let mut entries = Vec::new();
    for item in dir.flatten() {
        let meta = match item.metadata() {
            Ok(meta) => meta,
            Err(_) => continue,
        };

        let name = item.file_name().to_string_lossy().to_string();
        if name.is_empty() {
            continue;
        }

        let modified = meta
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map(|duration| duration.as_millis() as i64)
            .unwrap_or(0);

        entries.push(LocalEntry {
            path: join_display(&root_text, &name),
            name,
            is_dir: meta.is_dir(),
            size: if meta.is_dir() { 0 } else { meta.len() as i64 },
            modified,
        });
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(LocalList {
        parent: display_parent(&root_text),
        path: root_text,
        entries,
    })
}

/// 拼接展示路径，保留调用者使用的分隔符风格与字母大小写。
fn join_display(root: &str, name: &str) -> String {
    if root.ends_with('\\') || root.ends_with('/') {
        format!("{root}{name}")
    } else if root.contains('\\') && !root.contains('/') {
        format!("{root}\\{name}")
    } else {
        format!("{root}/{name}")
    }
}

/// 展示路径的上一级；盘符根不再向上，避免出现 `D:` 这种drive-relative路径。
fn display_parent(root: &str) -> String {
    let Some(parent) = Path::new(root).parent() else {
        return String::new();
    };
    let text = parent.to_string_lossy();
    if text.len() == 2 && text.as_bytes()[1] == b':' {
        return String::new();
    }
    text.to_string()
}

#[cfg(test)]
mod command_path_tests {
    use super::{
        checked_path, delete_file, display_parent, display_path, join_display,
        strip_verbatim_prefix,
    };
    #[cfg(windows)]
    use super::list_with_display;

    #[test]
    fn rejects_relative_and_traversal_paths() {
        assert!(checked_path("notes.txt", false).is_err());
        assert!(checked_path("C:/Users/../Windows/System32", true).is_err());
        assert!(checked_path("", false).is_err());
    }

    #[test]
    fn accepts_absolute_path_under_visible_root() {
        let file = std::env::temp_dir().join("nas_app_checked_path_test.txt");
        std::fs::write(&file, b"ok").expect("写临时文件失败");
        let raw = file.to_string_lossy().to_string();
        let checked = checked_path(&raw, true).expect("绝对路径应通过校验");
        assert!(checked.ends_with("nas_app_checked_path_test.txt"));
        assert!(checked.is_file());
        std::fs::remove_file(checked).expect("清理临时文件失败");
    }

    #[test]
    fn delete_file_is_idempotent_and_file_only() {
        let dir = std::env::temp_dir().join("nas_app_delete_file_test");
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        let file = dir.join("a.txt");
        std::fs::write(&file, b"ok").expect("写临时文件失败");
        let raw = file.to_string_lossy().to_string();

        delete_file(&raw).expect("删除存在的文件");
        assert!(!file.exists());
        delete_file(&raw).expect("文件不存在时应幂等成功");

        assert!(delete_file(&dir.to_string_lossy()).is_err(), "目录不允许删除");
        assert!(delete_file("notes.txt").is_err(), "相对路径仍须拒绝");

        std::fs::remove_dir(&dir).expect("清理临时目录失败");
    }

    #[test]
    #[cfg(windows)]
    fn listing_preserves_the_path_spelling_selected_by_user() {
        let dir = std::env::temp_dir().join("NasAppPathCaseTest");
        std::fs::create_dir_all(&dir).expect("创建临时目录失败");
        let raw = dir.to_string_lossy().to_lowercase();

        let checked = checked_path(&raw, true).expect("校验失败");
        assert!(checked.to_string_lossy().starts_with(r"\\?\"));

        let list = list_with_display(&checked, &raw).expect("列目录失败");
        assert_eq!(list.path, raw);
        assert!(list.entries.iter().all(|entry| entry.path.starts_with(&raw)));

        std::fs::remove_dir(&dir).expect("清理临时目录失败");
    }

    #[test]
    fn strips_windows_verbatim_prefix() {
        assert_eq!(
            strip_verbatim_prefix(r"\\?\D:\Nas\Temp"),
            r"D:\Nas\Temp"
        );
        assert_eq!(
            strip_verbatim_prefix(r"\\?\UNC\server\share"),
            r"\\server\share"
        );
        assert_eq!(strip_verbatim_prefix(r"d:\nas\temp"), r"d:\nas\temp");
    }

    #[test]
    fn display_path_keeps_original_case_and_drive_root() {
        assert_eq!(display_path(r"\\?\D:\Nas\Temp"), r"D:\Nas\Temp");
        assert_eq!(display_path(r"d:\nas\temp\\"), r"d:\nas\temp");
        let drive_root = if cfg!(windows) { "D:\\" } else { "D:" };
        assert_eq!(display_path(r"D:\\"), drive_root);
        assert_eq!(display_path("/"), "/");
    }

    #[test]
    fn joins_and_traverses_display_path() {
        let root = r"d:\nas\temp";
        assert_eq!(join_display(root, "a.txt"), r"d:\nas\temp\a.txt");
        assert_eq!(join_display("D:\\", "a.txt"), r"D:\a.txt");
        assert_eq!(join_display("/", "a.txt"), "/a.txt");
        if cfg!(windows) {
            assert_eq!(display_parent(root), r"d:\nas");
            assert_eq!(display_parent("D:\\"), "");
        }
    }
}
