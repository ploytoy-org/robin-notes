//! 桌面端 VS Code 式双侧栏布局状态机：
//! - 主侧边栏支持左右位置互换（`Left` / `Right`）与显隐切换；
//! - 主侧边栏活动栏精确支持三态：`Left`（贴外边缘竖栏）/ `Top`（内嵌主侧栏顶部）/ `Hidden`；
//! - 辅助侧边栏固定在顶部使用水平 Tab 切换头（无外侧竖条），可随时隐藏；
//! - 所有注册面板均可在主侧栏与辅助侧栏之间自由移动和调序。

use crate::i18n::{Locale, t};
use serde::{Deserialize, Serialize};

/// 侧边栏停靠边。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SidebarSide {
    #[default]
    Left,
    Right,
}

impl SidebarSide {
    pub const fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }
}

/// 主侧边栏活动栏位置（仅支持左侧 / 顶部 / 隐藏三态）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActivityBarLocation {
    /// 默认贴合主侧栏外侧边缘的竖向图标栏。
    #[default]
    Left,
    /// 紧凑水平胶囊内嵌在主侧栏顶部。
    Top,
    /// 完全隐藏活动栏（通过顶栏菜单与快捷键切换面板）。
    Hidden,
}

impl ActivityBarLocation {
    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Left => t(locale, "左侧（默认）", "Left (Default)"),
            Self::Top => t(locale, "顶部", "Top"),
            Self::Hidden => t(locale, "隐藏", "Hidden"),
        }
    }
}

/// 工作台注册面板标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelId {
    Explorer,
    Search,
    Outline,
}

impl PanelId {
    pub const ALL: [Self; 3] = [Self::Explorer, Self::Search, Self::Outline];

    pub fn title(self, locale: Locale) -> &'static str {
        match self {
            Self::Explorer => t(locale, "资源管理器", "Explorer"),
            Self::Search => t(locale, "搜索", "Search"),
            Self::Outline => t(locale, "大纲", "Outline"),
        }
    }

    pub fn short_label(self, locale: Locale) -> &'static str {
        match self {
            Self::Explorer => t(locale, "文件", "Files"),
            Self::Search => t(locale, "搜索", "Search"),
            Self::Outline => t(locale, "大纲", "Outline"),
        }
    }
}

/// 面板所属侧边栏分组。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarSlot {
    Primary,
    Secondary,
}

/// 桌面工作台双侧栏完整布局状态。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkbenchLayoutState {
    pub primary_side: SidebarSide,
    pub primary_visible: bool,
    pub activity_bar: ActivityBarLocation,
    pub secondary_visible: bool,
    pub primary_panels: Vec<PanelId>,
    pub active_primary: Option<PanelId>,
    pub secondary_panels: Vec<PanelId>,
    pub active_secondary: Option<PanelId>,
    pub primary_width: f32,
    pub secondary_width: f32,
}

impl Default for WorkbenchLayoutState {
    fn default() -> Self {
        Self {
            primary_side: SidebarSide::Left,
            primary_visible: true,
            activity_bar: ActivityBarLocation::Left,
            secondary_visible: false,
            primary_panels: vec![PanelId::Explorer, PanelId::Search],
            active_primary: Some(PanelId::Explorer),
            secondary_panels: vec![PanelId::Outline],
            active_secondary: Some(PanelId::Outline),
            primary_width: 260.0,
            secondary_width: 260.0,
        }
    }
}

impl WorkbenchLayoutState {
    /// 保证每个注册面板恰好出现一次，并修复失效的活动面板指针。
    pub fn normalize(&mut self) {
        let mut seen = Vec::new();
        self.primary_panels.retain(|p| {
            if seen.contains(p) {
                false
            } else {
                seen.push(*p);
                true
            }
        });
        self.secondary_panels.retain(|p| {
            if seen.contains(p) {
                false
            } else {
                seen.push(*p);
                true
            }
        });
        for panel in PanelId::ALL {
            if !seen.contains(&panel) {
                self.primary_panels.push(panel);
            }
        }
        if self
            .active_primary
            .is_none_or(|p| !self.primary_panels.contains(&p))
        {
            self.active_primary = self.primary_panels.first().copied();
        }
        if self
            .active_secondary
            .is_none_or(|p| !self.secondary_panels.contains(&p))
        {
            self.active_secondary = self.secondary_panels.first().copied();
        }
        self.primary_width = self.primary_width.clamp(180.0, 520.0);
        self.secondary_width = self.secondary_width.clamp(180.0, 520.0);
    }

