//! 桌面工作台 Shell（运行于 PC，亦可在 iPad / Android 平板无缝启用）。

pub mod aux_editor_window;
pub mod editor_area;
pub mod menu_model;
pub mod panels;
pub mod title_bar;

use crate::{
    i18n::t,
    state::{
        ActivityBarLocation, AppState, ModalRequest, SettingsPageId, SidebarSide, SidebarSlot,
    },
};
use nsh_components::{core::prelude::*, theme::theme as app_theme, ui};

fn render_primary_sidebar(app: AppState, window_id: &str) -> AnyElement {
    let layout = app.desktop_layout.get();
    if !layout.primary_visible {
        return view().hidden().into_element();
    }
    let locale = app.locale();
    let win_ws = window_id.to_string();
    let win_set = window_id.to_string();
    let active_panel = layout.active_primary;

    let activity_vertical = if layout.activity_bar == ActivityBarLocation::Left {
        let mut top_btns = view().flex_col().items_center().gap_1();
        for &panel in &layout.primary_panels {
            let is_active = active_panel == Some(panel);
            top_btns = top_btns.child(
                ui::button()
                    .size(ui::Size::Sm)
                    .variant(if is_active {
                        ui::ButtonVariant::Default
                    } else {
                        ui::ButtonVariant::Ghost
                    })
                    .on_press(move |_: &ui::PressEvent| {
                        app.update_desktop_layout(|l| l.activate_panel(panel));
                    })
                    .child(panel.short_label(locale)),
            );
        }

        let bar = view()
            .w(px(64.))
            .flex_col()
            .items_center()
            .justify_between()
            .px_1()
            .py_2()
            .bg(|| app_theme().sidebar)
            .when(layout.primary_side == SidebarSide::Left, |v| {
                v.border_r_1().border_color(|| app_theme().border)
            })
            .when(layout.primary_side == SidebarSide::Right, |v| {
                v.border_l_1().border_color(|| app_theme().border)
            })
            .child(top_btns)
            .child(
                view()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.open_modal(win_ws.clone(), ModalRequest::WorkspaceManager);
                            })
                            .child("📚"),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.open_modal(
                                    win_set.clone(),
                                    ModalRequest::Settings {
                                        initial_page: SettingsPageId::Global,
                                    },
                                );
                            })
                            .child("⚙"),
                    ),
            );
        Some(bar)
    } else {
        None
    };

    let win_ws_top = window_id.to_string();
    let win_set_top = window_id.to_string();
    let top_activity_strip = if layout.activity_bar == ActivityBarLocation::Top {
        let mut strip = view().flex_row().items_center().gap_1();
        for &panel in &layout.primary_panels {
            let is_active = active_panel == Some(panel);
            strip = strip.child(
                ui::button()
                    .size(ui::Size::Sm)
                    .variant(if is_active {
                        ui::ButtonVariant::Default
                    } else {
                        ui::ButtonVariant::Ghost
                    })
                    .on_press(move |_: &ui::PressEvent| {
                        app.update_desktop_layout(|l| l.active_primary = Some(panel));
                    })
                    .child(panel.short_label(locale)),
            );
        }
        Some(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_2()
                .py_1()
                .bg(|| app_theme().sidebar)
                .border_b_1()
                .border_color(|| app_theme().border)
                .child(strip)
                .child(
                    view()
                        .flex_row()
                        .gap_1()
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Ghost)
                                .on_press(move |_: &ui::PressEvent| {
                                    app.open_modal(
                                        win_ws_top.clone(),
                                        ModalRequest::WorkspaceManager,
                                    );
                                })
                                .child("📚"),
                        )
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Ghost)
                                .on_press(move |_: &ui::PressEvent| {
                                    app.open_modal(
                                        win_set_top.clone(),
                                        ModalRequest::Settings {
                                            initial_page: SettingsPageId::Global,
                                        },
                                    );
                                })
                                .child("⚙"),
                        ),
                ),
        )
    } else {
        None
    };

    let mut pane = view()
        .w(px(layout.primary_width))
        .flex_col()
        .bg(|| app_theme().background)
        .when(layout.primary_side == SidebarSide::Left, |v| {
            v.border_r_1().border_color(|| app_theme().border)
        })
        .when(layout.primary_side == SidebarSide::Right, |v| {
            v.border_l_1().border_color(|| app_theme().border)
        })
        .when_some(top_activity_strip, |v, bar| v.child(bar));

    if let Some(panel) = active_panel {
        pane = pane
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(|| app_theme().border)
                    .child(
                        text(panel.title(locale))
                            .text_size(px(12.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(|| app_theme().muted_foreground),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.move_panel_to_slot(panel, SidebarSlot::Secondary);
                            })
                            .child(t(locale, "移至辅栏", "To Secondary")),
                    ),
            )
            .child(
                scroll()
                    .flex_1()
                    .child(panels::render_panel_content(app, window_id, panel)),
            );
    } else {
        pane = pane.child(
            view().p_4().child(
                text(t(locale, "主侧栏暂无面板", "No panels in primary sidebar"))
                    .text_size(px(12.))
                    .text_color(|| app_theme().muted_foreground),
            ),
        );
    }

    let mut container = view().flex_row().h_full();
    if layout.primary_side == SidebarSide::Left {
        container = container
            .when_some(activity_vertical, |v, bar| v.child(bar))
            .child(pane);
    } else {
        container = container
            .child(pane)
            .when_some(activity_vertical, |v, bar| v.child(bar));
    }
    container.into_element()
}

