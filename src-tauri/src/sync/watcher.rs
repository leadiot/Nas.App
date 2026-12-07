use crate::error::{AppError, AppResult};
use crate::logger;
use crate::sync::paths;
use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};

/// 最多保留的重命名提示数量，避免异常事件无限占用内存。
const MAX_HINTS: usize = 1024;
/// 自身写入结束后继续忽略事件的宽限期，覆盖操作系统延迟上报。
const SUPPRESS_GRACE: Duration = Duration::from_secs(3);

/// 自身写入路径表：值为空表示写入进行中；有值记录宽限期截止时刻与写入结束时的 mtime。
/// 宽限期内若文件 mtime 又变化，说明用户紧接着改了文件，必须放行真实事件。
static SUPPRESSED: LazyLock<Mutex<HashMap<PathBuf, Option<(Instant, Option<SystemTime>)>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// 自身写入抑制句柄，释放后保留短暂宽限期。
pub struct Suppression {
    path: PathBuf,
}

impl Drop for Suppression {
    fn drop(&mut self) {
        let mtime = std::fs::metadata(&self.path)
            .and_then(|meta| meta.modified())
            .ok();
        if let Ok(mut list) = SUPPRESSED.lock() {
            list.insert(
                self.path.clone(),
                Some((Instant::now() + SUPPRESS_GRACE, mtime)),
            );
        }
    }
}

/// 抑制指定路径及其子路径产生的文件事件。
pub fn suppress(path: &Path) -> Suppression {
    let path = path.to_path_buf();
    let now = Instant::now();
    if let Ok(mut list) = SUPPRESSED.lock() {
        list.retain(|_, state| state.map(|(deadline, _)| deadline > now).unwrap_or(true));
        list.insert(path.clone(), None);
    }

    Suppression { path }
}

/// 判断事件路径是否由自身写入产生。
fn is_suppressed(path: &Path) -> bool {
    let now = Instant::now();
    let Ok(mut list) = SUPPRESSED.lock() else {
        return false;
    };
    let current_mtime = std::fs::metadata(path).and_then(|meta| meta.modified()).ok();
    let mut matched = false;
    list.retain(|prefix, state| {
        match state {
            // 写入进行中：整棵子树都忽略。
            None => {
                if path == prefix || path.starts_with(prefix) {
                    matched = true;
                }
                true
            }
            Some((deadline, recorded_mtime)) => {
                if *deadline <= now {
                    return false;
                }
                if path == prefix || path.starts_with(prefix) {
                    // mtime 变了说明是用户的新修改，不能再按自身写入吞掉。
                    let changed = recorded_mtime.is_some()
                        && current_mtime.is_some()
                        && recorded_mtime != &current_mtime;
                    if changed {
                        false
                    } else {
                        matched = true;
                        true
                    }
                } else {
                    true
                }
            }
        }
    });

    matched
}

/// 单路径 rename 事件配对窗口：inotify/Android 常把重命名拆成 From/To 两个事件。
const RENAME_PAIR_WINDOW: Duration = Duration::from_secs(2);
static RENAME_HINTS: LazyLock<Mutex<Vec<(PathBuf, RenameMode, Instant)>>> =
    LazyLock::new(|| Mutex::new(Vec::new()));

/// 处理单路径 rename 事件：优先与窗口内的相反事件配对，配对失败时留下提示。
fn pair_single_rename(root: &Path, path: &Path, mode: RenameMode, current: &mut ChangeSet) {
    let Ok(mut hints) = RENAME_HINTS.lock() else {
        return;
    };
    let now = Instant::now();
    hints.retain(|(_, _, time)| now.duration_since(*time) <= RENAME_PAIR_WINDOW);
    let parent = path.parent();
    let opposite = |candidate: &RenameMode| {
        (matches!(mode, RenameMode::From) && matches!(candidate, RenameMode::To))
            || (matches!(mode, RenameMode::To) && matches!(candidate, RenameMode::From))
    };
    let found = hints.iter().position(|(hint_path, hint_mode, _)| {
        opposite(hint_mode) && hint_path.parent() == parent
    });
    if let Some(index) = found {
        let (other, _, _) = hints.remove(index);
        let (old, new) = if matches!(mode, RenameMode::From) {
            (path.to_path_buf(), other)
        } else {
            (other, path.to_path_buf())
        };
        if let (Some(old), Some(new)) = (
            relative_virtual(root, &old),
            relative_virtual(root, &new),
        ) {
            current.add_rename(old, new);
        }
        return;
    }
    if hints.len() >= MAX_HINTS {
        hints.remove(0);
    }
    hints.push((path.to_path_buf(), mode, now));
}

/// 一次扫描需要处理的变化集合。
#[derive(Default)]
pub struct ChangeSet {
    /// 发生变化的虚拟目录，扫描时只处理这些目录及其子树。
    pub dirs: HashSet<String>,
    /// 明确的重命名对，优先用于配对。
    pub renames: Vec<(String, String)>,
    /// 是否必须执行整树扫描，例如事件溢出或路径无法解析。
    pub full: bool,
}

