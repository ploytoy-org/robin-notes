//! 共享设置体系：桌面左侧 Tab 容器 + 移动端分组首页与动态子页。

pub mod config;
pub mod pages;

use crate::{
    features::settings::config::{MobileSettingsSection, SETTINGS_PAGES, find_page_meta},
    i18n::t,
    state::{AppState, SettingsPageId},
};
use nsh_components::{
    core::prelude::*,
    theme::theme as app_theme,
    ui::{self, ListAction, ListModel, ListRow, ListSection},
};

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
    page: Signal<Option<SettingsPageId>>,
) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let active_ws_name = app
            .workspace_for_window(&window_id)
            .map(|w| w.display_name)
            .unwrap_or_else(|| t(locale, "未打开", "None").to_string());

        let mut model = ListModel::default();
        for (section, title) in [
            (
                MobileSettingsSection::General,
                t(locale, "通用", "General").to_string(),
            ),
            (
                MobileSettingsSection::Workspace,
                format!("{} - {active_ws_name}", t(locale, "工作区", "Workspace")),
            ),
            (
                MobileSettingsSection::More,
                t(locale, "更多", "More").to_string(),
            ),
        ] {
            let mut group = ListSection::new(&format!("settings-{section:?}"), &title);
            for meta in SETTINGS_PAGES
                .iter()
                .filter(|page| page.mobile_section == section)
            {
                group = group.row(
                    ListRow::new(format!("{:?}", meta.id), meta.title(locale))
                        .symbol(meta.symbol)
                        .navigation(),
                );
            }
            model = model.section(group);
        }
        model.bottom_clearance = 100;
        let model = signal(model);
        // 与原生导航栈保持同步，交互式返回取消时页面仍在栈内。
        effect(move || {
            let opened = page.get().map(|id| format!("{id:?}"));
            if model.with_untracked(|m| m.opened != opened) {
                model.update(|m| m.opened = opened);
            }
        });
        ui::native_list_with_options(
            model,
            false,
            ui::NativeListOptions::default()
                .navigation_page()
                .tint_header(),
            move |row_id, action| {
                if matches!(action, ListAction::Open | ListAction::Press)
                    && let Some(meta) = SETTINGS_PAGES
                        .iter()
                        .find(|page| format!("{:?}", page.id) == row_id)
                {
                    page.set(Some(meta.id));
                }
            },
        )
    })
}

/// 获取设置子页标题。
pub fn settings_page_title(app: AppState, page: SettingsPageId) -> &'static str {
    find_page_meta(page).title(app.locale())
}