/// 辅助侧边栏（严格对齐 VS Code 图 1：无外侧竖条，顶部水平 Tab 切换头 + 移回主栏 + ✕ 关闭）。
fn render_secondary_sidebar(app: AppState, window_id: &str) -> AnyElement {
    let layout = app.desktop_layout.get();
    if !layout.secondary_visible {
        return view().hidden().into_element();
    }
    let locale = app.locale();
    let active_panel = layout.active_secondary;

    let mut tabs_row = view().flex_row().items_center().gap_1();
    for &panel in &layout.secondary_panels {
        let is_active = active_panel == Some(panel);
        tabs_row = tabs_row.child(
            ui::button()
                .size(ui::Size::Sm)
                .variant(if is_active {
                    ui::ButtonVariant::Secondary
                } else {
                    ui::ButtonVariant::Ghost
                })
                .on_press(move |_: &ui::PressEvent| {
                    app.update_desktop_layout(|l| l.active_secondary = Some(panel));
                })
                .child(panel.short_label(locale)),
        );
    }

    let header = view()
        .flex_row()
        .items_center()
        .justify_between()
        .px_2()
        .py_1()
        .bg(|| app_theme().sidebar)
        .border_b_1()
        .border_color(|| app_theme().border)
        .child(tabs_row)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .when_some(active_panel, |v, panel| {
                    v.child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.move_panel_to_slot(panel, SidebarSlot::Primary);
                            })
                            .child(t(locale, "移回主栏", "To Primary")),
                    )
                })
                .child(
                    ui::button()
                        .size(ui::Size::Sm)
                        .variant(ui::ButtonVariant::Ghost)
                        .on_press(move |_: &ui::PressEvent| app.toggle_secondary_sidebar())
                        .child("✕"),
                ),
        );

    let mut pane = view()
        .w(px(layout.secondary_width))
        .flex_col()
        .bg(|| app_theme().background)
        .when(layout.primary_side == SidebarSide::Left, |v| {
            v.border_l_1().border_color(|| app_theme().border)
        })
        .when(layout.primary_side == SidebarSide::Right, |v| {
            v.border_r_1().border_color(|| app_theme().border)
        })
        .child(header);

    if let Some(panel) = active_panel {
        pane = pane.child(
            scroll()
                .flex_1()
                .child(panels::render_panel_content(app, window_id, panel)),
        );
    } else {
        pane = pane.child(
            view().p_4().child(
                text(t(
                    locale,
                    "辅助侧栏暂无面板",
                    "No panels in secondary sidebar",
                ))
                .text_size(px(12.))
                .text_color(|| app_theme().muted_foreground),
            ),
        );
    }

    pane.into_element()
}

/// 桌面工作台主视图（供 PC 多窗口与 iPad 桌面布局模式共用）。
pub fn desktop_workbench(app: AppState, window_id: String) -> impl IntoElement {
    let win_body = window_id.clone();
    let win_status = window_id.clone();
    let side_sig = computed(move || app.desktop_layout.with(|l| l.primary_side));

    view()
        .flex_1()
        .flex_col()
        .bg(|| app_theme().background)
        .text_color(|| app_theme().foreground)
        .when(!app.capabilities.is_desktop_os, |v| v.p_safe_area())
        .child(title_bar::workbench_title_bar(app, window_id))
        .child(dynamic(move || {
            let side = side_sig.get();
            let win_p = win_body.clone();
            let win_c = win_body.clone();
            let win_s = win_body.clone();

            let primary = dynamic(move || render_primary_sidebar(app, &win_p));
            let center = editor_area::render_workbench_editor_area(app, &win_c);
            let secondary = dynamic(move || render_secondary_sidebar(app, &win_s));

            let row = view().flex_1().flex_row().min_h(px(0.));
            if side == SidebarSide::Left {
                row.child(primary).child(center).child(secondary)
            } else {
                row.child(secondary).child(center).child(primary)
            }
            .into_element()
        }))
        .child(dynamic(move || {
            let locale = app.locale();
            let ws_name = app
                .workspace_for_window(&win_status)
                .map(|w| w.display_name)
                .unwrap_or_else(|| t(locale, "空白窗口", "Empty Window").to_string());
            let win_count = app.windows.with(Vec::len);
            let active_doc = app.active_document_for_window(&win_status);
            let banner = app.status_banner.get();

            let right_text = if let Some(doc) = active_doc {
                let st = doc.stats();
                format!(
                    "{} · {} {}, {} {} · {} {}",
                    if doc.is_dirty() {
                        t(locale, "● 未保存", "● Unsaved")
                    } else {
                        t(locale, "已保存", "Saved")
                    },
                    t(locale, "行", "Ln"),
                    st.cursor_line,
                    t(locale, "列", "Col"),
                    st.cursor_col,
                    st.chars,
                    t(locale, "个字符", "chars")
                )
            } else {
                banner.unwrap_or_else(|| t(locale, "就绪", "Ready").to_string())
            };

            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_3()
                .py_1()
                .bg(|| app_theme().sidebar)
                .border_t_1()
                .border_color(|| app_theme().border)
                .child(
                    text(format!(
                        "{}: {ws_name} · {}: {win_count}",
                        t(locale, "工作区", "Workspace"),
                        t(locale, "窗口数", "Windows")
                    ))
                    .text_size(px(12.))
                    .text_color(|| app_theme().muted_foreground),
                )
                .child(
                    text(right_text)
                        .text_size(px(12.))
                        .text_color(|| app_theme().muted_foreground),
                )
                .into_element()
        }))
}
