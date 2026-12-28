//! 纯运行平台（OS）能力判定：与当前选用的界面布局模式（Desktop / Mobile）严格正交。

use nsh_components::core::{
    element::{idiom, os},
    platform::{Idiom, Os},
};

/// 实际生效的界面布局外壳。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResolvedLayout {
    Desktop,
    Mobile,
}

/// 当前运行环境的平台能力描述。
///
/// 任何桌面 OS 专属能力（多窗口、窗口置顶、系统屏幕顶栏菜单、在文件管理器中显示）
/// 均必须从本结构体读取，严禁从 `ResolvedLayout::Desktop` 推断。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlatformCapabilities {
    pub os: Os,
    pub idiom: Idiom,
    pub is_desktop_os: bool,
    pub is_tablet_like: bool,
    pub supports_multi_window: bool,
    pub supports_always_on_top: bool,
    pub supports_reveal_in_file_manager: bool,
    pub uses_system_top_menubar: bool,
}

impl PlatformCapabilities {
    /// 根据指定 OS 与设备形态推导平台能力（纯函数，便于测试覆盖五端与 iPad）。
    pub fn from_env(target_os: Os, target_idiom: Idiom) -> Self {
        let is_desktop_os = target_os.is_desktop() && target_idiom != Idiom::Terminal;
        let is_tablet_like = matches!(target_idiom, Idiom::Pad);
        Self {
            os: target_os,
            idiom: target_idiom,
            is_desktop_os,
            is_tablet_like,
            supports_multi_window: is_desktop_os,
            supports_always_on_top: is_desktop_os,
            supports_reveal_in_file_manager: is_desktop_os,
            uses_system_top_menubar: target_os == Os::MacOs && is_desktop_os,
        }
    }

    /// 获取当前运行环境的平台能力。
    pub fn current() -> Self {
        Self::from_env(os(), idiom())
    }

    /// 当前设备在 `LayoutMode::Auto` 下的默认界面布局。
    /// PC 与已识别平板默认 `Desktop`，普通手机默认 `Mobile`。
    pub fn default_layout(self) -> ResolvedLayout {
        if self.is_desktop_os || self.is_tablet_like {
            ResolvedLayout::Desktop
        } else {
            ResolvedLayout::Mobile
        }
    }

    /// 桌面工作台模式下，是否在窗口顶栏内联绘制标题菜单条：
    /// - macOS 使用系统屏幕顶部 `NSMenu`，顶栏不重复绘制；
    /// - Windows / Linux 以及 iPad / 平板 / Web 桌面模式均在一体化顶栏左侧内联显示标题菜单条。
    pub fn shows_inline_title_menubar(self) -> bool {
        !self.uses_system_top_menubar
    }

    /// 当前平台的系统托管默认存储标签文案。
    pub fn managed_storage_label(self, is_zh: bool) -> &'static str {
        match (self.os, is_zh) {
            (Os::Ios, true) => "我的 iPhone / iPad",
            (Os::Ios, false) => "On My Device",
            (Os::Android, true) => "本机存储",
            (Os::Android, false) => "Device Storage",
            (Os::MacOs, true) => "本机应用目录 (macOS)",
            (Os::Windows, true) => "本机应用目录 (Windows)",
            (Os::Linux, true) => "本机应用目录 (Linux)",
            (_, true) => "应用托管目录",
            (_, false) => "Managed Local Storage",
        }
    }
}

/// 在桌面系统文件管理器中显示路径（仅桌面 OS 生效）。
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub fn reveal_in_file_manager(path: &str) -> Result<(), String> {
    robin_notes_utils::shell::show_in_folder(path.to_string());
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn reveal_in_file_manager(_path: &str) -> Result<(), String> {
    Err("当前平台不支持在系统文件管理器中显示".to_string())
}

/// 在桌面系统文件管理器中打开目录（仅桌面 OS 生效）。
#[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
pub fn open_in_external_app(path: &str) -> Result<(), String> {
    robin_notes_utils::shell::open_folder(path.to_string());
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "windows", target_os = "linux")))]
pub fn open_in_external_app(_path: &str) -> Result<(), String> {
    Err("当前平台不支持使用外部应用打开".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capabilities_separate_os_from_layout_defaults() {
        let mac = PlatformCapabilities::from_env(Os::MacOs, Idiom::Desktop);
        assert!(mac.is_desktop_os);
        assert!(mac.supports_multi_window);
        assert!(mac.uses_system_top_menubar);
        assert!(!mac.shows_inline_title_menubar());
        assert_eq!(mac.default_layout(), ResolvedLayout::Desktop);

        let win = PlatformCapabilities::from_env(Os::Windows, Idiom::Desktop);
        assert!(win.supports_multi_window);
        assert!(!win.uses_system_top_menubar);
        assert!(win.shows_inline_title_menubar());
        assert_eq!(win.default_layout(), ResolvedLayout::Desktop);

        let ipad = PlatformCapabilities::from_env(Os::Ios, Idiom::Pad);
        assert!(!ipad.is_desktop_os);
        assert!(ipad.is_tablet_like);
        assert!(!ipad.supports_multi_window);
        assert!(!ipad.supports_always_on_top);
        assert!(ipad.shows_inline_title_menubar());
        assert_eq!(ipad.default_layout(), ResolvedLayout::Desktop);

        let iphone = PlatformCapabilities::from_env(Os::Ios, Idiom::Phone);
        assert!(!iphone.supports_multi_window);
        assert_eq!(iphone.default_layout(), ResolvedLayout::Mobile);
    }
}
