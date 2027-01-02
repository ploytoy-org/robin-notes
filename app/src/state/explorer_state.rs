//! 跨端共享工作区文件浏览器状态：
//! 同时服务桌面端文件树（含多选移动与剪贴板）和移动端逐层页面栈 / Tree 双模浏览。

use crate::i18n::{Locale, t};
use crate::state::date_utils::{DateGroupDirection, compare_optional_timestamps};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap};
use std::time::{SystemTime, UNIX_EPOCH};

/// 文件条目类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Directory,
    Markdown,
    Image,
    Other,
}

impl EntryKind {
    pub fn from_name(name: &str, is_dir: bool) -> Self {
        if is_dir {
            return Self::Directory;
        }
        let lower = name.to_ascii_lowercase();
        if lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".txt") {
            Self::Markdown
        } else if lower.ends_with(".png")
            || lower.ends_with(".jpg")
            || lower.ends_with(".jpeg")
            || lower.ends_with(".webp")
            || lower.ends_with(".gif")
            || lower.ends_with(".svg")
        {
            Self::Image
        } else {
            Self::Other
        }
    }

    pub const fn is_dir(self) -> bool {
        matches!(self, Self::Directory)
    }

    pub const fn icon_glyph(self) -> &'static str {
        match self {
            Self::Directory => "📁",
            Self::Markdown => "📄",
            Self::Image => "🖼",
            Self::Other => "📎",
        }
    }
}

/// 单个文件或目录条目。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplorerEntry {
    /// 相对工作区根目录的路径（不含前导 `/`），如 `"assets/icon.png"`、`"README.md"`。
    pub path: String,
    pub name: String,
    /// 父目录相对路径，根目录为 `""`。
    pub parent: String,
    pub kind: EntryKind,
    pub size_bytes: u64,
    #[serde(default)]
    pub created_at: Option<u64>,
    pub modified_at: Option<u64>,
    /// 文本缓存（内存工作区或加载后同步缓存）。
    pub content: Option<String>,
}

/// 文件列表排序方式（完整对标旧版 `lonanote_rn`：修改时间 / 创建时间 / 名称）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ExplorerSortMode {
    #[default]
    ModifiedDesc,
    ModifiedAsc,
    CreatedDesc,
    CreatedAsc,
    NameAsc,
    NameDesc,
}

impl ExplorerSortMode {
    pub const ALL: [Self; 6] = [
        Self::ModifiedDesc,
        Self::ModifiedAsc,
        Self::CreatedDesc,
        Self::CreatedAsc,
        Self::NameAsc,
        Self::NameDesc,
    ];

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::ModifiedDesc => t(locale, "最近修改（默认）", "Last Modified (Default)"),
            Self::ModifiedAsc => t(locale, "最早修改", "Oldest Modified"),
            Self::CreatedDesc => t(locale, "最近创建", "Recently Created"),
            Self::CreatedAsc => t(locale, "最早创建", "Oldest Created"),
            Self::NameAsc => t(locale, "名称：A–Z", "Name: A–Z"),
            Self::NameDesc => t(locale, "名称：Z–A", "Name: Z–A"),
        }
    }

    /// 返回当前排序方式用于展示和日期分组的时间戳字段。
    pub fn entry_timestamp(self, entry: &ExplorerEntry) -> Option<u64> {
        match self {
            Self::CreatedDesc | Self::CreatedAsc => entry.created_at,
            Self::ModifiedDesc | Self::ModifiedAsc | Self::NameAsc | Self::NameDesc => {
                entry.modified_at
            }
        }
    }

    /// 返回按日期分组时的组间排序方向（名称排序时默认新日期在前）。
    pub fn date_group_direction(self) -> DateGroupDirection {
        match self {
            Self::ModifiedAsc | Self::CreatedAsc => DateGroupDirection::Ascending,
            Self::ModifiedDesc | Self::CreatedDesc | Self::NameAsc | Self::NameDesc => {
                DateGroupDirection::Descending
            }
        }
    }

    /// 是否为按名称排序。
    pub const fn is_name_sort(self) -> bool {
        matches!(self, Self::NameAsc | Self::NameDesc)
    }

    /// 名称排序时自动禁用日期分组，切回时间排序后恢复用户分组偏好。
    pub const fn effective_grouped(self, requested_grouped: bool) -> bool {
        requested_grouped && !self.is_name_sort()
    }
}

/// 树形展开投影中的单行。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleTreeRow {
    pub entry: ExplorerEntry,
    pub depth: usize,
    pub expanded: bool,
}

/// 文件剪贴板操作模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipboardMode {
    Copy,
    Cut,
}

/// 跨工作区/同工作区文件剪贴板。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileClipboard {
    pub workspace_id: String,
    pub paths: Vec<String>,
    pub mode: ClipboardMode,
}

/// 单个工作区的文件集合与展开状态。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceFileTree {
    pub entries: HashMap<String, ExplorerEntry>,
    pub expanded: BTreeSet<String>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 规范化相对路径片段并拼装父子路径。
