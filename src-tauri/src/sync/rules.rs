use crate::db::nas_cfg_folder;
use crate::sync::filter::{decode_cats, decode_exts, decode_list, extensions_for_kind};
use crate::sync::model::{boolean, kind};
use std::collections::HashSet;

/// 旧目录表里的 include/exclude 字段，迁移时转换成有序规则文本。
#[derive(Debug, Default, Clone)]
pub struct LegacyRules {
    pub include_all: i32,
    pub include_cats: Option<String>,
    pub include_exts: Option<String>,
    pub include_docs: Option<String>,
    pub include_dirs: Option<String>,
    pub exclude_cats: Option<String>,
    pub exclude_exts: Option<String>,
    pub exclude_docs: Option<String>,
    pub exclude_dirs: Option<String>,
}

const CATEGORY_ORDER: [i32; 5] = [
    kind::IMAGE,
    kind::AUDIO,
    kind::VIDEO,
    kind::OFFICE,
    kind::ARCHIVE,
];

impl From<&nas_cfg_folder::Model> for LegacyRules {
    fn from(folder: &nas_cfg_folder::Model) -> Self {
        Self {
            include_all: folder.include_all,
            include_cats: folder.include_cats.clone(),
            include_exts: folder.include_exts.clone(),
            include_docs: folder.include_docs.clone(),
            include_dirs: folder.include_dirs.clone(),
            exclude_cats: folder.exclude_cats.clone(),
            exclude_exts: folder.exclude_exts.clone(),
            exclude_docs: folder.exclude_docs.clone(),
            exclude_dirs: folder.exclude_dirs.clone(),
        }
    }
}

impl LegacyRules {
    /// 是否还有旧字段需要清空。include_all 为“仅包含指定类型”时也需要转换。
    pub fn has_any_value(&self) -> bool {
        self.include_all != boolean::YES
            || [
                &self.include_cats,
                &self.include_exts,
                &self.include_docs,
                &self.include_dirs,
                &self.exclude_cats,
                &self.exclude_exts,
                &self.exclude_docs,
                &self.exclude_dirs,
            ]
            .iter()
            .any(|value| value.as_deref().is_some_and(|text| !text.trim().is_empty()))
    }

    /// 把旧字段按原有语义展开为规则文本。
    ///
    /// 旧 include_all 为否时是白名单：先忽略全部文件、放回全部目录，再逐项放行；
    /// 旧 exclude 项最后写入，保持旧的“排除优先于包含”语义。
    pub fn to_text(&self) -> String {
        let mut lines = Vec::new();
        let mut seen = HashSet::new();
        let mut push = |line: String| {
            if seen.insert(line.clone()) {
                lines.push(line);
            }
        };

        let include_cats = decode_cats(self.include_cats.as_deref());
        let exclude_cats = decode_cats(self.exclude_cats.as_deref());
        if self.include_all != boolean::YES {
            push("*".to_string());
            // `!**/` 放回目录，否则父目录被 `*` 排除后，子项无法被 `!` 救回。
            push("!**/".to_string());

            for ext in decode_exts(self.include_exts.as_deref()) {
                push(format!("!{}", ext_pattern(&ext)));
            }
            for cat in CATEGORY_ORDER {
                if include_cats.contains(&cat) {
                    for ext in extensions_for_kind(cat) {
                        push(format!("!*.{ext}"));
                    }
                }
            }
            for name in decode_list(self.include_docs.as_deref()) {
                push(format!("!{}", escape_literal(&name)));
            }
            for dir in decode_list(self.include_dirs.as_deref()) {
                push(format!("!**/{}/**", escape_literal(&dir)));
            }
        }

        for ext in decode_exts(self.exclude_exts.as_deref()) {
            push(ext_pattern(&ext));
        }
        for cat in CATEGORY_ORDER {
            if exclude_cats.contains(&cat) {
                for ext in extensions_for_kind(cat) {
                    push(format!("*.{ext}"));
                }
            }
        }
        for name in decode_list(self.exclude_docs.as_deref()) {
            push(escape_literal(&name));
        }
        for dir in decode_list(self.exclude_dirs.as_deref()) {
            push(format!("**/{}/", escape_literal(&dir)));
        }

        lines.join("\n")
    }
}

