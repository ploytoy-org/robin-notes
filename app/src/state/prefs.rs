//! 跨端共享的界面偏好、主题、布局模式与移动端底栏配置模型。

use crate::{
    i18n::{AppLanguage, Locale, t},
    platform::{PlatformCapabilities, ResolvedLayout},
    state::{ExplorerSortMode, WorkspaceGroupMode, WorkspaceSortMode},
};
use nsh_components::theme::{self, Appearance};
use serde::{Deserialize, Serialize};

/// 默认主色种子（海洋蓝）。
pub const DEFAULT_ACCENT_HEX: u32 = 0x2563eb;

/// 用户持久化的布局模式偏好。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LayoutMode {
    #[default]
    Auto,
    Desktop,
    Mobile,
}

impl LayoutMode {
    pub fn resolve(self, caps: PlatformCapabilities) -> ResolvedLayout {
        match self {
            Self::Auto => caps.default_layout(),
            Self::Desktop => ResolvedLayout::Desktop,
            Self::Mobile => ResolvedLayout::Mobile,
        }
    }

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Auto => t(locale, "自动（PC/平板桌面，手机移动）", "Auto"),
            Self::Desktop => t(locale, "桌面工作台布局", "Desktop Workbench"),
            Self::Mobile => t(locale, "移动端导航布局", "Mobile Navigation"),
        }
    }
}

/// 主题明暗外观模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppearanceMode {
    #[default]
    System,
    Light,
    Dark,
}

impl AppearanceMode {
    pub fn to_nsh_appearance(self) -> Appearance {
        match self {
            Self::System => Appearance::System,
            Self::Light => Appearance::Light,
            Self::Dark => Appearance::Dark,
        }
    }

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::System => t(locale, "跟随系统", "Follow System"),
            Self::Light => t(locale, "浅色", "Light"),
            Self::Dark => t(locale, "深色", "Dark"),
        }
    }
}

/// 主题强调色（9 套预设或自定义 RGB）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "lowercase")]
pub enum ThemeAccent {
    Preset(String),
    Custom(u32),
}

impl Default for ThemeAccent {
    fn default() -> Self {
        Self::Preset("ocean".to_string())
    }
}

impl ThemeAccent {
    /// 解析有效的 24 位 RGB 种子；未知预设自动回退至海洋蓝。
    pub fn seed_rgb(&self) -> u32 {
        match self {
            Self::Preset(key) => theme::PRESETS
                .iter()
                .find(|&&(name, _)| name == key)
                .map_or(DEFAULT_ACCENT_HEX, |&(_, rgb)| rgb),
            Self::Custom(hex) => *hex & 0x00ff_ffff,
        }
    }

    /// 解析用户输入的 `#RRGGBB` 或 `RRGGBB` 十六进制字符串；非法值返回 `None`。
    pub fn parse_hex(input: &str) -> Option<u32> {
        let trimmed = input.trim().trim_start_matches('#');
        if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        u32::from_str_radix(trimmed, 16).ok()
    }

    pub fn preset_label(key: &str, locale: Locale) -> &'static str {
        match key {
            "mono" => t(locale, "极简灰", "Mono"),
            "ocean" => t(locale, "海洋蓝", "Ocean"),
            "sakura" => t(locale, "樱花粉", "Sakura"),
            "lavender" => t(locale, "薰衣草紫", "Lavender"),
            "sunset" => t(locale, "落日橙", "Sunset"),
            "forest" => t(locale, "翡翠绿", "Forest"),
            "ruby" => t(locale, "宝石红", "Ruby"),
            "golden" => t(locale, "琥珀金", "Golden"),
            "aqua" => t(locale, "青瓷蓝", "Aqua"),
            _ => t(locale, "自定义", "Custom"),
        }
    }
}

/// 移动端笔记列表的浏览结构模式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MobileExplorerMode {
    /// 逐层文件夹页面栈（`NativeList` + `nav_stack`）。
    #[default]
    Layered,
    /// 同页多级展开折叠树形结构（Tree）。
    Tree,
}

