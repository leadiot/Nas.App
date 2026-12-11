pub use crate::sync::model::VIRTUAL_TAG;
use std::path::{Path, PathBuf};

/// 本地根目录。去掉多余分隔符，但保留盘符根 `D:\`、Unix 根 `/` 与 UNC 共享根。
pub fn native_root(local_path: &str) -> PathBuf {
    let path = local_path.trim();
    let trimmed = path.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        return if path.starts_with('/') {
            PathBuf::from("/")
        } else {
            PathBuf::from(path)
        };
    }
    let bytes = trimmed.as_bytes();
    if bytes.len() == 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return PathBuf::from(format!("{trimmed}\\"));
    }
    if trimmed.starts_with("\\\\") && trimmed[2..].matches('\\').count() == 1 {
        return PathBuf::from(format!("{trimmed}\\"));
    }
    PathBuf::from(trimmed)
}

/// 相对路径转虚拟路径：`nas:/a/b`。
pub fn to_virtual(relative: &str) -> String {
    let relative = relative.replace('\\', "/");
    let relative = relative.trim_matches('/');
    if relative.is_empty() {
        VIRTUAL_TAG.to_string()
    } else {
        format!("{VIRTUAL_TAG}{relative}")
    }
}

/// 虚拟路径转本地路径。
pub fn to_native(root: &Path, virtual_path: &str) -> PathBuf {
    let relative = virtual_path
        .trim()
        .strip_prefix(VIRTUAL_TAG)
        .unwrap_or(virtual_path)
        .trim_start_matches('/')
        .replace('/', std::path::MAIN_SEPARATOR_STR);
    let mut path = root.to_path_buf();
    for part in relative.split(std::path::MAIN_SEPARATOR) {
        if !part.is_empty() && part != "." && part != ".." {
            path.push(part);
        }
    }

    path
}

/// 虚拟路径转远端路径：`/Public/Test/a/b.txt`。
pub fn to_remote(root: &str, virtual_path: &str) -> String {
    let root = root.trim().trim_end_matches('/');
    let relative = virtual_path
        .trim()
        .strip_prefix(VIRTUAL_TAG)
        .unwrap_or(virtual_path)
        .trim_matches('/');
    if relative.is_empty() {
        root.to_string()
    } else if root.is_empty() {
        format!("/{relative}")
    } else {
        format!("{root}/{relative}")
    }
}

/// 拼接虚拟子路径。
pub fn join_virtual(parent: &str, name: &str) -> String {
    let parent = parent.trim_end_matches('/');
    if parent.is_empty() {
        format!("{VIRTUAL_TAG}{name}")
    } else {
        format!("{parent}/{name}")
    }
}

/// 去掉最后一段后的父虚拟路径。
pub fn parent_virtual(path: &str) -> Option<String> {
    let path = path.trim_end_matches('/');
    let index = path.rfind('/')?;
    if index <= VIRTUAL_TAG.len() - 1 {
        return Some(VIRTUAL_TAG.to_string());
    }

    Some(path[..index].to_string())
}

/// 虚拟路径的最后一段名称。
pub fn virtual_name(path: &str) -> String {
    path.trim_end_matches('/')
        .rsplit('/')
        .next()
        .unwrap_or_default()
        .to_string()
}

/// 规范化服务端返回的路径为虚拟路径。
pub fn normalize_virtual(path: &str) -> String {
    let path = path.trim().replace('\\', "/");
    if path.is_empty() {
        return VIRTUAL_TAG.to_string();
    }
    if let Some(rest) = path.strip_prefix(VIRTUAL_TAG) {
        return to_virtual(rest);
    }
    if let Some(rest) = path.strip_prefix('/') {
        return to_virtual(rest);
    }

    to_virtual(&path)
}

/// 服务端返回的路径转虚拟路径：先移除同步目录前缀（含空间目录），再规范化。
pub fn remote_to_virtual(path: &str, remote_root: &str) -> String {
    let path = path.trim().replace('\\', "/");
    let root = remote_root.trim().replace('\\', "/");
    let root = root.trim_end_matches('/');

    if !root.is_empty() {
        let lower = path.to_ascii_lowercase();
        let root_lower = root.to_ascii_lowercase();

        if lower == root_lower {
            return VIRTUAL_TAG.to_string();
        }
        if lower.starts_with(&root_lower) {
            let rest = &path[root.len()..];
            if rest.starts_with('/') {
                return to_virtual(rest);
            }
        }
    }

    normalize_virtual(&path)
}

