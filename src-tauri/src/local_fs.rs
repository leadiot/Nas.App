use crate::error::{AppError, AppResult};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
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

    Ok(TextFile {
        path: target.to_string_lossy().to_string(),
        content: String::from_utf8_lossy(&bytes).to_string(),
        size: bytes.len() as i64,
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

    fs::write(target, content.as_bytes())
        .map_err(|e| AppError::Io(format!("{}: {e}", target.display())))?;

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

/// 列出指定目录下的文件与文件夹，目录优先、名称升序。
pub fn list(path: &str) -> AppResult<LocalList> {
    let target = if path.trim().is_empty() {
        PathBuf::from(home())
    } else {
        PathBuf::from(path.trim())
    };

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
            name,
            path: item.path().to_string_lossy().to_string(),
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
        path: target.to_string_lossy().to_string(),
        parent: target
            .parent()
            .map(|parent| parent.to_string_lossy().to_string())
            .unwrap_or_default(),
        entries,
    })
}