/// 移动端底部常驻导航栏的一级页面标识。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MobileNavTabId {
    Notes,
    Workspaces,
    Search,
    Recent,
    Settings,
}

impl MobileNavTabId {
    /// 全部可固定入口的完整池（固定顺序）。
    pub const ALL: [Self; 5] = [
        Self::Notes,
        Self::Workspaces,
        Self::Search,
        Self::Recent,
        Self::Settings,
    ];

    /// 默认固定的 4 项入口（将「搜索」置于最右侧，与 iOS 26+ 底栏收起态右下角 `UISearchTab` 独立圆钮位置保持一致）。
    pub const DEFAULT_PINNED: [Self; 4] =
        [Self::Notes, Self::Workspaces, Self::Settings, Self::Search];

    /// 不可取消固定的核心入口（`Notes` 为主工作入口，`Settings` 保底确保永远能回到定制页）。
    pub const fn is_locked(self) -> bool {
        matches!(self, Self::Notes | Self::Settings)
    }

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::Notes => t(locale, "笔记", "Notes"),
            Self::Workspaces => t(locale, "工作区", "Workspaces"),
            Self::Search => t(locale, "搜索", "Search"),
            Self::Recent => t(locale, "最近", "Recent"),
            Self::Settings => t(locale, "设置", "Settings"),
        }
    }

    pub const fn sf_symbol(self) -> &'static str {
        match self {
            Self::Notes => "doc.text",
            Self::Workspaces => "internaldrive",
            Self::Search => "magnifyingglass",
            Self::Recent => "clock",
            Self::Settings => "gearshape",
        }
    }

    pub const fn svg_markup(self) -> &'static str {
        match self {
            Self::Notes => {
                "<svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2'><path d='M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z'/><path d='M14 2v6h6'/></svg>"
            }
            Self::Workspaces => {
                "<svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'><line x1='22' y1='12' x2='2' y2='12'/><path d='M5.45 5.11 2 12v6a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2v-6l-3.45-6.89A2 2 0 0 0 16.76 4H7.24a2 2 0 0 0-1.79 1.11z'/><line x1='6' y1='16' x2='6.01' y2='16'/><line x1='10' y1='16' x2='10.01' y2='16'/></svg>"
            }
            Self::Search => {
                "<svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2'><circle cx='11' cy='11' r='8'/><path d='m21 21-4.3-4.3'/></svg>"
            }
            Self::Recent => {
                "<svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2'><circle cx='12' cy='12' r='9'/><path d='M12 7v5l3 2'/></svg>"
            }
            Self::Settings => {
                "<svg viewBox='0 0 24 24' fill='none' stroke='currentColor' stroke-width='2'><circle cx='12' cy='12' r='3'/><path d='M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.604.852.997 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z'/></svg>"
            }
        }
    }
}

/// 移动端底部导航栏自定义配置。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MobileNavPrefs {
    pub pinned_tabs: Vec<MobileNavTabId>,
    #[serde(default = "default_true")]
    pub minimize_on_scroll: bool,
}

impl Default for MobileNavPrefs {
    fn default() -> Self {
        Self {
            pinned_tabs: MobileNavTabId::DEFAULT_PINNED.to_vec(),
            minimize_on_scroll: true,
        }
    }
}

impl MobileNavPrefs {
    /// 规范化底栏固定入口列表：去重、确保必含 `Notes` 与 `Settings` 且总数限制在 2~5 项内。
    pub fn normalize(&mut self) {
        let mut out = Vec::new();
        for tab in &self.pinned_tabs {
            if !out.contains(tab) {
                out.push(*tab);
            }
        }
        if !out.contains(&MobileNavTabId::Notes) {
            out.insert(0, MobileNavTabId::Notes);
        }
        if !out.contains(&MobileNavTabId::Settings) {
            out.push(MobileNavTabId::Settings);
        }
        if out.len() > 5 {
            // 优先保留锁定项，裁剪多余的非锁定尾部项。
            let mut trimmed = Vec::with_capacity(5);
            for tab in out {
                if trimmed.len() < 4 || tab.is_locked() {
                    if trimmed.len() < 5 {
                        trimmed.push(tab);
                    } else if tab.is_locked()
                        && let Some(pos) = trimmed.iter().rposition(|t| !t.is_locked())
                    {
                        trimmed[pos] = tab;
                    }
                }
            }
            out = trimmed;
        }
        self.pinned_tabs = out;
    }