/// 创建 `.nas/tmp`、`.nas/backup` 与 `.nas/trash`，并把这些客户端自用目录标记为隐藏。
pub fn ensure_nas_dirs(root: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(temp_dir(root))?;
    std::fs::create_dir_all(backup_dir(root))?;
    std::fs::create_dir_all(trash_dir(root))?;

    // 隐藏属性格式与平台无关：Windows 设 hidden 属性，其它平台以 `.` 前缀约定已是隐藏。
    hide_path(&nas_dir(root));
    // hide_path(&temp_dir(root));
    // hide_path(&backup_dir(root));
    // hide_path(&trash_dir(root));

    Ok(())
}

/// Windows 上为路径添加 hidden 属性，保留原有属性；其它平台空实现。
#[cfg(windows)]
fn hide_path(path: &Path) {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{
        GetFileAttributesW, SetFileAttributesW, FILE_ATTRIBUTE_HIDDEN, FILE_FLAGS_AND_ATTRIBUTES,
    };

    let wide: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let ptr = PCWSTR(wide.as_ptr());
    // GetFileAttributesW 返回 u32，INVALID_FILE_ATTRIBUTES 即 u32::MAX。
    let current = unsafe { GetFileAttributesW(ptr) };
    eprintln!("DBG hide {} current=0x{:x}", path.display(), current);
    if current != u32::MAX {
        let attrs = FILE_FLAGS_AND_ATTRIBUTES(current | FILE_ATTRIBUTE_HIDDEN.0);
        let ok = unsafe { SetFileAttributesW(ptr, attrs) };
        eprintln!(
            "DBG hide {} set=0x{:x} ok={:?}",
            path.display(),
            attrs.0,
            ok.as_ref().map_err(|e| e.to_string())
        );
    }
}

#[cfg(not(windows))]
fn hide_path(_path: &Path) {}

pub fn nas_dir(root: &Path) -> PathBuf {
    root.join(".nas")
}

pub fn temp_dir(root: &Path) -> PathBuf {
    nas_dir(root).join("tmp")
}

/// 覆盖前备份目录：纯客户端内部保底副本，不属于用户数据。
pub fn backup_dir(root: &Path) -> PathBuf {
    nas_dir(root).join("backup")
}

/// 逻辑删除副本目录：属于用户数据，保留期与覆盖备份互相独立。
pub fn trash_dir(root: &Path) -> PathBuf {
    nas_dir(root).join("trash")
}

/// 判断路径是否位于 `.nas` 目录。
pub fn is_nas_path(path: &Path) -> bool {
    path.components()
        .any(|part| part.as_os_str().eq_ignore_ascii_case(".nas"))
}

/// 判断虚拟路径或本地路径文本是否包含 `.nas` 目录段。
pub fn is_nas_text(path: &str) -> bool {
    path.split(['\\', '/']).any(|part| part.eq_ignore_ascii_case(".nas"))
}

