use crate::db::nas_cfg_folder;
use crate::sync::model::{boolean, kind};
use crate::sync::paths::is_nas_path;
use crate::sync::rules::RuleSet;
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
    /// 规则表编译结果；为空时使用旧 include/exclude 字段。
    rules: Option<RuleSet>,
}

impl Filter {
    pub fn from_folder(folder: &nas_cfg_folder::Model, rules_text: &str) -> Self {
        let rules = RuleSet::parse(rules_text).ok().filter(|set| !set.is_empty());
        Self {
            include_all: folder.include_all == boolean::YES,
            include_cats: decode_cats(folder.include_cats.as_deref()),
            include_exts: decode_exts(folder.include_exts.as_deref()),
            include_docs: decode_list(folder.include_docs.as_deref()),
            include_dirs: decode_list(folder.include_dirs.as_deref()),
            exclude_exts: decode_exts(folder.exclude_exts.as_deref()),
            exclude_docs: decode_list(folder.exclude_docs.as_deref()),
            exclude_dirs: decode_list(folder.exclude_dirs.as_deref()),
            min_size: folder.min_size,
            max_size: folder.max_size,
            rules,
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
        let relative = join_relative(relative_dir, name);
        if self
            .rules
            .as_ref()
            .is_some_and(|set| set.is_ignored(&relative, false))
        {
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
        if relative_dir.is_empty() {
            return true;
        }
        if self
            .rules
            .as_ref()
            .is_some_and(|set| set.is_ignored(relative_dir, true))
        {
            return false;
        }
        !self
            .exclude_dirs
            .iter()
            .any(|item| dir_match(relative_dir, item))
    }

    /// 按完整虚拟路径判断台账项是否仍参与同步，供删除判定使用。
    pub fn accepts_path(&self, virtual_path: &str, is_dir: bool, size: i64) -> bool {
        let relative = virtual_path
            .trim_start_matches("nas:/")
            .trim_start_matches('/')
            .replace('\\', "/");
        if relative.is_empty() {
            return true;
        }
        let name = relative.rsplit('/').next().unwrap_or(&relative);
        let parent = match relative.rfind('/') {
            Some(index) => &relative[..index],
            None => "",
        };
        if is_dir {
            self.accepts_dir(&relative)
        } else {
            self.is_accept(parent, name, size)
        }
    }
}

/// 系统文件或临时文件。
///
/// 这里只保留「无法用目录排除规则表达」的硬边界：隐藏文件前缀、`.nas`、
/// ext 分区根的 `lost+found`，以及非普通文件（见 `system_attributes`）。
/// `Thumbs.db` / `desktop.ini` / `~$*` / `*.part` 等垃圾文件改为目录级排除规则，
/// 新建目录时由前端预填默认值，用户可自行增删。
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
    // ext 分区根的 fsck 恢复目录：通常 root 独占，读取必然权限报错。
    if name.eq_ignore_ascii_case("lost+found") {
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
    use std::os::unix::fs::FileTypeExt;

    std::fs::symlink_metadata(path)
        .map(|meta| {
            let ft = meta.file_type();
            // 链接、FIFO、socket、设备节点都不是可同步的普通文件：链接会带来目录环与
            // 越界访问，其余读取会阻塞或直接失败（如 ~/.gnupg/S.gpg-agent）。
            ft.is_symlink()
                || ft.is_fifo()
                || ft.is_socket()
                || ft.is_block_device()
                || ft.is_char_device()
        })
        .unwrap_or(false)
}

/// 分类对应的扩展名，迁移旧分类规则时与 `kind_of` 共用同一份定义。
pub(crate) fn extensions_for_kind(cat: i32) -> &'static [&'static str] {
    match cat {
        kind::IMAGE => &[
            "jpg", "jpeg", "png", "gif", "bmp", "webp", "tif", "tiff", "heic", "svg", "ico",
            "raw",
        ],
        kind::AUDIO => &["mp3", "wav", "flac", "aac", "ogg", "m4a", "wma", "ape", "amr"],
        kind::VIDEO => &[
            "mp4", "mkv", "avi", "mov", "wmv", "flv", "webm", "ts", "m4v", "mpg", "mpeg",
        ],
        kind::OFFICE => &[
            "doc", "docx", "xls", "xlsx", "ppt", "pptx", "pdf", "txt", "md", "rtf", "csv",
            "odt", "ods", "odp", "epub",
        ],
        kind::ARCHIVE => &["zip", "rar", "7z", "tar", "gz", "bz2", "xz", "iso", "cab"],
        _ => &[],
    }
}

/// 按扩展名归类：优先服务端 scm_res_ext 规则缓存，与服务端 kind 同源；
/// 无规则时回退内置分类表，保证离线且无快照时本地同步仍可工作。
pub fn kind_of(name: &str) -> i32 {
    let ext = extension(name);
    if ext.is_empty() {
        return kind::NONE;
    }
    if let Some(kind) = crate::api::file_types::kind_of_ext(&ext) {
        return kind;
    }
    for cat in [
        kind::IMAGE,
        kind::AUDIO,
        kind::VIDEO,
        kind::OFFICE,
        kind::ARCHIVE,
    ] {
        if extensions_for_kind(cat)
            .iter()
            .any(|item| item.eq_ignore_ascii_case(&ext))
        {
            return cat;
        }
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

/// 保存端把规则写成 JSON 数组，旧库仍可能是分号明文；两种格式都接受。
pub(crate) fn decode_list(text: Option<&str>) -> Vec<String> {
    let Some(text) = text else {
        return Vec::new();
    };
    let text = text.trim();
    if text.is_empty() {
        return Vec::new();
    }
    if let Ok(items) = serde_json::from_str::<Vec<String>>(text) {
        return items
            .into_iter()
            .map(|item| item.trim().trim_matches(['\\', '/']).to_string())
            .filter(|item| !item.is_empty())
            .collect();
    }
    split_list(Some(text))
}

pub(crate) fn decode_exts(text: Option<&str>) -> Vec<String> {
    decode_list(text)
        .into_iter()
        .map(|item| item.trim_start_matches('.').to_string())
        .filter(|item| !item.is_empty())
        .collect()
}

pub(crate) fn decode_cats(text: Option<&str>) -> Vec<i32> {
    let Some(text) = text else {
        return Vec::new();
    };
    let text = text.trim();
    if let Ok(items) = serde_json::from_str::<Vec<i32>>(text) {
        return items;
    }
    split_cats(Some(text))
}

fn join_relative(relative_dir: &str, name: &str) -> String {
    if relative_dir.is_empty() {
        name.to_string()
    } else {
        format!("{}/{}", relative_dir.replace('\\', "/"), name)
    }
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
        // macOS Finder 的目录元数据也由这条规则覆盖，不再单独列名。
        assert!(is_system_file(
            Path::new("nas:/photos/.DS_Store"),
            ".DS_Store"
        ));
    }

    #[test]
    fn keeps_junk_names_for_configurable_excludes() {
        // 垃圾文件名单已改为目录级排除规则（新建目录默认预填），扫描层不再固定跳过。
        assert!(!is_system_file(
            Path::new("nas:/photos/Thumbs.db"),
            "Thumbs.db"
        ));
        assert!(!is_system_file(
            Path::new("nas:/photos/desktop.ini"),
            "desktop.ini"
        ));
        assert!(!is_system_file(
            Path::new("nas:/docs/~$report.docx"),
            "~$report.docx"
        ));
        assert!(!is_system_file(
            Path::new("nas:/downloads/a.zip.part"),
            "a.zip.part"
        ));
    }

    #[test]
    fn ignores_lost_found() {
        // 不可读目录属于硬边界，仍由扫描层固定跳过（大小写不敏感）。
        assert!(is_system_file(Path::new("nas:/mnt/lost+found"), "lost+found"));
        assert!(is_system_file(Path::new("nas:/mnt/Lost+Found"), "Lost+Found"));
    }

    #[test]
    fn exclude_docs_patterns_cover_default_junk() {
        // 新建目录预填的默认排除项必须能盖住这些名字（与前端 syncDefaults.js 保持一致）。
        let filter = Filter {
            include_all: true,
            include_cats: vec![],
            include_exts: vec![],
            include_docs: vec![],
            include_dirs: vec![],
            exclude_exts: vec![],
            exclude_docs: split_list(Some("thumbs.db;desktop.ini;ehthumbs.db;~$*;*.part")),
            exclude_dirs: vec![],
            min_size: 0,
            max_size: 0,
            rules: None,
        };
        assert!(!filter.is_accept("", "Thumbs.db", 10));
        assert!(!filter.is_accept("", "desktop.ini", 10));
        assert!(!filter.is_accept("", "ehthumbs.db", 10));
        assert!(!filter.is_accept("", "~$report.docx", 10));
        assert!(!filter.is_accept("", "a.zip.part", 10));
        assert!(filter.is_accept("", "report.docx", 10));
    }

    #[test]
    fn loads_saved_json_lists() {
        // 保存端写入 JSON 数组，过滤器必须能直接消费。
        assert_eq!(
            decode_list(Some(r#"["*.tmp","thumbs.db"]"#)),
            vec!["*.tmp", "thumbs.db"]
        );
        assert_eq!(
            decode_exts(Some(r#"[" .tmp",".log"]"#)),
            vec!["tmp", "log"]
        );
        assert_eq!(decode_cats(Some("[1,2]")), vec![1, 2]);
        // 旧库分号明文继续兼容。
        assert_eq!(
            decode_list(Some("*.tmp;thumbs.db")),
            vec!["*.tmp", "thumbs.db"]
        );

        let filter = Filter {
            include_all: true,
            include_cats: vec![],
            include_exts: vec![],
            include_docs: vec![],
            include_dirs: vec![],
            exclude_exts: vec![],
            exclude_docs: decode_list(Some(r#"["thumbs.db","*.part"]"#)),
            exclude_dirs: vec![],
            min_size: 0,
            max_size: 0,
            rules: None,
        };
        assert!(!filter.is_accept("", "Thumbs.db", 10));
        assert!(!filter.is_accept("", "a.zip.part", 10));
        assert!(filter.is_accept("", "report.docx", 10));
    }

    #[test]
    fn rule_excludes_ledger_path_without_delete() {
        let filter = Filter {
            include_all: true,
            include_cats: vec![],
            include_exts: vec![],
            include_docs: vec![],
            include_dirs: vec![],
            exclude_exts: vec![],
            exclude_docs: vec![],
            exclude_dirs: vec![],
            min_size: 0,
            max_size: 0,
            rules: RuleSet::parse("*.log\nbuild/").ok(),
        };
        assert!(!filter.accepts_path("nas:/logs/a.log", false, 10));
        assert!(filter.accepts_path("nas:/logs/a.txt", false, 10));
        assert!(!filter.accepts_path("nas:/build", true, 0));
        assert!(!filter.accepts_path("nas:/build/x.txt", false, 10));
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

    #[test]
    fn keeps_regular_file_on_disk() {
        // 名字不在黑名单、也不是隐藏或特殊文件的真实文件应正常参与同步。
        let path = std::env::temp_dir().join(format!(
            "nas-filter-regular-{}.txt",
            std::process::id()
        ));
        std::fs::write(&path, b"x").unwrap();
        assert!(!is_system_file(&path, "nas-filter-regular.txt"));
        let _ = std::fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn ignores_symlink_and_socket() {
        use std::os::unix::fs::symlink;
        use std::os::unix::net::UnixListener;

        let base = std::env::temp_dir().join(format!("nas-filter-unix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let target = base.join("target.txt");
        std::fs::write(&target, b"x").unwrap();
        let link = base.join("link.txt");
        symlink(&target, &link).unwrap();
        assert!(is_system_file(&link, "link.txt"));

        // socket 与 FIFO / 设备节点同属「非普通文件」，用 socket 覆盖该分支（建 FIFO 需要 mkfifo）。
        let sock = base.join("agent.sock");
        let listener = UnixListener::bind(&sock).unwrap();
        assert!(is_system_file(&sock, "agent.sock"));
        drop(listener);

        let _ = std::fs::remove_dir_all(&base);
    }
}