    pub fn is_pinned(&self, tab: MobileNavTabId) -> bool {
        self.pinned_tabs.contains(&tab)
    }

    /// 切换指定入口的固定状态（锁定项不可取消固定）。
    pub fn toggle_pinned(&mut self, tab: MobileNavTabId) -> bool {
        if tab.is_locked() {
            return false;
        }
        if let Some(pos) = self.pinned_tabs.iter().position(|&t| t == tab) {
            self.pinned_tabs.remove(pos);
        } else if tab == MobileNavTabId::Search {
            // 「搜索」默认放在最右侧，与 iOS 26+ 收起态右下角搜索圆钮保持一致。
            self.pinned_tabs.push(tab);
        } else {
            // 其他可选固定项默认插入在 `Settings` 之前。
            if let Some(settings_pos) = self
                .pinned_tabs
                .iter()
                .position(|&t| t == MobileNavTabId::Settings)
            {
                self.pinned_tabs.insert(settings_pos, tab);
            } else {
                self.pinned_tabs.push(tab);
            }
        }
        self.normalize();
        true
    }

    /// 在固定列表中移动指定项的位置。
    pub fn move_tab(&mut self, tab: MobileNavTabId, delta: isize) -> bool {
        let Some(pos) = self.pinned_tabs.iter().position(|&t| t == tab) else {
            return false;
        };
        let target = pos as isize + delta;
        if target < 0 || target >= self.pinned_tabs.len() as isize {
            return false;
        }
        self.pinned_tabs.swap(pos, target as usize);
        true
    }

    /// 将固定列表下标 `from` 处的标签拖拽移动到下标 `to`。
    pub fn reorder_pinned(&mut self, from: usize, to: usize) -> bool {
        if from >= self.pinned_tabs.len() || to >= self.pinned_tabs.len() || from == to {
            return false;
        }
        let item = self.pinned_tabs.remove(from);
        self.pinned_tabs.insert(to, item);
        true
    }
}

/// 跨端共享的全局行为设置（与 `robin-notes-core::settings::Settings` 字段对齐）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalBehaviorSettings {
    pub auto_check_update: bool,
    pub auto_open_last_workspace: bool,
    pub auto_save: bool,
    pub auto_save_interval: f64,
    pub auto_save_focus_change: bool,
    pub show_line_number: bool,
    pub disable_line_wrap: bool,
    pub source_mode: bool,
    pub link_open_requires_ctrl: bool,
}

impl Default for GlobalBehaviorSettings {
    fn default() -> Self {
        Self {
            auto_check_update: true,
            auto_open_last_workspace: true,
            auto_save: true,
            auto_save_interval: 1.0,
            auto_save_focus_change: true,
            show_line_number: false,
            disable_line_wrap: false,
            source_mode: false,
            link_open_requires_ctrl: true,
        }
    }
}