/// 冲突文件名：`name (yyyyMMdd-HHmmss-N).ext`。
pub fn conflict_name(name: &str, index: u32) -> String {
    let path = Path::new(name);
    let stem = path
        .file_stem()
        .and_then(|item| item.to_str())
        .unwrap_or(name);
    let ext = path.extension().and_then(|item| item.to_str());
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");

    match ext {
        Some(ext) => format!("{stem} ({stamp}-{index}).{ext}"),
        None => format!("{stem} ({stamp}-{index})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_to_virtual() {
        assert_eq!(to_virtual("a\\b"), "nas:/a/b");
        assert_eq!(to_virtual(""), "nas:/");
    }

    #[test]
    fn converts_to_remote() {
        assert_eq!(
            to_remote("/Public/Test", "nas:/a/b.txt"),
            "/Public/Test/a/b.txt"
        );
        assert_eq!(to_remote("/Public/Test/", "nas:/"), "/Public/Test");
    }

    #[test]
    fn joins_virtual() {
        assert_eq!(join_virtual("nas:/a", "b"), "nas:/a/b");
    }

    #[test]
    fn resolves_parent_virtual() {
        assert_eq!(parent_virtual("nas:/a/b"), Some("nas:/a".to_string()));
        assert_eq!(parent_virtual("nas:/a"), Some("nas:/".to_string()));
    }

    #[test]
    fn reads_virtual_name() {
        assert_eq!(virtual_name("nas:/a/b.txt"), "b.txt");
    }

    #[test]
    fn normalizes_virtual() {
        assert_eq!(normalize_virtual("/a\\b"), "nas:/a/b");
        assert_eq!(normalize_virtual("nas:/a/b"), "nas:/a/b");
    }

    #[test]
    fn strips_remote_root() {
        // 同步目录为具体文件夹时，去掉“空间目录 + 文件夹”整段前缀
        assert_eq!(
            remote_to_virtual("/Public/Test/a.txt", "/Public/Test"),
            "nas:/a.txt"
        );
        assert_eq!(
            remote_to_virtual("/Public/Test", "/Public/Test/"),
            "nas:/"
        );
        // 同步目录为空间目录时，只去掉前部空间目录
        assert_eq!(
            remote_to_virtual("/Public/a.txt", "/Public"),
            "nas:/a.txt"
        );
        // 已转换过的虚拟路径保持原样
        assert_eq!(remote_to_virtual("nas:/a/b", "/Public"), "nas:/a/b");
    }

    #[test]
    fn native_root_keeps_drive_and_unc_roots() {
        assert_eq!(native_root(" D:\\ ").to_string_lossy(), "D:\\");
        assert_eq!(native_root("D:\\Nas\\Test\\\\").to_string_lossy(), "D:\\Nas\\Test");
        assert_eq!(native_root("/").to_string_lossy(), "/");
        assert_eq!(native_root("\\\\server\\share\\\\").to_string_lossy(), "\\\\server\\share\\");
    }

    #[test]
    fn converts_to_native() {
        let root = Path::new("C:\\root");
        let native = to_native(root, "nas:/a/b");
        assert!(native.starts_with(root));
        assert!(native.ends_with(Path::new("a").join("b")));
    }

    #[test]
    fn detects_nas_paths() {
        assert!(is_nas_text("nas:/.nas/tmp/a.chunk"));
        assert!(is_nas_text("nas:/.nas/backup/42/report.txt"));
        assert!(is_nas_text("D:\\Nas\\Test\\.NAS\\trash\\a.txt"));
        assert!(!is_nas_text("nas:/docs/.nas-backup/a.txt"));
        assert!(!is_nas_text("nas:/a/nas.txt"));
    }

    #[test]
    fn ensure_nas_dirs_creates_backup_and_trash() {
        let base = std::env::temp_dir().join(format!(
            "nas-dirs-test-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_nas_dirs(&base).unwrap();
        assert!(temp_dir(&base).is_dir());
        assert!(backup_dir(&base).is_dir());
        assert!(trash_dir(&base).is_dir());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[cfg(windows)]
    #[test]
    fn ensure_nas_dirs_marks_nas_hidden_on_windows() {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{GetFileAttributesW, FILE_ATTRIBUTE_HIDDEN};

        fn is_hidden(dir: &std::path::Path) -> bool {
            let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
            let attrs = unsafe { GetFileAttributesW(PCWSTR(wide.as_ptr())) };
            attrs & FILE_ATTRIBUTE_HIDDEN.0 != 0
        }

        let base = std::env::temp_dir().join(format!(
            "nas-dirs-hidden-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        ensure_nas_dirs(&base).unwrap();
        for dir in [
            nas_dir(&base),
            // temp_dir(&base),
            // backup_dir(&base),
            // trash_dir(&base),
        ] {
            assert!(is_hidden(&dir), "目录未隐藏: {}", dir.display());
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn builds_conflict_name() {
        let name = conflict_name("a.txt", 1);
        assert!(name.starts_with("a ("), "unexpected name: {name}");
        assert!(name.ends_with(".txt"), "unexpected name: {name}");
        assert!(name.contains('-'), "unexpected name: {name}");
        assert!(name.contains("-1)"), "unexpected name: {name}");
    }
}