/// 旧扩展名保存时可能带点，统一按文件名后缀匹配。
fn ext_pattern(raw: &str) -> String {
    let ext = raw.trim().trim_start_matches('.');
    format!("*.{}", escape_literal(ext))
}

/// 旧字段里的 `!` / `#` / `[]` / `\` 都是字面量，转义后再交给新规则引擎。
fn escape_literal(raw: &str) -> String {
    let mut out = String::new();
    for ch in raw.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '[' | ']' => {
                out.push('\\');
                out.push(ch);
            }
            '!' | '#' if out.is_empty() => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// 一条有序过滤规则。`!` 取反，结尾 `/` 只匹配目录。
#[derive(Debug, Clone)]
struct Rule {
    negated: bool,
    dir_only: bool,
    anchored: bool,
    pattern: String,
}

/// 按行解析后的规则集；匹配时后出现的规则覆盖先出现的规则。
#[derive(Debug, Clone, Default)]
pub struct RuleSet {
    rules: Vec<Rule>,
}

impl RuleSet {
    /// 解析多行规则文本。非法转义直接报错，避免静默丢规则。
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut rules = Vec::new();
        for (index, raw) in text.lines().enumerate() {
            let line = raw.trim_end();
            if line.is_empty() || (line.starts_with('#') && !line.starts_with("\\#")) {
                continue;
            }
            let Some(rule) = parse_line(line)? else {
                continue;
            };
            rules.push(rule);
            let _ = index;
        }
        Ok(Self { rules })
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// 判断相对路径是否被规则忽略。`relative_path` 使用 `/` 分隔，不含 `nas:/`。
    pub fn is_ignored(&self, relative_path: &str, is_dir: bool) -> bool {
        let path = normalize_path(relative_path);
        if path.is_empty() {
            return false;
        }
        let mut ignored = false;
        let mut dir_ignored = false;
        // 父目录被排除后，子项不能被 ! 救回；除非后续规则明确放回了该父目录。
        let mut parent_locked = false;
        let segments: Vec<&str> = path.split('/').collect();

        for rule in &self.rules {
            if !parent_locked && !(rule.dir_only && !is_dir) && rule_matches(rule, &path) {
                ignored = !rule.negated;
            }
            for end in 1..segments.len() {
                let ancestor = segments[..end].join("/");
                if rule_matches(rule, &ancestor) {
                    dir_ignored = !rule.negated;
                    parent_locked = !rule.negated;
                }
            }
        }
        dir_ignored || ignored
    }
}

fn parse_line(line: &str) -> Result<Option<Rule>, String> {
    if line.ends_with('\\') {
        return Err("规则不能以反斜杠结尾".to_string());
    }
    let mut chars = line.chars().peekable();
    let first = chars.peek().copied().unwrap_or('\0');
    let negated = if first == '!' && !line.starts_with("\\!") {
        chars.next();
        true
    } else {
        false
    };
    let rest: String = chars.collect();
    if rest.is_empty() || rest.starts_with('#') {
        return Ok(None);
    }

    let mut dir_only = false;
    let mut anchored = false;
    let mut pattern = rest;
    if pattern.ends_with('/') && !pattern.ends_with("\\/") {
        dir_only = true;
        pattern.pop();
    }
    if pattern.starts_with('/') {
        anchored = true;
        pattern.remove(0);
    }
    if pattern.is_empty() || (dir_only && pattern == "?") {
        return Ok(None);
    }

    Ok(Some(Rule {
        negated,
        dir_only,
        anchored,
        pattern,
    }))
}

fn normalize_path(path: &str) -> String {
    path.replace('\\', "/")
        .trim_start_matches("nas:/")
        .trim_matches('/')
        .to_ascii_lowercase()
}

fn rule_matches(rule: &Rule, path: &str) -> bool {
    let pattern = rule.pattern.to_ascii_lowercase();
    let has_slash = pattern.contains('/');
    if !rule.anchored && !has_slash {
        let name = path.rsplit('/').next().unwrap_or(path);
        return glob_match_chars(&pattern.chars().collect::<Vec<_>>(), &name.chars().collect::<Vec<_>>());
    }
    glob_match_chars(&pattern.chars().collect::<Vec<_>>(), &path.chars().collect::<Vec<_>>())
}

/// 支持 `*` 不跨 `/`、`**` 跨目录、`?` 与字符类的完整路径匹配。
fn glob_match_chars(pattern: &[char], text: &[char]) -> bool {
    fn rec(p: usize, t: usize, pattern: &[char], text: &[char]) -> bool {
        if p == pattern.len() {
            return t == text.len();
        }
        match pattern[p] {
            '\\' => {
                if p + 1 >= pattern.len() {
                    return false;
                }
                t < text.len() && text[t] == pattern[p + 1] && rec(p + 2, t + 1, pattern, text)
            }
            '*' if p + 1 < pattern.len() && pattern[p + 1] == '*' => {
                let after = p + 2;
                if after < pattern.len() && pattern[after] == '/' {
                    // `/**/` 匹配零层或多层目录。
                    if rec(after + 1, t, pattern, text) {
                        return true;
                    }
                    let mut cursor = t;
                    while cursor < text.len() {
                        if text[cursor] == '/' && rec(after + 1, cursor + 1, pattern, text) {
                            return true;
                        }
                        cursor += 1;
                    }
                    false
                } else {
                    // 尾部或孤立 `**` 匹配任意字符，包括 `/`。
                    (t..=text.len()).any(|cursor| rec(after, cursor, pattern, text))
                }
            }
            '*' => {
                if t < text.len() && text[t] != '/' {
                    rec(p + 1, t + 1, pattern, text) || rec(p, t + 1, pattern, text)
                } else {
                    rec(p + 1, t, pattern, text)
                }
            }
            '?' => t < text.len() && text[t] != '/' && rec(p + 1, t + 1, pattern, text),
            '[' => {
                if t >= text.len() || text[t] == '/' {
                    return false;
                }
                let Some(end) = (p + 1..pattern.len()).find(|&i| pattern[i] == ']') else {
                    return false;
                };
                let class = &pattern[p + 1..end];
                let (negated, class) = match class.first() {
                    Some('!') | Some('^') => (true, &class[1..]),
                    _ => (false, class),
                };
                let mut hit = false;
                let mut i = 0;
                while i < class.len() {
                    if i + 2 < class.len() && class[i + 1] == '-' {
                        hit |= text[t] >= class[i] && text[t] <= class[i + 2];
                        i += 3;
                    } else {
                        hit |= text[t] == class[i];
                        i += 1;
                    }
                }
                (hit != negated) && rec(end + 1, t + 1, pattern, text)
            }
            ch => t < text.len() && text[t] == ch && rec(p + 1, t + 1, pattern, text),
        }
    }
    rec(0, 0, pattern, text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ignored(text: &str, path: &str, is_dir: bool) -> bool {
        RuleSet::parse(text).unwrap().is_ignored(path, is_dir)
    }

    #[test]
    fn parses_basic_rules() {
        let set = RuleSet::parse("# 注释\n\n*.tmp\n!keep.tmp\nbuild/\n").unwrap();
        assert!(!set.is_empty());
        assert!(set.is_ignored("a/b.tmp", false));
        assert!(!set.is_ignored("a/keep.tmp", false));
        assert!(set.is_ignored("a/build", true));
        assert!(!set.is_ignored("a/build", false));
        // 目录被排除后，其后代文件也退出候选集。
        assert!(set.is_ignored("a/build/x.txt", false));
    }

    #[test]
    fn supports_anchored_and_double_star() {
        assert!(ignored("/build/", "build", true));
        assert!(!ignored("/build/", "a/build", true));
        assert!(ignored("a/**/tmp.txt", "a/tmp.txt", false));
        assert!(ignored("a/**/tmp.txt", "a/x/y/tmp.txt", false));
        assert!(!ignored("a/**/tmp.txt", "b/x/tmp.txt", false));
        assert!(ignored("a/**", "a/x/y.txt", false));
    }

    #[test]
    fn supports_char_class_and_escape() {
        assert!(ignored("doc-[0-9].md", "doc-1.md", false));
        assert!(!ignored("doc-[0-9].md", "doc-a.md", false));
        assert!(ignored("\\!important.txt", "!important.txt", false));
        assert!(ignored("\\#hash.txt", "#hash.txt", false));
    }

    #[test]
    fn last_match_wins() {
        let text = "*.log\n!keep.log\n*.log";
        assert!(ignored(text, "keep.log", false));
    }

    #[test]
    fn parent_exclusion_cannot_be_rescued_by_child_rule() {
        assert!(ignored("build/\n!build/keep.txt", "build/keep.txt", false));
        assert!(!ignored("build/\n!build/\n!build/keep.txt", "build/keep.txt", false));
    }

    #[test]
    fn migrates_json_excludes() {
        let legacy = LegacyRules {
            include_all: boolean::YES,
            exclude_exts: Some(r#"[" .tmp",".log"]"#.to_string()),
            exclude_docs: Some(r#"["thumbs.db","*.part"]"#.to_string()),
            exclude_dirs: Some(r#"["build","a/cache"]"#.to_string()),
            ..Default::default()
        };
        let text = legacy.to_text();
        assert_eq!(
            text,
            "*.tmp\n*.log\nthumbs.db\n*.part\n**/build/\n**/a/cache/"
        );
        let set = RuleSet::parse(&text).unwrap();
        assert!(set.is_ignored("x/a.tmp", false));
        assert!(set.is_ignored("x/build/y.txt", false));
        assert!(set.is_ignored("x/a/cache/z.txt", false));
        assert!(!set.is_ignored("x/a.txt", false));
    }

    #[test]
    fn migrates_whitelist_with_exclude_priority() {
        let legacy = LegacyRules {
            include_all: boolean::NO,
            include_exts: Some(r#"[".jpg"]"#.to_string()),
            include_docs: Some("readme-?.md".to_string()),
            include_dirs: Some("docs".to_string()),
            exclude_exts: Some(r#"["tmp"]"#.to_string()),
            ..Default::default()
        };
        let text = legacy.to_text();
        assert_eq!(
            text,
            "*\n!**/\n!*.jpg\n!readme-?.md\n!**/docs/**\n*.tmp"
        );
        let set = RuleSet::parse(&text).unwrap();
        assert!(!set.is_ignored("a/photo.jpg", false));
        assert!(set.is_ignored("a/note.txt", false));
        assert!(!set.is_ignored("docs/guide.txt", false));
        assert!(!set.is_ignored("x/docs/y/guide.txt", false));
        // 旧排除项写在最后，与旧逻辑一样压过包含项。
        assert!(set.is_ignored("a/photo.tmp", false));
        // 目录本身仍可进入，才能继续扫描其中的放行文件。
        assert!(!set.is_ignored("a", true));
    }

    #[test]
    fn migrates_categories_and_escapes_literal_patterns() {
        let legacy = LegacyRules {
            include_all: boolean::YES,
            exclude_cats: Some("[41]".to_string()),
            exclude_docs: Some("!important.txt".to_string()),
            exclude_dirs: Some("[abc]".to_string()),
            ..Default::default()
        };
        let text = legacy.to_text();
        assert!(text.contains("*.jpg"));
        assert!(text.contains("\\!important.txt"));
        assert!(text.contains("**/\\[abc\\]/"));
        let set = RuleSet::parse(&text).unwrap();
        assert!(set.is_ignored("a/photo.jpg", false));
        assert!(set.is_ignored("x/!important.txt", false));
        assert!(set.is_ignored("x/[abc]/y.txt", false));
        assert!(!set.is_ignored("x/a/y.txt", false));
    }
}
