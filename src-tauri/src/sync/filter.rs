use crate::db::nas_cfg_folder;
use crate::sync::model::{boolean, kind};
use crate::sync::paths::is_nas_path;
use std::path::Path;

/// 目录配置的包含/排除规则。
#[derive(Debug, Clone)]
pub struct Filter {
    pub include_all: bool,
    pub include_cats: Vec<i32>,
    pub include_exts: Vec<String>,
    pub include_docs: Vec<String>,
    pub include_dirs: Vec<String>,
    pub exclude_exts: Vec<String>,
    pub exclude_docs: Vec<String>,
    pub exclude_dirs: Vec<String>,
    pub min_size: i64,
    pub max_size: i64,
}

impl Filter {
    pub fn from_folder(folder: &nas_cfg_folder::Model) -> Self {
        Self {
            include_all: folder.include_all == boolean::YES,
            include_cats: split_cats(folder.include_cats.as_deref()),
            include_exts: split_list(folder.include_exts.as_deref()),
            include_docs: split_list(folder.include_docs.as_deref()),
            include_dirs: split_list(folder.include_dirs.as_deref()),
            exclude_exts: split_list(folder.exclude_exts.as_deref()),
            exclude_docs: split_list(folder.exclude_docs.as_deref()),
            exclude_dirs: split_list(folder.exclude_dirs.as_deref()),
            min_size: folder.min_size,
            max_size: folder.max_size,
        }
    }

    /// 判断文件是否参与同步。`relative_dir` 为相对根目录的父路径（`a/b`）。
    pub fn is_accept(&self, relative_dir: &str, name: &str, size: i64) -> bool {
        if self.min_size > 0 && size < self.min_size {
            return false;
        }
        if self.max_size > 0 && size > self.max_size {
            return false;
        }
        if self.is_exclude(relative_dir, name) {
            return false;
        }
        if self.include_all {
            return true;
        }
        if self.include_cats.contains(&kind_of(name)) {
            return true;
        }

        let ext = extension(name);
        if !ext.is_empty() && self.include_exts.iter().any(|item| item.eq_ignore_ascii_case(&ext)) {
            return true;
        }
        if self
            .include_docs
            .iter()
            .any(|pattern| glob_match(pattern, name))
        {
            return true;
        }
        if !relative_dir.is_empty()
            && self
                .include_dirs
                .iter()
                .any(|item| dir_match(relative_dir, item))
        {
            return true;
        }

        false
    }

    fn is_exclude(&self, relative_dir: &str, name: &str) -> bool {
        let ext = extension(name);
        if !ext.is_empty() && self.exclude_exts.iter().any(|item| item.eq_ignore_ascii_case(&ext)) {
            return true;
        }
        if self
            .exclude_docs
            .iter()
            .any(|pattern| glob_match(pattern, name))
        {
            return true;
        }
        if !relative_dir.is_empty()
            && self
                .exclude_dirs
                .iter()
                .any(|item| dir_match(relative_dir, item))
        {
            return true;
        }

        false
    }

    pub fn accepts_dir(&self, relative_dir: &str) -> bool {
        if self.exclude_dirs.is_empty() {
            return true;
        }

        !self
            .exclude_dirs
            .iter()
            .any(|item| dir_match(relative_dir, item))
    }
}

/// 系统文件或临时文件。
pub fn is_system_file(path: &Path, name: &str) -> bool {
    if is_nas_path(path) {
        return true;
    }
    // Android / Linux 没有隐藏属性位，隐藏文件的唯一约定是 "." 前缀；
    // 点目录（.thumbnails / .trashed / .nomedia 等）同样命中，与 Windows 跳过隐藏属性
    // 文件的行为对齐，避免两端「隐藏文件是否同步」不一致。
    if name.starts_with('.') {
        return true;
    }
    let lower = name.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "thumbs.db" | "desktop.ini" | ".ds_store" | "ehthumbs.db"
    ) {
        return true;
    }
    if lower.starts_with("~$") || lower.ends_with(".tmp") || lower.ends_with(".part") {
        return true;
    }

    system_attributes(path)
}

#[cfg(windows)]
fn system_attributes(path: &Path) -> bool {
    use std::os::windows::fs::MetadataExt;

    const HIDDEN: u32 = 0x2;
    const SYSTEM: u32 = 0x4;

    std::fs::symlink_metadata(path)
        .map(|meta| {
            let attrs = meta.file_attributes();
            attrs & HIDDEN != 0 || attrs & SYSTEM != 0
        })
        .unwrap_or(false)
}

#[cfg(not(windows))]
fn system_attributes(path: &Path) -> bool {
    std::fs::symlink_metadata(path)
        .map(|meta| meta.file_type().is_symlink())
        .unwrap_or(false)
}

