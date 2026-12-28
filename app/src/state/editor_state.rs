//! 进程内共享文档会话表、递归四向分屏标签组（`PaneTree`）与分离辅助编辑器窗口模型。
//!
//! 得益于 NSH 全 Rust 单引擎架构，主工作台的任意分屏组与任意分离辅助编辑器窗口
//! 均直接共享内存中的同一份 `DocumentSession`，实现零拷贝、同一帧同步更新。

use crate::state::explorer_state::{EntryKind, entry_file_name};
use std::time::{SystemTime, UNIX_EPOCH};

/// 编辑器内容视图模式（预览 / 源码）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum EditorViewMode {
    #[default]
    Preview,
    Source,
}

/// Markdown 标题大纲节点。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineHeading {
    pub level: u8,
    pub text: String,
    pub line: usize,
}

/// 实时文档行列与字符统计。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DocumentStats {
    pub lines: usize,
    pub chars: usize,
    pub cursor_line: usize,
    pub cursor_col: usize,
}

/// 共享文档会话（所有窗口与分屏组按 `id` 订阅同一份数据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocumentSession {
    pub id: String,
    pub workspace_id: String,
    pub rel_path: String,
    pub title: String,
    pub kind: EntryKind,
    pub content: String,
    pub saved_content: String,
    pub view_mode: EditorViewMode,
    pub cursor_line: usize,
    pub cursor_col: usize,
    pub last_opened_at: u64,
}

impl DocumentSession {
    pub fn doc_id(workspace_id: &str, rel_path: &str) -> String {
        format!("{workspace_id}::{}", rel_path.trim_matches('/'))
    }

    pub fn new(workspace_id: &str, rel_path: &str, kind: EntryKind, content: String) -> Self {
        let rel = rel_path.trim_matches('/').to_string();
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0);
        Self {
            id: Self::doc_id(workspace_id, &rel),
            workspace_id: workspace_id.to_string(),
            title: entry_file_name(&rel),
            rel_path: rel,
            kind,
            saved_content: content.clone(),
            content,
            view_mode: EditorViewMode::Preview,
            cursor_line: 1,
            cursor_col: 1,
            last_opened_at: ts,
        }
    }

    pub fn is_dirty(&self) -> bool {
        self.kind == EntryKind::Markdown && self.content != self.saved_content
    }

    pub fn stats(&self) -> DocumentStats {
        let lines = self.content.lines().count().max(1);
        let chars = self.content.chars().count();
        DocumentStats {
            lines,
            chars,
            cursor_line: self.cursor_line.clamp(1, lines),
            cursor_col: self.cursor_col.max(1),
        }
    }

    pub fn headings(&self) -> Vec<OutlineHeading> {
        if self.kind != EntryKind::Markdown {
            return Vec::new();
        }
        extract_markdown_headings(&self.content)
    }
}

/// 解析 Markdown 源码中的 `#` 标题行，供大纲面板展示。
pub fn extract_markdown_headings(content: &str) -> Vec<OutlineHeading> {
    let mut out = Vec::new();
    let mut in_fence = false;
    for (idx, raw) in content.lines().enumerate() {
        let line = raw.trim_start();
        if line.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let hashes = line.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) {
            let rest = &line[hashes..];
            if rest.starts_with(' ') || rest.starts_with('\t') {
                let heading = rest.trim();
                if !heading.is_empty() {
                    out.push(OutlineHeading {
                        level: hashes as u8,
                        text: heading.to_string(),
                        line: idx + 1,
                    });
                }
            }
        }
    }
    out
}

/// 分屏方向（对应右键菜单：向右 / 向下 / 向左 / 向上拆分）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitDirection {
    Left,
    Right,
    Up,
    Down,
}

/// 分屏轴向。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitAxis {
    Horizontal,
    Vertical,
}

/// 单个编辑器标签组。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorGroup {
    pub id: String,
    pub tabs: Vec<String>,
    pub active_tab: Option<String>,
}