impl ChangeSet {
    fn is_empty(&self) -> bool {
        self.dirs.is_empty() && !self.full
    }

    /// 记录事件路径所属的目录。
    fn add_path(&mut self, root: &Path, path: &Path) {
        // `.nas` 是客户端自用的临时、备份与回收目录，不属于同步内容。
        if paths::is_nas_path(path) {
            return;
        }
        let Some(virtual_path) = relative_virtual(root, path) else {
            logger::warn(
                "侦听",
                format!("事件路径不在监听根目录内：{}", path.display()),
            );
            self.full = true;
            return;
        };
        let dir = paths::parent_virtual(&virtual_path)
            .unwrap_or_else(|| paths::VIRTUAL_TAG.to_string());
        self.dirs.insert(dir);
    }

    fn add_rename(&mut self, old: String, new: String) {
        // 涉及 `.nas` 的重命名不参与同步配对。
        if paths::is_nas_path(Path::new(&old)) || paths::is_nas_path(Path::new(&new)) {
            return;
        }
        while self.renames.len() >= MAX_HINTS {
            self.renames.remove(0);
        }
        self.renames.push((old, new));
    }
}

/// 目录文件侦听句柄，只负责收集变化目录和明确的重命名对。
pub struct FolderWatcher {
    _watcher: RecommendedWatcher,
    changes: Arc<Mutex<ChangeSet>>,
    root: PathBuf,
}

impl FolderWatcher {
    /// 启动递归文件侦听。
    pub fn start(root: &Path) -> AppResult<Self> {
        if !root.is_dir() {
            return Err(AppError::Api(format!(
                "监听目录不存在：{}",
                root.display()
            )));
        }

        let changes = Arc::new(Mutex::new(ChangeSet::default()));
        let shared = changes.clone();
        let event_root = root.to_path_buf();

        let mut watcher =
            notify::recommended_watcher(move |result: notify::Result<notify::Event>| {
                let event = match result {
                    Ok(event) => event,
                    Err(error) => {
                        // 侦听异常可能已经丢失事件，强制下一次做整树校准。
                        if let Ok(mut current) = shared.lock() {
                            current.full = true;
                        }
                        logger::warn("侦听", format!("文件事件异常：{error}"));
                        return;
                    }
                };
                if !is_change(&event.kind) {
                    return;
                }
                // `.nas` 事件（临时/备份/回收）与同步无关，放在自身写入判定与日志之前短路，
                // 避免为每条分片写入做元数据查询；空路径事件仍需走整树校准。
                if only_nas_paths(&event) {
                    return;
                }
                // 自身写入产生的事件不触发扫描，避免下载后重复上传。
                if !event.paths.is_empty() && event.paths.iter().all(|path| is_suppressed(path)) {
                    logger::info(
                        "侦听",
                        format!(
                            "忽略自身操作事件：{:?} {}",
                            event.kind,
                            display_paths(&event.paths)
                        ),
                    );
                    return;
                }
                if event.paths.is_empty() {
                    logger::warn("侦听", "文件事件缺少路径，改为整树校准扫描");
                    if let Ok(mut current) = shared.lock() {
                        current.full = true;
                    }
                    return;
                }

                logger::info(
                    "侦听",
                    format!(
                        "收到文件事件：{:?} {}",
                        event.kind,
                        display_paths(&event.paths)
                    ),
                );

                let Ok(mut current) = shared.lock() else {
                    return;
                };
                for path in &event.paths {
                    current.add_path(&event_root, path);
                }

                let EventKind::Modify(ModifyKind::Name(mode)) = event.kind else {
                    return;
                };
                if event.paths.len() >= 2 {
                    let (Some(old), Some(new)) = (
                        relative_virtual(&event_root, &event.paths[0]),
                        relative_virtual(&event_root, &event.paths[1]),
                    ) else {
                        return;
                    };
                    logger::info("侦听", format!("识别重命名：{old} -> {new}"));
                    current.add_rename(old, new);
                } else if event.paths.len() == 1 {
                    // Linux/Android 的 inotify 常见拆成两个单路径事件，直接 return 会退化成删+建，丢失 nas_id。
                    pair_single_rename(&event_root, &event.paths[0], mode, &mut current);
                }
            })
            .map_err(|error| AppError::Api(format!("启动文件侦听失败：{error}")))?;

        watcher
            .watch(root, RecursiveMode::Recursive)
            .map_err(|error| {
                AppError::Api(format!("监听目录失败：{}（{error}）", root.display()))
            })?;

        Ok(Self {
            _watcher: watcher,
            changes,
            root: root.to_path_buf(),
        })
    }