/// 按扩展名归类。
pub fn kind_of(name: &str) -> i32 {
    let ext = extension(name);
    if ext.is_empty() {
        return kind::NONE;
    }
    if matches!(
        ext.as_str(),
        "jpg" | "jpeg" | "png" | "gif" | "bmp" | "webp" | "tif" | "tiff" | "heic" | "svg"
            | "ico" | "raw"
    ) {
        return kind::IMAGE;
    }
    if matches!(
        ext.as_str(),
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "ape" | "amr"
    ) {
        return kind::AUDIO;
    }
    if matches!(
        ext.as_str(),
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "ts" | "m4v" | "mpg" | "mpeg"
    ) {
        return kind::VIDEO;
    }
    if matches!(
        ext.as_str(),
        "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "pdf" | "txt" | "md" | "rtf"
            | "csv" | "odt" | "ods" | "odp" | "epub"
    ) {
        return kind::OFFICE;
    }
    if matches!(
        ext.as_str(),
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "iso" | "cab"
    ) {
        return kind::ARCHIVE;
    }

    kind::NONE
}

fn extension(name: &str) -> String {
    Path::new(name)
        .extension()
        .and_then(|item| item.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn split_list(text: Option<&str>) -> Vec<String> {
    text.unwrap_or_default()
        .split([';', ',', '|', '\n'])
        .map(|item| item.trim().trim_matches(['\\', '/']).to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

fn split_cats(text: Option<&str>) -> Vec<i32> {
    text.unwrap_or_default()
        .split([';', ',', '|', '\n'])
        .filter_map(|item| item.trim().parse::<i32>().ok())
        .collect()
}

fn dir_match(relative_dir: &str, pattern: &str) -> bool {
    let relative = relative_dir.replace('\\', "/").to_ascii_lowercase();
    let pattern = pattern
        .replace('\\', "/")
        .trim_matches('/')
        .to_ascii_lowercase();
    if pattern.is_empty() {
        return false;
    }

    // 按目录段边界匹配，前缀/后缀不再 format!，中间段补斜杠后只查一次。
    relative == pattern
        || relative
            .strip_prefix(&pattern)
            .is_some_and(|rest| rest.starts_with('/'))
        || relative
            .strip_suffix(&pattern)
            .is_some_and(|rest| rest.ends_with('/'))
        || format!("/{relative}/").contains(&format!("/{pattern}/"))
}

/// 支持 `*` 与 `?` 的文件名匹配。
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern: Vec<char> = pattern.to_ascii_lowercase().chars().collect();
    let text: Vec<char> = text.to_ascii_lowercase().chars().collect();
    let mut p = 0;
    let mut t = 0;
    let mut star: Option<usize> = None;
    let mut mark = 0;

    while t < text.len() {
        if p < pattern.len() && (pattern[p] == '?' || pattern[p] == text[t]) {
            p += 1;
            t += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some(p);
            mark = t;
            p += 1;
        } else if let Some(index) = star {
            p = index + 1;
            mark += 1;
            t = mark;
        } else {
            return false;
        }
    }

    while p < pattern.len() && pattern[p] == '*' {
        p += 1;
    }

    p == pattern.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_matches_names() {
        assert!(glob_match("*.txt", "a.txt"));
        assert!(glob_match("doc-?.md", "doc-1.md"));
        assert!(!glob_match("*.txt", "a.md"));
    }

    #[test]
    fn classifies_kind() {
        assert_eq!(kind_of("a.JPG"), kind::IMAGE);
        assert_eq!(kind_of("a.mp4"), kind::VIDEO);
        assert_eq!(kind_of("a.zip"), kind::ARCHIVE);
    }

    #[test]
    fn ignores_dot_prefixed_entries() {
        // Android / Linux 以 "." 前缀表示隐藏，点文件与点目录都不参与同步。
        assert!(is_system_file(Path::new("nas:/photos/.nomedia"), ".nomedia"));
        assert!(is_system_file(
            Path::new("nas:/photos/.thumbnails"),
            ".thumbnails"
        ));
        assert!(is_system_file(
            Path::new("nas:/photos/.hidden.jpg"),
            ".hidden.jpg"
        ));
    }

    #[test]
    fn keeps_regular_entries() {
        assert!(!is_system_file(
            Path::new("nas:/photos/IMG_0001.jpg"),
            "IMG_0001.jpg"
        ));
        assert!(!is_system_file(Path::new("nas:/docs/notes.txt"), "notes.txt"));
        // 只认开头的点；名字中间的 "." 是扩展名分隔符，不影响判断。
        assert!(!is_system_file(Path::new("nas:/docs/a.b.txt"), "a.b.txt"));
    }
}