impl EditorGroup {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            tabs: Vec::new(),
            active_tab: None,
        }
    }

    pub fn open_tab(&mut self, doc_id: String) {
        if !self.tabs.contains(&doc_id) {
            self.tabs.push(doc_id.clone());
        }
        self.active_tab = Some(doc_id);
    }

    pub fn close_tab(&mut self, doc_id: &str) {
        if let Some(pos) = self.tabs.iter().position(|t| t == doc_id) {
            self.tabs.remove(pos);
            if self.active_tab.as_deref() == Some(doc_id) {
                self.active_tab = if self.tabs.is_empty() {
                    None
                } else {
                    Some(self.tabs[pos.min(self.tabs.len() - 1)].clone())
                };
            }
        }
    }
}

/// 递归分屏布局树。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneNode {
    Group(EditorGroup),
    Split {
        axis: SplitAxis,
        first: Box<PaneNode>,
        second: Box<PaneNode>,
    },
}

impl Default for PaneNode {
    fn default() -> Self {
        Self::Group(EditorGroup::new("group-root"))
    }
}

impl PaneNode {
    pub fn first_group_id(&self) -> String {
        match self {
            Self::Group(g) => g.id.clone(),
            Self::Split { first, .. } => first.first_group_id(),
        }
    }

    pub fn collect_groups(&self, out: &mut Vec<EditorGroup>) {
        match self {
            Self::Group(g) => out.push(g.clone()),
            Self::Split { first, second, .. } => {
                first.collect_groups(out);
                second.collect_groups(out);
            }
        }
    }

    pub fn find_group(&self, group_id: &str) -> Option<&EditorGroup> {
        match self {
            Self::Group(g) if g.id == group_id => Some(g),
            Self::Group(_) => None,
            Self::Split { first, second, .. } => first
                .find_group(group_id)
                .or_else(|| second.find_group(group_id)),
        }
    }

    pub fn find_group_mut(&mut self, group_id: &str) -> Option<&mut EditorGroup> {
        match self {
            Self::Group(g) if g.id == group_id => Some(g),
            Self::Group(_) => None,
            Self::Split { first, second, .. } => first
                .find_group_mut(group_id)
                .or_else(|| second.find_group_mut(group_id)),
        }
    }

    /// 统计某文档在本分屏树中出现的标签引用次数。
    pub fn count_doc_refs(&self, doc_id: &str) -> usize {
        match self {
            Self::Group(g) => g.tabs.iter().filter(|t| t.as_str() == doc_id).count(),
            Self::Split { first, second, .. } => {
                first.count_doc_refs(doc_id) + second.count_doc_refs(doc_id)
            }
        }
    }

    /// 统计本分屏树中的全部标签数。
    pub fn total_tabs(&self) -> usize {
        match self {
            Self::Group(g) => g.tabs.len(),
            Self::Split { first, second, .. } => first.total_tabs() + second.total_tabs(),
        }
    }

    /// 四向拆分目标标签组，返回新建子组的 ID。
    pub fn split_group(
        &mut self,
        target_group_id: &str,
        direction: SplitDirection,
        doc_id: String,
        new_group_id: String,
    ) -> bool {
        match self {
            Self::Group(g) if g.id == target_group_id => {
                let mut new_group = EditorGroup::new(new_group_id);
                new_group.open_tab(doc_id);
                let old_node = PaneNode::Group(g.clone());
                let new_node = PaneNode::Group(new_group);
                let (axis, first, second) = match direction {
                    SplitDirection::Right => (SplitAxis::Horizontal, old_node, new_node),
                    SplitDirection::Left => (SplitAxis::Horizontal, new_node, old_node),
                    SplitDirection::Down => (SplitAxis::Vertical, old_node, new_node),
                    SplitDirection::Up => (SplitAxis::Vertical, new_node, old_node),
                };
                *self = PaneNode::Split {
                    axis,
                    first: Box::new(first),
                    second: Box::new(second),
                };
                true
            }
            Self::Group(_) => false,
            Self::Split { first, second, .. } => {
                first.split_group(
                    target_group_id,
                    direction,
                    doc_id.clone(),
                    new_group_id.clone(),
                ) || second.split_group(target_group_id, direction, doc_id, new_group_id)
            }
        }
    }