pub fn join_rel_path(parent: &str, name: &str) -> String {
    let parent = parent.trim_matches('/');
    let name = name.trim_matches('/');
    if parent.is_empty() {
        name.to_string()
    } else if name.is_empty() {
        parent.to_string()
    } else {
        format!("{parent}/{name}")
    }
}

/// 提取相对路径的父目录（根目录返回 `""`）。
pub fn parent_rel_path(path: &str) -> String {
    let trimmed = path.trim_matches('/');
    match trimmed.rsplit_once('/') {
        Some((parent, _)) => parent.to_string(),
        None => String::new(),
    }
}

/// 提取相对路径末段文件名。
pub fn entry_file_name(path: &str) -> String {
    let trimmed = path.trim_matches('/');
    match trimmed.rsplit_once('/') {
        Some((_, name)) => name.to_string(),
        None => trimmed.to_string(),
    }
}

/// 面向移动端列表与名称排序的展示标题：隐藏非目录 Markdown 文件的 `.md` / `.markdown` 扩展名。
pub fn display_entry_name(name: &str, is_dir: bool) -> &str {
    if is_dir {
        return name;
    }
    if let Some((stem, ext)) = name.rsplit_once('.')
        && !stem.is_empty()
        && (ext.eq_ignore_ascii_case("md") || ext.eq_ignore_ascii_case("markdown"))
    {
        return stem;
    }
    name
}

fn name_category(name: &str) -> u8 {
    match name.chars().next() {
        Some(ch) if ch.is_numeric() => 1,
        Some(ch) if ch.is_ascii_alphabetic() => 3,
        Some(ch) if ch.is_alphabetic() => 2,
        _ => 0,
    }
}

fn compare_natural_lower(left: &str, right: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let mut l_chars = left.chars().peekable();
    let mut r_chars = right.chars().peekable();

    loop {
        match (l_chars.peek().copied(), r_chars.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(lc), Some(rc)) if lc.is_ascii_digit() && rc.is_ascii_digit() => {
                let mut l_digits = String::new();
                while let Some(&c) = l_chars.peek() {
                    if c.is_ascii_digit() {
                        l_digits.push(c);
                        l_chars.next();
                    } else {
                        break;
                    }
                }
                let mut r_digits = String::new();
                while let Some(&c) = r_chars.peek() {
                    if c.is_ascii_digit() {
                        r_digits.push(c);
                        r_chars.next();
                    } else {
                        break;
                    }
                }
                let l_trim = l_digits.trim_start_matches('0');
                let r_trim = r_digits.trim_start_matches('0');
                let ord = l_trim
                    .len()
                    .cmp(&r_trim.len())
                    .then_with(|| l_trim.cmp(r_trim))
                    .then_with(|| l_digits.len().cmp(&r_digits.len()));
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            (Some(lc), Some(rc)) => {
                l_chars.next();
                r_chars.next();
                if lc != rc {
                    return lc.cmp(&rc);
                }
            }
        }
    }
}

/// 比较面向用户显示的名称（对齐 `lonanote_rn/name_sort_utils.ts`）。
///
/// - 分类优先级固定：符号 < 数字 < 中文及其他非 Latin 字母 < Latin（倒序仅反转分类内部顺序）；
/// - 当一个名称是另一个名称的完整前缀时，正序优先较短名称；
/// - 连续数字按自然数值大小比较（如 `未命名笔记 2` < `未命名笔记 10`）。
pub fn compare_display_names(left: &str, right: &str, descending: bool) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let group_ord = name_category(left).cmp(&name_category(right));
    if group_ord != Ordering::Equal {
        return group_ord;
    }

    let left_lower = left.to_lowercase();
    let right_lower = right.to_lowercase();
    let base_ord = if left_lower != right_lower && right_lower.starts_with(&left_lower) {
        Ordering::Less
    } else if left_lower != right_lower && left_lower.starts_with(&right_lower) {
        Ordering::Greater
    } else {
        compare_natural_lower(&left_lower, &right_lower).then_with(|| left.cmp(right))
    };

    if descending {
        base_ord.reverse()
    } else {
        base_ord
    }
}

/// 校验新建/重命名文件名。
pub fn validate_entry_name(raw: &str, locale: Locale) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "." || trimmed == ".." {
        return Err(t(
            locale,
            "名称不能为空或保留路径",
            "Name cannot be empty or reserved",
        )
        .to_string());
    }
    const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if trimmed
        .chars()
        .any(|c| c.is_control() || FORBIDDEN.contains(&c))
    {
        return Err(t(
            locale,
            "名称包含非法字符",
            "Name contains invalid characters",
        )
        .to_string());
    }
    Ok(trimmed.to_string())
}