    /// 切换主侧边栏左右停靠位置（与辅助侧边栏整体对调）。
    pub fn swap_primary_side(&mut self) {
        self.primary_side = self.primary_side.opposite();
    }

    /// 激活指定面板（自动展开其所在侧边栏）。
    pub fn activate_panel(&mut self, panel: PanelId) {
        if self.primary_panels.contains(&panel) {
            if self.primary_visible && self.active_primary == Some(panel) {
                self.primary_visible = false;
            } else {
                self.active_primary = Some(panel);
                self.primary_visible = true;
            }
        } else if self.secondary_panels.contains(&panel) {
            self.active_secondary = Some(panel);
            self.secondary_visible = true;
        }
    }

    /// 将任意面板在主侧边栏与辅助侧边栏之间移动。
    pub fn move_panel_to(&mut self, panel: PanelId, target: SidebarSlot) {
        self.primary_panels.retain(|&p| p != panel);
        self.secondary_panels.retain(|&p| p != panel);
        match target {
            SidebarSlot::Primary => {
                self.primary_panels.push(panel);
                self.active_primary = Some(panel);
                self.primary_visible = true;
            }
            SidebarSlot::Secondary => {
                self.secondary_panels.push(panel);
                self.active_secondary = Some(panel);
                self.secondary_visible = true;
            }
        }
        self.normalize();
    }

    /// 在所属侧边栏内调整面板顺序。
    pub fn reorder_panel(&mut self, panel: PanelId, delta: isize) -> bool {
        let list = if self.primary_panels.contains(&panel) {
            &mut self.primary_panels
        } else if self.secondary_panels.contains(&panel) {
            &mut self.secondary_panels
        } else {
            return false;
        };
        let Some(pos) = list.iter().position(|&p| p == panel) else {
            return false;
        };
        let next = pos as isize + delta;
        if next < 0 || next >= list.len() as isize {
            return false;
        }
        list.swap(pos, next as usize);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supports_swapping_primary_side_and_moving_panels_without_loss() {
        let mut layout = WorkbenchLayoutState::default();
        assert_eq!(layout.primary_side, SidebarSide::Left);
        layout.swap_primary_side();
        assert_eq!(layout.primary_side, SidebarSide::Right);

        // 将搜索面板移至辅助侧栏
        layout.move_panel_to(PanelId::Search, SidebarSlot::Secondary);
        assert!(!layout.primary_panels.contains(&PanelId::Search));
        assert!(layout.secondary_panels.contains(&PanelId::Search));
        assert_eq!(layout.active_secondary, Some(PanelId::Search));
        assert!(layout.secondary_visible);

        // 将所有面板都移至辅助侧栏时，主侧栏安全为空且不丢面板
        layout.move_panel_to(PanelId::Explorer, SidebarSlot::Secondary);
        assert!(layout.primary_panels.is_empty());
        assert_eq!(layout.active_primary, None);
        assert_eq!(layout.secondary_panels.len(), PanelId::ALL.len());

        // 同栏调序
        assert!(layout.reorder_panel(PanelId::Explorer, -1));
        // 移回主侧栏
        layout.move_panel_to(PanelId::Explorer, SidebarSlot::Primary);
        assert_eq!(layout.active_primary, Some(PanelId::Explorer));
    }

    #[test]
    fn activity_bar_supports_three_locations_only() {
        let mut layout = WorkbenchLayoutState::default();
        for loc in [
            ActivityBarLocation::Left,
            ActivityBarLocation::Top,
            ActivityBarLocation::Hidden,
        ] {
            layout.activity_bar = loc;
            layout.normalize();
            assert_eq!(layout.activity_bar, loc);
        }
    }
}