    /// 自动折叠已清空的子分屏组，保持根节点至少包含一个主标签组。
    pub fn normalize(&mut self) {
        fn collapse(node: PaneNode) -> Option<PaneNode> {
            match node {
                PaneNode::Group(g) => (!g.tabs.is_empty()).then_some(PaneNode::Group(g)),
                PaneNode::Split {
                    axis,
                    first,
                    second,
                } => match (collapse(*first), collapse(*second)) {
                    (Some(f), Some(s)) => Some(PaneNode::Split {
                        axis,
                        first: Box::new(f),
                        second: Box::new(s),
                    }),
                    (Some(only), None) | (None, Some(only)) => Some(only),
                    (None, None) => None,
                },
            }
        }
        let taken = std::mem::take(self);
        *self = collapse(taken).unwrap_or_default();
    }

    /// 从整棵分屏树移除所有指向 `doc_id` 的标签（如文件被删除时）。
    pub fn purge_doc(&mut self, doc_id: &str) {
        match self {
            Self::Group(g) => g.close_tab(doc_id),
            Self::Split { first, second, .. } => {
                first.purge_doc(doc_id);
                second.purge_doc(doc_id);
            }
        }
        self.normalize();
    }

    /// 跨分屏组移动标签。
    pub fn move_tab(&mut self, from_group: &str, doc_id: &str, to_group: &str) -> bool {
        if from_group == to_group {
            return false;
        }
        let removed = self
            .find_group_mut(from_group)
            .map(|g| {
                let had = g.tabs.iter().any(|t| t == doc_id);
                if had {
                    g.close_tab(doc_id);
                }
                had
            })
            .unwrap_or(false);
        if !removed {
            return false;
        }
        if let Some(target) = self.find_group_mut(to_group) {
            target.open_tab(doc_id.to_string());
        }
        self.normalize();
        true
    }
}

/// 分离的独立辅助编辑器原生窗口（无侧边栏壳，共享进程内 `DocumentSession`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuxEditorWindow {
    pub id: String,
    pub pane_tree: PaneNode,
    pub active_group_id: String,
    pub always_on_top: bool,
}

impl AuxEditorWindow {
    pub fn new(id: String, initial_doc_id: String) -> Self {
        let mut group = EditorGroup::new(format!("{id}-g0"));
        group.open_tab(initial_doc_id);
        let group_id = group.id.clone();
        Self {
            id,
            pane_tree: PaneNode::Group(group),
            active_group_id: group_id,
            always_on_top: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_markdown_headings_skipping_code_fences() {
        let md = "# 标题一\n```md\n# 代码块内忽略\n```\n## 标题二\n### 标题三\n";
        let h = extract_markdown_headings(md);
        assert_eq!(h.len(), 3);
        assert_eq!(h[0].level, 1);
        assert_eq!(h[0].text, "标题一");
        assert_eq!(h[1].line, 5);
        assert_eq!(h[2].level, 3);
    }

    #[test]
    fn pane_tree_splits_four_ways_moves_tabs_and_collapses_empty_groups() {
        let mut tree = PaneNode::default();
        let root_id = tree.first_group_id();
        tree.find_group_mut(&root_id)
            .unwrap()
            .open_tab("doc-a".into());
        assert!(tree.split_group(
            &root_id,
            SplitDirection::Right,
            "doc-b".into(),
            "g-right".into()
        ));
        assert!(tree.split_group(
            "g-right",
            SplitDirection::Down,
            "doc-c".into(),
            "g-down".into()
        ));
        assert_eq!(tree.total_tabs(), 3);

        // 跨组移动标签后空组自动折叠
        assert!(tree.move_tab("g-down", "doc-c", &root_id));
        assert!(tree.find_group("g-down").is_none());
        assert_eq!(tree.find_group(&root_id).unwrap().tabs.len(), 2);

        // 删除全部标签后回归干净单根组
        tree.purge_doc("doc-a");
        tree.purge_doc("doc-b");
        tree.purge_doc("doc-c");
        assert_eq!(tree.total_tabs(), 0);
        assert!(matches!(tree, PaneNode::Group(_)));
    }
}