/// 全局 UI 偏好设置（持久化在 `store_common.json` 的 `ui.*` 键下）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GlobalUiPrefs {
    #[serde(default)]
    pub layout_mode: LayoutMode,
    #[serde(default)]
    pub language: AppLanguage,
    #[serde(default)]
    pub appearance: AppearanceMode,
    #[serde(default)]
    pub accent: ThemeAccent,
    #[serde(default = "default_true")]
    pub folders_first: bool,
    #[serde(default = "default_true")]
    pub remember_window_size: bool,
    #[serde(default = "default_zoom")]
    pub zoom_percent: u16,
    #[serde(default)]
    pub ui_font_label: String,
    #[serde(default)]
    pub editor_font_label: String,
    #[serde(default)]
    pub mobile_explorer_mode: MobileExplorerMode,
    #[serde(default)]
    pub mobile_nav: MobileNavPrefs,
    #[serde(default)]
    pub workspace_sort: WorkspaceSortMode,
    #[serde(default)]
    pub workspace_group: WorkspaceGroupMode,
    #[serde(default)]
    pub explorer_sort: ExplorerSortMode,
    #[serde(default = "default_true")]
    pub explorer_group_by_date: bool,
}

const fn default_true() -> bool {
    true
}

const fn default_zoom() -> u16 {
    100
}

impl Default for GlobalUiPrefs {
    fn default() -> Self {
        Self {
            layout_mode: LayoutMode::Auto,
            language: AppLanguage::System,
            appearance: AppearanceMode::System,
            accent: ThemeAccent::default(),
            folders_first: true,
            remember_window_size: true,
            zoom_percent: 100,
            ui_font_label: String::new(),
            editor_font_label: String::new(),
            mobile_explorer_mode: MobileExplorerMode::Layered,
            mobile_nav: MobileNavPrefs::default(),
            workspace_sort: WorkspaceSortMode::default(),
            workspace_group: WorkspaceGroupMode::default(),
            explorer_sort: ExplorerSortMode::default(),
            explorer_group_by_date: true,
        }
    }
}

impl GlobalUiPrefs {
    /// 限制桌面缩放百分比在 `[25, 500]` 范围（步长 10%）。
    pub fn adjust_zoom(&mut self, delta: i16) {
        let next = (self.zoom_percent as i16 + delta).clamp(25, 500);
        self.zoom_percent = next as u16;
    }

    pub fn normalize(&mut self) {
        self.zoom_percent = self.zoom_percent.clamp(25, 500);
        self.mobile_nav.normalize();
    }
}