/// 检查 `target_dir` 是否等于 `source` 或位于 `source` 子树内部（防循环移动/复制）。
pub fn is_same_or_descendant(source: &str, target_dir: &str) -> bool {
    let src = source.trim_matches('/');
    let dst = target_dir.trim_matches('/');
    if src.is_empty() {
        return true;
    }
    dst == src || dst.starts_with(&format!("{src}/"))
}

fn sort_entries(items: &mut [ExplorerEntry], sort: ExplorerSortMode, folders_first: bool) {
    items.sort_by(|a, b| {
        let folder_ord = if folders_first {
            b.kind.is_dir().cmp(&a.kind.is_dir())
        } else {
            std::cmp::Ordering::Equal
        };
        let left_name = display_entry_name(&a.name, a.kind.is_dir());
        let right_name = display_entry_name(&b.name, b.kind.is_dir());
        let mode_ord = match sort {
            ExplorerSortMode::NameAsc => compare_display_names(left_name, right_name, false),
            ExplorerSortMode::NameDesc => compare_display_names(left_name, right_name, true),
            ExplorerSortMode::ModifiedDesc => {
                compare_optional_timestamps(a.modified_at, b.modified_at, true)
            }
            ExplorerSortMode::ModifiedAsc => {
                compare_optional_timestamps(a.modified_at, b.modified_at, false)
            }
            ExplorerSortMode::CreatedDesc => {
                compare_optional_timestamps(a.created_at, b.created_at, true)
            }
            ExplorerSortMode::CreatedAsc => {
                compare_optional_timestamps(a.created_at, b.created_at, false)
            }
        };
        folder_ord
            .then(mode_ord)
            .then_with(|| compare_display_names(left_name, right_name, false))
            .then_with(|| a.path.cmp(&b.path))
    });
}

impl WorkspaceFileTree {
    /// 生成内置示例文件树（用于无磁盘测试或初始化空内存工作区）。
    pub fn seed_demo(workspace_name: &str, locale: Locale) -> Self {
        let mut tree = Self::default();
        let ts = now_ms();
        let readme = if locale.is_zh() {
            format!(
                "# {workspace_name} · 知更笔记\n\n一只守在本地数字花园里的知更鸟——纯 Markdown 本地优先存储。\n\n## 核心特性\n\n- 纯文件系统存储，天然兼容 Git 与 NAS。\n- 全 Rust 跨平台原生架构（NSH 0.12 + nsh-components）。\n- 桌面端 VS Code 式工作台、四向分屏与毫秒级多窗口。\n\n## 快速开始\n\n点击左侧文件树或移动端右下角执笔按钮即可创建新笔记。\n"
            )
        } else {
            format!(
                "# {workspace_name} · Robin Notes\n\nA local-first Markdown notebook built entirely in Rust.\n\n## Highlights\n\n- Plain filesystem storage, compatible with Git and NAS.\n- Cross-platform native UI via NSH 0.12 + nsh-components.\n- Multi-window workbench, four-way split tabs, and mobile glass TabBar.\n\n## Getting Started\n\nCreate a new note from the file tree or mobile FAB.\n"
            )
        };
        let notes_doc = if locale.is_zh() {
            "# 知更花园随笔\n\n## 今日想法\n\n重构到全 Rust 之后，桌面多窗口终于零冷启动延迟了。\n\n## 待办清单\n\n- [x] 完成阶段 1~3 基础与工作区管理\n- [x] 完成阶段 4~5 文件树、搜索替换与分屏外壳\n"
        } else {
            "# Digital Garden Notes\n\n## Ideas\n\nZero-latency multi-window workbench powered by Rust.\n\n## Checklist\n\n- [x] Phases 1-3 foundation & workspaces\n- [x] Phases 4-5 explorer, search, splits & mobile shell\n"
        };

        tree.insert_entry(ExplorerEntry {
            path: "assets".into(),
            name: "assets".into(),
            parent: String::new(),
            kind: EntryKind::Directory,
            size_bytes: 0,
            created_at: Some(ts),
            modified_at: Some(ts),
            content: None,
        });
        tree.insert_entry(ExplorerEntry {
            path: "assets/icon.png".into(),
            name: "icon.png".into(),
            parent: "assets".into(),
            kind: EntryKind::Image,
            size_bytes: 16_384,
            created_at: Some(ts),
            modified_at: Some(ts),
            content: None,
        });
        tree.insert_entry(ExplorerEntry {
            path: "docs".into(),
            name: "docs".into(),
            parent: String::new(),
            kind: EntryKind::Directory,
            size_bytes: 0,
            created_at: Some(ts.saturating_sub(3_600_000)),
            modified_at: Some(ts.saturating_sub(3_600_000)),
            content: None,
        });
        tree.insert_entry(ExplorerEntry {
            path: "docs/架构手稿.md".into(),
            name: "架构手稿.md".into(),
            parent: "docs".into(),
            kind: EntryKind::Markdown,
            size_bytes: 256,
            created_at: Some(ts.saturating_sub(3_600_000)),
            modified_at: Some(ts.saturating_sub(3_600_000)),
            content: Some("# 架构手稿\n\n## 模块边界\n\n- state 共享状态层\n- features 同构业务内容\n- shells 物理隔离双端外壳\n".into()),
        });
        tree.insert_entry(ExplorerEntry {
            path: "README.md".into(),
            name: "README.md".into(),
            parent: String::new(),
            kind: EntryKind::Markdown,
            size_bytes: readme.len() as u64,
            created_at: Some(ts),
            modified_at: Some(ts),
            content: Some(readme),
        });
        tree.insert_entry(ExplorerEntry {
            path: "知更花园随笔.md".into(),
            name: "知更花园随笔.md".into(),
            parent: String::new(),
            kind: EntryKind::Markdown,
            size_bytes: notes_doc.len() as u64,
            created_at: Some(ts.saturating_sub(600_000)),
            modified_at: Some(ts.saturating_sub(600_000)),
            content: Some(notes_doc.into()),
        });
        tree
    }