    /// 监听根目录，用于判断目录配置是否发生变化。
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// 是否存在待处理的变化。
    pub fn peek_dirty(&self) -> bool {
        self.changes
            .lock()
            .map(|current| !current.is_empty())
            .unwrap_or(false)
    }

    /// 取出并清空当前变化集合。
    pub fn take_changes(&self) -> ChangeSet {
        match self.changes.lock() {
            Ok(mut current) => std::mem::take(&mut *current),
            Err(_) => ChangeSet::default(),
        }
    }

    /// 标记需要整树校准，用于侦听恢复后补齐空窗期。
    pub fn mark_full(&self) {
        if let Ok(mut current) = self.changes.lock() {
            current.full = true;
        }
    }
}

/// 只关心内容、名称和增删事件，忽略文件访问事件，避免扫描被读取操作放大。
fn is_change(kind: &EventKind) -> bool {
    !matches!(kind, EventKind::Access(_))
}

/// 整条事件是否都发生在 `.nas` 内：是则与同步完全无关，可直接丢弃。
fn only_nas_paths(event: &notify::Event) -> bool {
    !event.paths.is_empty() && event.paths.iter().all(|path| paths::is_nas_path(path))
}

/// 事件路径摘要，最多展示 3 条，避免日志过长。
fn display_paths(paths: &[PathBuf]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .take(3)
        .map(|path| path.display().to_string())
        .collect();
    if paths.len() > shown.len() {
        format!("{} 等 {} 条", shown.join("、"), paths.len())
    } else {
        shown.join("、")
    }
}

/// 将事件中的本地路径转换为相对监听根目录的虚拟路径。
fn relative_virtual(root: &Path, path: &Path) -> Option<String> {
    let relative = path.strip_prefix(root).ok()?;
    let text = relative.to_string_lossy();
    if text.is_empty() {
        return Some(paths::VIRTUAL_TAG.to_string());
    }

    Some(paths::to_virtual(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aggregates_changes_by_parent_dir() {
        let root = Path::new("sync-root");
        let mut changes = ChangeSet::default();
        changes.add_path(root, &root.join("a").join("x.txt"));
        changes.add_path(root, &root.join("a").join("y.txt"));
        changes.add_path(root, &root.join("a").join("sub").join("z.txt"));
        changes.add_path(root, &root.join("b"));

        assert!(!changes.full);
        let mut dirs: Vec<String> = changes.dirs.iter().cloned().collect();
        dirs.sort();
        assert_eq!(
            dirs,
            vec![
                "nas:/".to_string(),
                "nas:/a".to_string(),
                "nas:/a/sub".to_string(),
            ]
        );
    }

    #[test]
    fn ignores_nas_directory_changes() {
        let root = Path::new("sync-root");
        let mut changes = ChangeSet::default();
        changes.add_path(root, &root.join(".nas"));
        changes.add_path(root, &root.join(".nas").join("tmp").join("5.chunk"));
        changes.add_rename("nas:/.nas/a".to_string(), "nas:/.nas/b".to_string());

        assert!(changes.dirs.is_empty());
        assert!(changes.renames.is_empty());
        assert!(!changes.full);
    }

    #[test]
    fn shortens_long_event_paths() {
        let paths: Vec<PathBuf> = (0..5).map(|index| PathBuf::from(format!("a{index}"))).collect();

        assert_eq!(display_paths(&paths[..2]), "a0、a1");
        assert_eq!(display_paths(&paths), "a0、a1、a2 等 5 条");
    }

    #[test]
    fn drops_events_entirely_inside_nas_dir() {
        let root = Path::new("sync-root");
        let event = |paths: Vec<PathBuf>| notify::Event {
            kind: EventKind::Any,
            paths,
            attrs: Default::default(),
        };

        assert!(only_nas_paths(&event(vec![
            root.join(".nas").join("trash").join("a.txt"),
            root.join(".nas").join("tmp").join("5.chunk"),
        ])));
        // 空路径事件不能误判为 .nas，必须落到整树校准分支。
        assert!(!only_nas_paths(&event(vec![])));
        assert!(!only_nas_paths(&event(vec![root.join("a.txt")])));
        assert!(!only_nas_paths(&event(vec![
            root.join(".nas").join("a.txt"),
            root.join("b.txt"),
        ])));
    }

    #[test]
    fn suppresses_own_write_paths() {
        let root = std::env::temp_dir().join("nas-watcher-suppress-test");
        let target = root.join("file.txt");
        let temp = target.with_extension("nas");

        {
            let _guard = suppress(&target);
            let _temp_guard = suppress(&temp);
            assert!(is_suppressed(&target));
            assert!(is_suppressed(&temp));
            assert!(is_suppressed(&target.join("child")));
        }

        // 释放后仍有短暂宽限期，覆盖延迟上报的事件。
        assert!(is_suppressed(&target));
        assert!(!is_suppressed(&root.join("other.txt")));
    }
}
