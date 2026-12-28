//! VS Code 式单行一体化自定义顶栏：
//! - 左侧：macOS 自动避让原生红绿灯；Windows / Linux / iPad 桌面布局渲染内联标题菜单条；
//! - 正中：居中窗口标题（空白处可拖拽窗口与双击最大化）；
//! - 右侧：主/辅侧栏一键显隐按钮 `[◧] [◨]` + 桌面 OS 窗口置顶按钮 `[📌]`（Windows 自动避让 `— □ ✕`）。

use crate::{
    i18n::t,
    shells::desktop::menu_model::{build_title_menu_sections, dispatch_menu_action},
    state::{AppState, SidebarSide},
};
use nsh_components::{core::prelude::*, theme::theme as app_theme, ui};

pub fn workbench_title_bar(app: AppState, window_id: String) -> impl IntoElement {
    let win_for_menu = window_id.clone();
    let win_for_title = window_id.clone();
    let win_for_pin = window_id.clone();

    let leading = view().flex_row().items_center().gap_1().when(
        app.capabilities.shows_inline_title_menubar(),
        |v| {
            let win_id_sections = win_for_menu.clone();
            let win_id_select = win_for_menu.clone();
            v.child(
                ui::title_menu_bar()
                    .sections(move || build_title_menu_sections(app, &win_id_sections))
                    .on_select(move |action_id: &SharedString| {
                        dispatch_menu_action(app, &win_id_select, action_id.as_ref());
                    }),
            )
        },
    );

    let center = text(move || app.window_title(&win_for_title))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(|| app_theme().foreground)
        .truncate();

    let trailing = dynamic(move || {
        let locale = app.locale();
        let layout = app.desktop_layout.get();
        let left_is_primary = layout.primary_side == SidebarSide::Left;
        let left_active = if left_is_primary {
            layout.primary_visible
        } else {
            layout.secondary_visible
        };
        let right_active = if left_is_primary {
            layout.secondary_visible
        } else {
            layout.primary_visible
        };
        let win_pin_read = win_for_pin.clone();
        let win_pin_click = win_for_pin.clone();
        let is_pinned = app.windows.with(|wins| {
            wins.iter()
                .find(|w| w.id == win_pin_read)
                .is_some_and(|w| w.always_on_top)
        });

        view()
            .flex_row()
            .items_center()
            .gap_1()
            .child(
                ui::button()
                    .size(ui::Size::Sm)
                    .variant(if left_active {
                        ui::ButtonVariant::Secondary
                    } else {
                        ui::ButtonVariant::Ghost
                    })
                    .on_press(move |_: &ui::PressEvent| {
                        if left_is_primary {
                            app.toggle_primary_sidebar();
                        } else {
                            app.toggle_secondary_sidebar();
                        }
                    })
                    .child(t(locale, "◧", "◧")),
            )
            .child(
                ui::button()
                    .size(ui::Size::Sm)
                    .variant(if right_active {
                        ui::ButtonVariant::Secondary
                    } else {
                        ui::ButtonVariant::Ghost
                    })
                    .on_press(move |_: &ui::PressEvent| {
                        if left_is_primary {
                            app.toggle_secondary_sidebar();
                        } else {
                            app.toggle_primary_sidebar();
                        }
                    })
                    .child(t(locale, "◨", "◨")),
            )
            .when(app.capabilities.supports_always_on_top, |v| {
                v.child(
                    ui::button()
                        .size(ui::Size::Sm)
                        .variant(if is_pinned {
                            ui::ButtonVariant::Default
                        } else {
                            ui::ButtonVariant::Ghost
                        })
                        .on_press(move |_: &ui::PressEvent| {
                            app.toggle_window_always_on_top(&win_pin_click);
                        })
                        .child("📌"),
                )
            })
            .into_element()
    });

    ui::title_bar()
        .height(px(38.))
        .leading(leading)
        .center(center)
        .trailing(trailing)
}
