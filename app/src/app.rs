//! Robin Notes 跨平台根界面入口。

use nsh_components::{
    core::prelude::*,
    theme::{self, Appearance, theme as app_theme},
    ui,
};
#[cfg(not(target_arch = "wasm32"))]
use robin_notes_core::config::{app_path, system_locale};

fn app_name(language: &str, dev: bool) -> &'static str {
    let primary = language.split(['-', '_']).next().unwrap_or_default();
    match (primary.eq_ignore_ascii_case("zh"), dev) {
        (true, true) => "知更笔记-开发",
        (true, false) => "知更笔记",
        (false, true) => "Robin Notes Dev",
        (false, false) => "Robin Notes",
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn init_host_environment() {
    // 只传递宿主环境，工作区与设置在需要时按需加载。
    system_locale::init_system_locale(locale().as_str());
    if let Some(data_dir) = data_dir() {
        let mut paths = app_path::resolve_default_paths(data_dir);
        if let Some(cache_dir) = nsh_core::cache_dir() {
            paths.cache_dir = cache_dir.to_string_lossy().into_owned();
        }
        app_path::init_paths(paths);
    }
}

/// 应用根组件。
#[component]
pub fn App() -> impl IntoElement {
    #[cfg(all(debug_assertions, any(target_os = "ios", target_os = "android")))]
    log::info!("Robin Notes Rust UI 已启动");

    #[cfg(not(target_arch = "wasm32"))]
    init_host_environment();

    // 显示名跟随首选界面语言，避免受日期、数字等地区格式影响。
    let dev = app_info().map_or(cfg!(debug_assertions), |info| info.development);
    let name = app_name(locale_settings().languages.first().as_str(), dev);
    let count = signal(0_u32);
    let is_dark = signal(false);

    ui::app_window("main", name.to_owned(), move || {
        view()
            .flex_1()
            .bg(move || app_theme().background)
            .text_color(move || app_theme().foreground)
            .child(
                view().flex_1().p_safe_area().child(
                    view()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .gap_4()
                        .p_6()
                        .child(
                            text(name)
                                .text_size(px(30.0))
                                .text_color(move || app_theme().foreground),
                        )
                        .child(
                            text(move || {
                                format!(
                                    "Robin Notes · NSH 0.11 + nsh-components · Count: {}",
                                    count.get()
                                )
                            })
                            .text_size(px(15.0))
                            .text_color(move || app_theme().muted_foreground),
                        )
                        .child(
                            view()
                                .flex_row()
                                .gap_3()
                                .child(
                                    ui::button()
                                        .on_press(move |_: &ui::PressEvent| {
                                            count.update(|value| *value += 1);
                                        })
                                        .child("Count +1"),
                                )
                                .child(
                                    ui::button()
                                        .variant(ui::ButtonVariant::Secondary)
                                        .on_press(move |_: &ui::PressEvent| {
                                            let next = !is_dark.get();
                                            is_dark.set(next);
                                            theme::set_appearance(if next {
                                                Appearance::Dark
                                            } else {
                                                Appearance::Light
                                            });
                                        })
                                        .child(text(move || {
                                            if is_dark.get() {
                                                "切换浅色"
                                            } else {
                                                "切换深色"
                                            }
                                        })),
                                ),
                        ),
                ),
            )
    })
}

#[cfg(test)]
#[test]
fn localized_app_names() {
    for lang in ["zh", "zh-CN", "zh-Hant-TW", "zh_HK", "ZH-hans"] {
        assert_eq!(app_name(lang, true), "知更笔记-开发");
        assert_eq!(app_name(lang, false), "知更笔记");
    }
    for lang in ["en", "ja-JP", "fr", "zhx", ""] {
        assert_eq!(app_name(lang, true), "Robin Notes Dev");
        assert_eq!(app_name(lang, false), "Robin Notes");
    }
}
