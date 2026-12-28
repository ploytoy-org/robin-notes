//! 设置页面单一配置目录：桌面左侧 Tab 与移动设置首页共用同一份权威配置。

use crate::{
    i18n::{Locale, t},
    state::SettingsPageId,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MobileSettingsSection {
    General,
    Workspace,
    More,
}

#[derive(Debug, Clone, Copy)]
pub struct SettingsPageMeta {
    pub id: SettingsPageId,
    pub zh_title: &'static str,
    pub en_title: &'static str,
    pub symbol: &'static str,
    pub show_in_desktop_tabs: bool,
    pub mobile_section: MobileSettingsSection,
}

impl SettingsPageMeta {
    pub const fn title(&self, locale: Locale) -> &'static str {
        t(locale, self.zh_title, self.en_title)
    }
}

/// 全局唯一设置目录。
pub const SETTINGS_PAGES: &[SettingsPageMeta] = &[
    SettingsPageMeta {
        id: SettingsPageId::Global,
        zh_title: "全局设置",
        en_title: "General",
        symbol: "gearshape",
        show_in_desktop_tabs: true,
        mobile_section: MobileSettingsSection::General,
    },
    SettingsPageMeta {
        id: SettingsPageId::Workspace,
        zh_title: "工作区设置",
        en_title: "Workspace",
        symbol: "folder.badge.gearshape",
        show_in_desktop_tabs: true,
        mobile_section: MobileSettingsSection::Workspace,
    },
    SettingsPageMeta {
        id: SettingsPageId::Appearance,
        zh_title: "外观设置",
        en_title: "Appearance",
        symbol: "paintpalette",
        show_in_desktop_tabs: true,
        mobile_section: MobileSettingsSection::General,
    },
    SettingsPageMeta {
        id: SettingsPageId::Window,
        zh_title: "窗口与布局",
        en_title: "Window & Layout",
        symbol: "macwindow",
        show_in_desktop_tabs: true,
        mobile_section: MobileSettingsSection::General,
    },
    SettingsPageMeta {
        id: SettingsPageId::MobileNav,
        zh_title: "底栏导航定制",
        en_title: "Tab Bar",
        symbol: "dock.rectangle",
        show_in_desktop_tabs: true,
        mobile_section: MobileSettingsSection::General,
    },
    SettingsPageMeta {
        id: SettingsPageId::Language,
        zh_title: "语言设置",
        en_title: "Language",
        symbol: "globe",
        show_in_desktop_tabs: true,
        mobile_section: MobileSettingsSection::General,
    },
    SettingsPageMeta {
        id: SettingsPageId::About,
        zh_title: "关于",
        en_title: "About",
        symbol: "info.circle",
        show_in_desktop_tabs: true,
        mobile_section: MobileSettingsSection::More,
    },
];

pub fn find_page_meta(id: SettingsPageId) -> &'static SettingsPageMeta {
    SETTINGS_PAGES
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&SETTINGS_PAGES[0])
}