/// 将主题主色与深浅色外观立即应用至 `nsh-components` 全局主题（含移动端冷启动外观同步）。
pub fn apply_theme_prefs(prefs: &GlobalUiPrefs) {
    let base = theme::default_tokens();
    let tokens = theme::from_seed(prefs.accent.seed_rgb()).over(&base);
    theme::set_tokens(tokens);
    theme::set_appearance(prefs.appearance.to_nsh_appearance());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_uses_the_drive_symbol() {
        assert_eq!(MobileNavTabId::Workspaces.sf_symbol(), "internaldrive");
    }

    #[test]
    fn mobile_nav_prefs_normalizes_empty_duplicates_and_locked_tabs() {
        let mut prefs = MobileNavPrefs {
            pinned_tabs: vec![],
            minimize_on_scroll: false,
        };
        prefs.normalize();
        assert_eq!(
            prefs.pinned_tabs,
            vec![MobileNavTabId::Notes, MobileNavTabId::Settings]
        );

        let mut dup = MobileNavPrefs {
            pinned_tabs: vec![
                MobileNavTabId::Search,
                MobileNavTabId::Search,
                MobileNavTabId::Recent,
                MobileNavTabId::Workspaces,
                MobileNavTabId::Notes,
                MobileNavTabId::Settings,
            ],
            minimize_on_scroll: true,
        };
        dup.normalize();
        assert_eq!(dup.pinned_tabs.len(), 5);
        assert!(dup.is_pinned(MobileNavTabId::Notes));
        assert!(dup.is_pinned(MobileNavTabId::Settings));

        // 锁定项不可取消固定
        assert!(!dup.toggle_pinned(MobileNavTabId::Notes));
        assert!(!dup.toggle_pinned(MobileNavTabId::Settings));
        // 非锁定项可以取消和重新固定
        assert!(dup.toggle_pinned(MobileNavTabId::Workspaces));
        assert!(!dup.is_pinned(MobileNavTabId::Workspaces));
        assert!(dup.toggle_pinned(MobileNavTabId::Workspaces));
        assert!(dup.is_pinned(MobileNavTabId::Workspaces));
    }

    #[test]
    fn mobile_nav_prefs_defaults_and_reorders_pinned_tabs() {
        let mut defaults = MobileNavPrefs::default();
        assert!(defaults.minimize_on_scroll);
        assert_eq!(defaults.pinned_tabs.last(), Some(&MobileNavTabId::Search));
        assert!(defaults.reorder_pinned(3, 1));
        assert_eq!(
            defaults.pinned_tabs,
            vec![
                MobileNavTabId::Notes,
                MobileNavTabId::Search,
                MobileNavTabId::Workspaces,
                MobileNavTabId::Settings,
            ]
        );

        let legacy: MobileNavPrefs =
            serde_json::from_str(r#"{"pinnedTabs":["notes","settings"]}"#).unwrap();
        assert!(legacy.minimize_on_scroll);

        let disabled: MobileNavPrefs =
            serde_json::from_str(r#"{"pinnedTabs":["notes","settings"],"minimizeOnScroll":false}"#)
                .unwrap();
        assert!(!disabled.minimize_on_scroll);
    }

    #[test]
    fn theme_accent_parses_valid_hex_and_falls_back_safely() {
        assert_eq!(ThemeAccent::parse_hex("#2563eb"), Some(0x2563eb));
        assert_eq!(ThemeAccent::parse_hex("db2777"), Some(0xdb2777));
        assert_eq!(ThemeAccent::parse_hex("xyz"), None);
        assert_eq!(ThemeAccent::parse_hex("#1234"), None);
        assert_eq!(
            ThemeAccent::Preset("unknown".into()).seed_rgb(),
            DEFAULT_ACCENT_HEX
        );
    }

    #[test]
    fn zoom_is_clamped_within_bounds() {
        let mut prefs = GlobalUiPrefs::default();
        prefs.adjust_zoom(-200);
        assert_eq!(prefs.zoom_percent, 25);
        prefs.adjust_zoom(900);
        assert_eq!(prefs.zoom_percent, 500);
    }

    #[test]
    fn sort_and_group_preferences_are_serialized_with_defaults_for_legacy_json() {
        let json = serde_json::to_value(GlobalUiPrefs::default()).unwrap();
        assert_eq!(json["explorerSort"], "modifiedDesc");
        assert_eq!(json["explorerGroupByDate"], true);
        assert_eq!(json["workspaceSort"], "modifiedDesc");
        assert_eq!(json["workspaceGroup"], "byDate");

        // 缺少新字段的旧配置应安全回退默认值
        let legacy: GlobalUiPrefs = serde_json::from_str(r#"{"foldersFirst":false}"#).unwrap();
        assert!(!legacy.folders_first);
        assert_eq!(legacy.explorer_sort, ExplorerSortMode::ModifiedDesc);
        assert!(legacy.explorer_group_by_date);
        assert_eq!(legacy.workspace_sort, WorkspaceSortMode::ModifiedDesc);
        assert_eq!(legacy.workspace_group, WorkspaceGroupMode::ByDate);

        // 自定义排序与分组设置可完整序列化并还原
        let custom = GlobalUiPrefs {
            explorer_sort: ExplorerSortMode::CreatedAsc,
            explorer_group_by_date: false,
            workspace_sort: WorkspaceSortMode::OpenedDesc,
            workspace_group: WorkspaceGroupMode::ByStorage,
            ..GlobalUiPrefs::default()
        };
        let encoded = serde_json::to_string(&custom).unwrap();
        let decoded: GlobalUiPrefs = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded.explorer_sort, ExplorerSortMode::CreatedAsc);
        assert!(!decoded.explorer_group_by_date);
        assert_eq!(decoded.workspace_sort, WorkspaceSortMode::OpenedDesc);
        assert_eq!(decoded.workspace_group, WorkspaceGroupMode::ByStorage);
    }
}
