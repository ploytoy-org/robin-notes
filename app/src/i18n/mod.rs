//! 中英双语国际化模型与界面文案辅助。

use serde::{Deserialize, Serialize};

/// 用户选择的语言偏好。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppLanguage {
    #[default]
    System,
    ZhCn,
    EnUs,
}

/// 解析后的实际界面语言。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    Zh,
    En,
}

impl AppLanguage {
    /// 结合系统首选语言解析最终生效语言。
    pub fn resolve(self, system_language: &str) -> Locale {
        match self {
            Self::ZhCn => Locale::Zh,
            Self::EnUs => Locale::En,
            Self::System => {
                let primary = system_language.split(['-', '_']).next().unwrap_or_default();
                if primary.eq_ignore_ascii_case("zh") {
                    Locale::Zh
                } else {
                    Locale::En
                }
            }
        }
    }

    pub fn display_label(self, locale: Locale) -> &'static str {
        match self {
            Self::System => t(locale, "跟随系统", "Follow System"),
            Self::ZhCn => "简体中文",
            Self::EnUs => "English",
        }
    }
}

impl Locale {
    pub fn is_zh(self) -> bool {
        self == Self::Zh
    }
}

/// 简洁的中英双语文案分发。
#[inline]
pub const fn t(locale: Locale, zh: &'static str, en: &'static str) -> &'static str {
    match locale {
        Locale::Zh => zh,
        Locale::En => en,
    }
}

/// 按语言与开发态解析应用名称。
pub fn app_name(locale: Locale, dev: bool) -> &'static str {
    match (locale, dev) {
        (Locale::Zh, true) => "知更笔记-开发",
        (Locale::Zh, false) => "知更笔记",
        (Locale::En, true) => "Robin Notes-dev",
        (Locale::En, false) => "Robin Notes",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_system_and_explicit_languages() {
        for tag in ["zh", "zh-CN", "zh-Hant-TW", "zh_HK", "ZH-hans"] {
            assert_eq!(AppLanguage::System.resolve(tag), Locale::Zh);
        }
        for tag in ["en", "en-US", "ja-JP", "fr", "zhx", ""] {
            assert_eq!(AppLanguage::System.resolve(tag), Locale::En);
        }
        assert_eq!(AppLanguage::ZhCn.resolve("en-US"), Locale::Zh);
        assert_eq!(AppLanguage::EnUs.resolve("zh-CN"), Locale::En);
        assert_eq!(app_name(Locale::Zh, true), "知更笔记-开发");
        assert_eq!(app_name(Locale::Zh, false), "知更笔记");
        assert_eq!(app_name(Locale::En, true), "Robin Notes-dev");
        assert_eq!(app_name(Locale::En, false), "Robin Notes");
    }
}