    pub fn insert_entry(&mut self, entry: ExplorerEntry) {
        self.entries.insert(entry.path.clone(), entry);
    }

    /// 查询某目录下的直接子项（用于移动端逐层浏览与树形递归投影）。
    pub fn children_of(
        &self,
        parent: &str,
        sort: ExplorerSortMode,
        folders_first: bool,
    ) -> Vec<ExplorerEntry> {
        let parent_norm = parent.trim_matches('/');
        let mut items: Vec<ExplorerEntry> = self
            .entries
            .values()
            .filter(|e| e.parent == parent_norm)
            .cloned()
            .collect();
        sort_entries(&mut items, sort, folders_first);
        items
    }

    /// 投影当前展开状态下的可见树形扁平行列表（桌面端文件树与移动端 Tree 共用）。
    pub fn visible_tree_rows(
        &self,
        sort: ExplorerSortMode,
        folders_first: bool,
    ) -> Vec<VisibleTreeRow> {
        fn walk(
            tree: &WorkspaceFileTree,
            parent: &str,
            depth: usize,
            sort: ExplorerSortMode,
            folders_first: bool,
            out: &mut Vec<VisibleTreeRow>,
        ) {
            for entry in tree.children_of(parent, sort, folders_first) {
                let expanded = entry.kind.is_dir() && tree.expanded.contains(&entry.path);
                let path = entry.path.clone();
                let is_dir = entry.kind.is_dir();
                out.push(VisibleTreeRow {
                    entry,
                    depth,
                    expanded,
                });
                if is_dir && expanded {
                    walk(tree, &path, depth + 1, sort, folders_first, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(self, "", 0, sort, folders_first, &mut out);
        out
    }

    pub fn toggle_expand(&mut self, dir_path: &str) {
        if !self.expanded.remove(dir_path) {
            self.expanded.insert(dir_path.to_string());
        }
    }

    pub fn collapse_all(&mut self) {
        self.expanded.clear();
    }

    /// 展开所有通往指定路径的祖先目录（用于「在资源管理器中显示」）。
    pub fn reveal_ancestors(&mut self, path: &str) {
        let mut cur = parent_rel_path(path);
        while !cur.is_empty() {
            self.expanded.insert(cur.clone());
            cur = parent_rel_path(&cur);
        }
    }

    /// 列出所有目录（用于「移动到 / 复制到」目标选择器，包含根目录 `""`）。
    pub fn all_directories(&self) -> Vec<String> {
        let mut dirs: Vec<String> = self
            .entries
            .values()
            .filter(|e| e.kind.is_dir())
            .map(|e| e.path.clone())
            .collect();
        dirs.sort();
        dirs.insert(0, String::new());
        dirs
    }

    /// 生成新建笔记/文件夹的默认无冲突名称（对齐 `lonanote_rn`：`未命名笔记.md`、`未命名笔记 2.md`…）。
    pub fn default_new_entry_name(&self, parent: &str, is_folder: bool, locale: Locale) -> String {
        let parent_norm = parent.trim_matches('/');
        let existing: std::collections::HashSet<String> = self
            .entries
            .values()
            .filter(|e| e.parent == parent_norm)
            .map(|e| e.name.to_lowercase())
            .collect();
        let (base, ext) = if is_folder {
            (t(locale, "新建文件夹", "New Folder"), "")
        } else {
            (t(locale, "未命名笔记", "Untitled Note"), ".md")
        };
        let first = format!("{base}{ext}");
        if !existing.contains(&first.to_lowercase()) {
            return first;
        }
        for seq in 2..10000 {
            let candidate = format!("{base} {seq}{ext}");
            if !existing.contains(&candidate.to_lowercase()) {
                return candidate;
            }
        }
        format!("{base} copy{ext}")
    }

    /// 生成不冲突的唯一文件名（用于创建副本或避免同名覆盖）。
    pub fn unique_name_in(&self, parent: &str, desired_name: &str) -> String {
        let candidate = join_rel_path(parent, desired_name);
        if !self.entries.contains_key(&candidate) {
            return desired_name.to_string();
        }
        let (stem, ext) = match desired_name.rsplit_once('.') {
            Some((s, e)) if !s.is_empty() => (s, Some(e)),
            _ => (desired_name, None),
        };
        for i in 1..1000 {
            let next_name = match ext {
                Some(e) => format!("{stem}_副本{i}.{e}"),
                None => format!("{stem}_副本{i}"),
            };
            if !self
                .entries
                .contains_key(&join_rel_path(parent, &next_name))
            {
                return next_name;
            }
        }
        format!("{desired_name}_copy")
    }

    /// 创建文件（默认自动补 `.md` 仅当调用方传入带后缀或按输入原样保存）。
    pub fn create_file(
        &mut self,
        parent: &str,
        raw_name: &str,
        initial_content: String,
        locale: Locale,
    ) -> Result<ExplorerEntry, String> {
        let name = validate_entry_name(raw_name, locale)?;
        let path = join_rel_path(parent, &name);
        if self.entries.contains_key(&path) {
            return Err(t(
                locale,
                "同名文件或文件夹已存在",
                "An entry with that name already exists",
            )
            .to_string());
        }
        let ts = now_ms();
        let entry = ExplorerEntry {
            path: path.clone(),
            name: name.clone(),
            parent: parent.trim_matches('/').to_string(),
            kind: EntryKind::from_name(&name, false),
            size_bytes: initial_content.len() as u64,
            created_at: Some(ts),
            modified_at: Some(ts),
            content: Some(initial_content),
        };
        self.entries.insert(path, entry.clone());
        if !parent.is_empty() {
            self.expanded.insert(parent.trim_matches('/').to_string());
        }
        Ok(entry)
    }

    /// 创建文件夹。
    pub fn create_folder(
        &mut self,
        parent: &str,
        raw_name: &str,
        locale: Locale,
    ) -> Result<ExplorerEntry, String> {
        let name = validate_entry_name(raw_name, locale)?;
        let path = join_rel_path(parent, &name);
        if self.entries.contains_key(&path) {
            return Err(t(locale, "同名文件夹已存在", "Folder already exists").to_string());
        }
        let ts = now_ms();
        let entry = ExplorerEntry {
            path: path.clone(),
            name,
            parent: parent.trim_matches('/').to_string(),
            kind: EntryKind::Directory,
            size_bytes: 0,
            created_at: Some(ts),
            modified_at: Some(ts),
            content: None,
        };
        self.entries.insert(path, entry.clone());
        if !parent.is_empty() {
            self.expanded.insert(parent.trim_matches('/').to_string());
        }
        Ok(entry)
    }

    /// 重命名文件或目录（目录会同步更新所有后代路径与展开状态）。
    pub fn rename_entry(
        &mut self,
        old_path: &str,
        raw_new_name: &str,
        locale: Locale,
    ) -> Result<String, String> {
        let new_name = validate_entry_name(raw_new_name, locale)?;
        let old = old_path.trim_matches('/').to_string();
        let Some(existing) = self.entries.get(&old).cloned() else {
            return Err(t(locale, "未找到目标项目", "Target entry not found").to_string());
        };
        let new_path = join_rel_path(&existing.parent, &new_name);
        if new_path == old {
            return Ok(old);
        }
        if self.entries.contains_key(&new_path) {
            return Err(t(locale, "目标名称已存在", "Target name already exists").to_string());
        }
        self.relocate_subtree(&old, &new_path, false)?;
        Ok(new_path)
    }

    /// 创建副本。
    pub fn duplicate_entry(&mut self, source_path: &str, locale: Locale) -> Result<String, String> {
        let src = source_path.trim_matches('/').to_string();
        let Some(entry) = self.entries.get(&src).cloned() else {
            return Err(t(locale, "未找到源文件", "Source entry not found").to_string());
        };
        let new_name = self.unique_name_in(&entry.parent, &entry.name);
        let target_path = join_rel_path(&entry.parent, &new_name);
        self.relocate_subtree(&src, &target_path, true)?;
        Ok(target_path)
    }

    /// 移动或复制一个或多个条目到目标目录 `target_dir`（严格防目录嵌套至自身或子目录）。
    pub fn transfer_entries(
        &mut self,
        sources: &[String],
        target_dir: &str,
        copy: bool,
        locale: Locale,
    ) -> Result<Vec<(String, String)>, String> {
        let target_norm = target_dir.trim_matches('/');
        if !target_norm.is_empty()
            && !self
                .entries
                .get(target_norm)
                .is_some_and(|e| e.kind.is_dir())
        {
            return Err(t(locale, "目标目录不存在", "Target folder does not exist").to_string());
        }

        // 先做全量校验，避免部分修改导致状态不一致。
        for src in sources {
            let src_norm = src.trim_matches('/');
            let Some(entry) = self.entries.get(src_norm) else {
                return Err(t(locale, "源项目不存在", "Source entry does not exist").to_string());
            };
            if entry.kind.is_dir() && is_same_or_descendant(src_norm, target_norm) {
                return Err(t(
                    locale,
                    "不能将文件夹移动或复制到其自身或子文件夹内",
                    "Cannot move or copy a folder into itself or its subfolder",
                )
                .to_string());
            }
        }

        let mut moved = Vec::new();
        for src in sources {
            let src_norm = src.trim_matches('/');
            let Some(entry) = self.entries.get(src_norm).cloned() else {
                continue;
            };
            if !copy && entry.parent == target_norm {
                continue;
            }
            let target_name = if copy {
                self.unique_name_in(target_norm, &entry.name)
            } else {
                let direct = join_rel_path(target_norm, &entry.name);
                if self.entries.contains_key(&direct) {
                    self.unique_name_in(target_norm, &entry.name)
                } else {
                    entry.name.clone()
                }
            };
            let dst = join_rel_path(target_norm, &target_name);
            self.relocate_subtree(src_norm, &dst, copy)?;
            moved.push((src_norm.to_string(), dst));
        }

        if !target_norm.is_empty() {
            self.expanded.insert(target_norm.to_string());
        }
        Ok(moved)
    }

    fn relocate_subtree(
        &mut self,
        old_prefix: &str,
        new_prefix: &str,
        copy: bool,
    ) -> Result<(), String> {
        let prefix_slash = format!("{old_prefix}/");
        let affected_keys: Vec<String> = self
            .entries
            .keys()
            .filter(|k| k.as_str() == old_prefix || k.starts_with(&prefix_slash))
            .cloned()
            .collect();

        let mut additions = Vec::new();
        for key in &affected_keys {
            if let Some(entry) = self.entries.get(key) {
                let new_path = if key == old_prefix {
                    new_prefix.to_string()
                } else {
                    let suffix = key.trim_start_matches(&prefix_slash);
                    format!("{new_prefix}/{suffix}")
                };
                let new_name = entry_file_name(&new_path);
                let new_parent = parent_rel_path(&new_path);
                let ts = now_ms();
                additions.push(ExplorerEntry {
                    path: new_path,
                    name: new_name.clone(),
                    parent: new_parent,
                    kind: EntryKind::from_name(&new_name, entry.kind.is_dir()),
                    size_bytes: entry.size_bytes,
                    created_at: if copy { Some(ts) } else { entry.created_at },
                    modified_at: Some(ts),
                    content: entry.content.clone(),
                });
            }
        }

        if !copy {
            for key in &affected_keys {
                self.entries.remove(key);
                self.expanded.remove(key);
            }
        }
        for item in additions {
            self.entries.insert(item.path.clone(), item);
        }
        Ok(())
    }

    /// 删除一个或多个条目（目录会递归移除后代条目）。
    pub fn remove_entries(&mut self, paths: &[String]) -> Vec<String> {
        let mut removed = Vec::new();
        for p in paths {
            let norm = p.trim_matches('/');
            let prefix = format!("{norm}/");
            let keys: Vec<String> = self
                .entries
                .keys()
                .filter(|k| k.as_str() == norm || k.starts_with(&prefix))
                .cloned()
                .collect();
            for k in keys {
                self.entries.remove(&k);
                self.expanded.remove(&k);
                removed.push(k);
            }
        }
        removed
    }

    /// 更新指定文件的文本缓存（保存或替换后调用）。
    pub fn update_file_content(&mut self, path: &str, text: String) {
        let norm = path.trim_matches('/');
        if let Some(entry) = self.entries.get_mut(norm) {
            entry.size_bytes = text.len() as u64;
            entry.modified_at = Some(now_ms());
            entry.content = Some(text);
        }
    }
}

/// 真实 `robin-notes-core` 磁盘文件操作桥接（当 `core_bridge::is_ready()` 为真时使用）。
#[cfg(not(target_arch = "wasm32"))]
pub mod fs_bridge {
    use super::*;
    use crate::state::workspace_state::core_bridge;
    use robin_notes_core::workspace::{
        StorageEntryKind, WorkspaceId, WorkspaceRelativePath, WriteOptions, workspace_manager,
    };

    fn rt() -> &'static tokio::runtime::Runtime {
        static RT: std::sync::OnceLock<tokio::runtime::Runtime> = std::sync::OnceLock::new();
        RT.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .expect("创建文件桥接运行时失败")
        })
    }

    /// 递归加载工作区真实磁盘目录树。
    pub fn load_workspace_tree(workspace_id: &str) -> Result<WorkspaceFileTree, String> {
        if !core_bridge::is_ready() {
            return Err("core not ready".into());
        }
        let ws_id = WorkspaceId::parse(workspace_id).map_err(|e| e.to_string())?;
        rt().block_on(async move {
            let mut tree = WorkspaceFileTree::default();
            let mut stack = vec![WorkspaceRelativePath::root()];
            while let Some(dir) = stack.pop() {
                let entries = workspace_manager()
                    .list_directory(&ws_id, &dir)
                    .await
                    .map_err(|e| e.to_string())?;
                for item in entries {
                    let rel = item.path.as_str().trim_matches('/').to_string();
                    if rel.is_empty() || rel.starts_with(".robin") || rel.starts_with(".git") {
                        continue;
                    }
                    let is_dir = item.metadata.kind == StorageEntryKind::Directory;
                    let name = entry_file_name(&rel);
                    let parent = parent_rel_path(&rel);
                    let kind = EntryKind::from_name(&name, is_dir);
                    let content = if kind == EntryKind::Markdown {
                        workspace_manager().read_text(&ws_id, &item.path).await.ok()
                    } else {
                        None
                    };
                    tree.insert_entry(ExplorerEntry {
                        path: rel,
                        name,
                        parent,
                        kind,
                        size_bytes: item.metadata.size.unwrap_or(0),
                        created_at: item.metadata.created_at,
                        modified_at: item.metadata.modified_at,
                        content,
                    });
                    if is_dir {
                        stack.push(item.path);
                    }
                }
            }
            Ok(tree)
        })
    }

    pub fn write_text_file(
        workspace_id: &str,
        rel_path: &str,
        content: &str,
    ) -> Result<(), String> {
        if !core_bridge::is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(workspace_id).map_err(|e| e.to_string())?;
        let path = WorkspaceRelativePath::parse(rel_path).map_err(|e| e.to_string())?;
        let text = content.to_string();
        rt().block_on(async move {
            workspace_manager()
                .write_text(&ws_id, &path, &text, WriteOptions::default())
                .await
                .map_err(|e| e.to_string())
        })
    }

    pub fn create_dir(workspace_id: &str, rel_path: &str) -> Result<(), String> {
        if !core_bridge::is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(workspace_id).map_err(|e| e.to_string())?;
        let path = WorkspaceRelativePath::parse(rel_path).map_err(|e| e.to_string())?;
        rt().block_on(async move {
            workspace_manager()
                .create_directory(&ws_id, &path)
                .await
                .map_err(|e| e.to_string())
        })
    }

    pub fn rename_path(workspace_id: &str, from: &str, to: &str) -> Result<(), String> {
        if !core_bridge::is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(workspace_id).map_err(|e| e.to_string())?;
        let from_p = WorkspaceRelativePath::parse(from).map_err(|e| e.to_string())?;
        let to_p = WorkspaceRelativePath::parse(to).map_err(|e| e.to_string())?;
        rt().block_on(async move {
            workspace_manager()
                .rename(&ws_id, &from_p, &to_p)
                .await
                .map_err(|e| e.to_string())
        })
    }

    pub fn remove_path(workspace_id: &str, rel_path: &str, recursive: bool) -> Result<(), String> {
        if !core_bridge::is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(workspace_id).map_err(|e| e.to_string())?;
        let path = WorkspaceRelativePath::parse(rel_path).map_err(|e| e.to_string())?;
        rt().block_on(async move {
            workspace_manager()
                .remove(&ws_id, &path, recursive)
                .await
                .map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_layered_and_expanded_tree_views_with_folders_first() {
        let mut tree = WorkspaceFileTree::seed_demo("我的笔记", Locale::Zh);
        let root_children = tree.children_of("", ExplorerSortMode::NameAsc, true);
        assert!(root_children[0].kind.is_dir());
        assert!(root_children[1].kind.is_dir());

        // 未展开时树投影长度等于根目录子项数
        let collapsed = tree.visible_tree_rows(ExplorerSortMode::NameAsc, true);
        assert_eq!(collapsed.len(), root_children.len());

        // 展开 docs 后可见深度为 1 的子节点
        tree.toggle_expand("docs");
        let expanded = tree.visible_tree_rows(ExplorerSortMode::NameAsc, true);
        assert!(
            expanded
                .iter()
                .any(|r| r.entry.path == "docs/架构手稿.md" && r.depth == 1)
        );
    }

    #[test]
    fn blocks_moving_folder_into_itself_or_descendant() {
        let mut tree = WorkspaceFileTree::seed_demo("我的笔记", Locale::Zh);
        tree.create_folder("docs", "sub", Locale::Zh).unwrap();

        assert!(
            tree.transfer_entries(&["docs".into()], "docs", false, Locale::Zh)
                .is_err()
        );
        assert!(
            tree.transfer_entries(&["docs".into()], "docs/sub", false, Locale::Zh)
                .is_err()
        );
        // 移动到合法目录应成功并保持后代路径更新
        let moved = tree
            .transfer_entries(&["docs".into()], "assets", false, Locale::Zh)
            .unwrap();
        assert_eq!(moved, vec![("docs".to_string(), "assets/docs".to_string())]);
        assert!(tree.entries.contains_key("assets/docs/架构手稿.md"));
        assert!(!tree.entries.contains_key("docs/架构手稿.md"));
    }

    #[test]
    fn creates_duplicates_renames_and_removes_entries_safely() {
        let mut tree = WorkspaceFileTree::seed_demo("我的笔记", Locale::Zh);
        let note = tree
            .create_file("", "日记.md", "# 日记\n".into(), Locale::Zh)
            .unwrap();
        assert_eq!(note.path, "日记.md");

        let dup = tree.duplicate_entry("日记.md", Locale::Zh).unwrap();
        assert_eq!(dup, "日记_副本1.md");

        let renamed = tree.rename_entry(&dup, "周记.md", Locale::Zh).unwrap();
        assert_eq!(renamed, "周记.md");
        assert!(tree.entries.contains_key("周记.md"));

        let removed = tree.remove_entries(&["周记.md".into()]);
        assert_eq!(removed, vec!["周记.md".to_string()]);
        assert!(!tree.entries.contains_key("周记.md"));
    }

    #[test]
    fn sorts_by_modified_and_created_time_with_unknown_always_last() {
        let mut tree = WorkspaceFileTree::default();
        tree.insert_entry(ExplorerEntry {
            path: "unknown.md".into(),
            name: "unknown.md".into(),
            parent: String::new(),
            kind: EntryKind::Markdown,
            size_bytes: 0,
            created_at: None,
            modified_at: None,
            content: None,
        });
        tree.insert_entry(ExplorerEntry {
            path: "old.md".into(),
            name: "old.md".into(),
            parent: String::new(),
            kind: EntryKind::Markdown,
            size_bytes: 0,
            created_at: Some(200),
            modified_at: Some(100),
            content: None,
        });
        tree.insert_entry(ExplorerEntry {
            path: "new.md".into(),
            name: "new.md".into(),
            parent: String::new(),
            kind: EntryKind::Markdown,
            size_bytes: 0,
            created_at: Some(100),
            modified_at: Some(300),
            content: None,
        });

        let mod_desc: Vec<_> = tree
            .children_of("", ExplorerSortMode::ModifiedDesc, true)
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(mod_desc, vec!["new.md", "old.md", "unknown.md"]);

        let mod_asc: Vec<_> = tree
            .children_of("", ExplorerSortMode::ModifiedAsc, true)
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(mod_asc, vec!["old.md", "new.md", "unknown.md"]);

        let created_desc: Vec<_> = tree
            .children_of("", ExplorerSortMode::CreatedDesc, true)
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(created_desc, vec!["old.md", "new.md", "unknown.md"]);

        let created_asc: Vec<_> = tree
            .children_of("", ExplorerSortMode::CreatedAsc, true)
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(created_asc, vec!["new.md", "old.md", "unknown.md"]);
    }

    #[test]
    fn name_sort_uses_natural_numbers_prefix_order_and_ignores_md_extension() {
        let mut tree = WorkspaceFileTree::default();
        for name in [
            "未命名笔记 10.md",
            "未命名笔记 2.md",
            "未命名笔记.md",
            "未命名笔记 1.md",
        ] {
            tree.insert_entry(ExplorerEntry {
                path: name.into(),
                name: name.into(),
                parent: String::new(),
                kind: EntryKind::Markdown,
                size_bytes: 0,
                created_at: None,
                modified_at: None,
                content: None,
            });
        }
        let asc: Vec<_> = tree
            .children_of("", ExplorerSortMode::NameAsc, true)
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(
            asc,
            vec![
                "未命名笔记.md",
                "未命名笔记 1.md",
                "未命名笔记 2.md",
                "未命名笔记 10.md"
            ]
        );

        assert_eq!(display_entry_name("README.md", false), "README");
        assert_eq!(display_entry_name("notes.MARKDOWN", false), "notes");
        assert_eq!(display_entry_name("docs.md", true), "docs.md");
        assert_eq!(display_entry_name("cover.png", false), "cover.png");
        assert_eq!(display_entry_name(".md", false), ".md");
        assert!(!ExplorerSortMode::NameAsc.effective_grouped(true));
        assert!(ExplorerSortMode::ModifiedDesc.effective_grouped(true));
    }

    #[test]
    fn default_new_entry_name_increments_with_space_number_like_lonanote() {
        let mut tree = WorkspaceFileTree::default();
        assert_eq!(
            tree.default_new_entry_name("", false, Locale::Zh),
            "未命名笔记.md"
        );
        tree.create_file("", "未命名笔记.md", String::new(), Locale::Zh)
            .unwrap();
        assert_eq!(
            tree.default_new_entry_name("", false, Locale::Zh),
            "未命名笔记 2.md"
        );
        tree.create_file("", "未命名笔记 2.md", String::new(), Locale::Zh)
            .unwrap();
        assert_eq!(
            tree.default_new_entry_name("", false, Locale::Zh),
            "未命名笔记 3.md"
        );
        assert_eq!(
            tree.default_new_entry_name("", true, Locale::En),
            "New Folder"
        );
    }
}
