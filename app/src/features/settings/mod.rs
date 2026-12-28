//! 共享设置体系：桌面左侧 Tab 容器 + 移动端分组首页与动态子页。

pub mod config;
pub mod pages;

use crate::{
    features::settings::config::{MobileSettingsSection, SETTINGS_PAGES, find_page_meta},
    i18n::t,
    state::{AppState, SettingsPageId},
};
use nsh_components::{core::prelude::*, theme::theme as app_theme};

/// 桌面设置完整视图（左纵向 Tab + 右滚动子页内容，供原生 `WindowKind::Dialog` 或 iPad `ui::dialog()` 承载）。
pub fn desktop_settings_view(
    app: AppState,
    window_id: String,
    initial_page: SettingsPageId,
) -> impl IntoElement {
    let selected = signal(initial_page);

    view()
        .flex_1()
        .flex_row()
        .min_h(px(460.))
        .bg(|| app_theme().background)
        .text_color(|| app_theme().foreground)
        .child(
            view()
                .w(px(176.))
                .flex_col()
                .gap_1()
                .p_3()
                .bg(|| app_theme().sidebar)
                .border_r_1()
                .border_color(|| app_theme().border)
                .child(dynamic(move || {
                    let locale = app.locale();
                    let active = selected.get();
                    let mut nav = view().flex_col().gap_1();
                    for meta in SETTINGS_PAGES.iter().filter(|p| p.show_in_desktop_tabs) {
                        let page_id = meta.id;
                        let is_active = active == page_id;
                        nav = nav.child(
                            view()
                                .px_3()
                                .py_2()
                                .rounded(px(8.))
                                .cursor(Cursor::Pointer)
                                .bg(move || {
                                    if is_active {
                                        app_theme().secondary
                                    } else {
                                        AdaptiveColor::from(rgba(0x00000000))
                                    }
                                })
                                .on_press(move || selected.set(page_id))
                                .child(
                                    text(meta.title(locale))
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(move || {
                                            if is_active {
                                                app_theme().primary
                                            } else {
                                                app_theme().foreground
                                            }
                                        }),
                                ),
                        );
                    }
                    nav.into_element()
                })),
        )
        .child(scroll().flex_1().child(view().p_5().child(dynamic(move || {
            pages::render_settings_page(app, window_id.clone(), selected.get())
        }))))
}

/// 移动端设置首页（按「通用 / 工作区 / 更多」分组展示，点击进入动态子页面）。
pub fn mobile_settings_home(
    app: AppState,
    window_id: String,
    on_open_page: impl Fn(SettingsPageId) + Copy + 'static,
) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let active_ws_name = app
            .workspace_for_window(&window_id)
            .map(|w| w.display_name)
            .unwrap_or_else(|| t(locale, "未打开", "None").to_string());

        let build_group = |section: MobileSettingsSection, title: String| {
            let mut rows = view().flex_col();
            for meta in SETTINGS_PAGES
                .iter()
                .filter(|p| p.mobile_section == section)
            {
                let id = meta.id;
                rows = rows.child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_3()
                        .border_b_1()
                        .border_color(|| app_theme().border)
                        .cursor(Cursor::Pointer)
                        .on_press(move || on_open_page(id))
                        .child(text(meta.title(locale)).text_size(px(15.)))
                        .child(text("›").text_color(|| app_theme().muted_foreground)),
                );
            }
            view()
                .flex_col()
                .gap_2()
                .child(
                    text(title)
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(|| app_theme().muted_foreground)
                        .px_2(),
                )
                .child(
                    view()
                        .rounded(px(16.))
                        .bg(|| app_theme().card)
                        .border_1()
                        .border_color(|| app_theme().border)
                        .overflow_hidden()
                        .child(rows),
                )
        };

        scroll().flex_1().child(
            view()
                .flex_col()
                .gap_5()
                .p_4()
                .child(build_group(
                    MobileSettingsSection::General,
                    t(locale, "通用", "General").to_string(),
                ))
                .child(build_group(
                    MobileSettingsSection::Workspace,
                    format!("{} - {active_ws_name}", t(locale, "工作区", "Workspace")),
                ))
                .child(build_group(
                    MobileSettingsSection::More,
                    t(locale, "更多", "More").to_string(),
                )),
        )
    })
}

/// 获取设置子页标题。
pub fn settings_page_title(app: AppState, page: SettingsPageId) -> &'static str {
    find_page_meta(page).title(app.locale())
}
