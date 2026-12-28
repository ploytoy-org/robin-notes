//! 7 个跨壳层复用的设置子页内容组件。

use crate::{
    i18n::{AppLanguage, t},
    state::{
        ActivityBarLocation, AppState, AppearanceMode, LayoutMode, MobileExplorerMode,
        MobileNavTabId, SettingsPageId, SidebarSide, ThemeAccent, WorkspaceSettingsDraft,
    },
};
use nsh_components::{
    core::prelude::*,
    theme::{self, theme as app_theme},
    ui,
};

fn section_card(title: impl Into<SharedString>, body: impl IntoElement) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .child(
            text(title.into())
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(|| app_theme().muted_foreground)
                .px_1(),
        )
        .child(
            view()
                .flex_col()
                .rounded(px(14.))
                .bg(|| app_theme().card)
                .border_1()
                .border_color(|| app_theme().border)
                .overflow_hidden()
                .child(body),
        )
}

fn setting_toggle_row(
    title: impl Into<SharedString>,
    subtitle: Option<SharedString>,
    checked: impl Fn() -> bool + Copy + 'static,
    on_toggle: impl Fn(bool) + Copy + 'static,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(|| app_theme().border)
        .child(
            view()
                .flex_1()
                .flex_col()
                .gap(px(2.))
                .child(text(title.into()).text_size(px(14.)))
                .when_some(subtitle, |v, sub| {
                    v.child(
                        text(sub)
                            .text_size(px(12.))
                            .text_color(|| app_theme().muted_foreground),
                    )
                }),
        )
        .child(
            ui::switch()
                .checked(checked)
                .on_change(move |v: &bool| on_toggle(*v)),
        )
}

fn setting_choice_row(
    title: impl Into<SharedString>,
    trailing: impl IntoElement,
) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_3()
        .px_4()
        .py_3()
        .border_b_1()
        .border_color(|| app_theme().border)
        .child(text(title.into()).text_size(px(14.)))
        .child(trailing)
}

/// 根据设置页 ID 渲染共享页面内容。
pub fn render_settings_page(app: AppState, window_id: String, page: SettingsPageId) -> AnyElement {
    match page {
        SettingsPageId::Global => render_global_page(app).into_element(),
        SettingsPageId::Workspace => render_workspace_settings_page(app, window_id).into_element(),
        SettingsPageId::Appearance => render_appearance_page(app).into_element(),
        SettingsPageId::Window => render_window_page(app).into_element(),
        SettingsPageId::MobileNav => render_mobile_nav_page(app).into_element(),
        SettingsPageId::Language => render_language_page(app).into_element(),
        SettingsPageId::About => render_about_page(app).into_element(),
    }
}

fn render_global_page(app: AppState) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        view()
            .flex_col()
            .gap_4()
            .child(section_card(
                t(locale, "应用行为", "Application"),
                view()
                    .flex_col()
                    .child(setting_toggle_row(
                        t(locale, "自动检查更新", "Auto Check Updates"),
                        None,
                        move || app.behavior.with(|b| b.auto_check_update),
                        move |v| app.update_behavior(|b| b.auto_check_update = v),
                    ))
                    .child(setting_toggle_row(
                        t(locale, "自动打开上次工作区", "Auto Open Last Workspace"),
                        None,
                        move || app.behavior.with(|b| b.auto_open_last_workspace),
                        move |v| app.update_behavior(|b| b.auto_open_last_workspace = v),
                    )),
            ))
            .child(section_card(
                t(locale, "界面与文件列表", "Interface"),
                view()
                    .flex_col()
                    .child(setting_toggle_row(
                        t(locale, "文件夹置顶", "Sort Folders First"),
                        None,
                        move || app.ui_prefs.with(|p| p.folders_first),
                        move |v| app.update_ui_prefs(|p| p.folders_first = v),
                    ))
                    .child(setting_choice_row(
                        t(locale, "移动端目录浏览方式", "Mobile Folder View"),
                        view()
                            .flex_row()
                            .gap_2()
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(
                                        if app.ui_prefs.with(|p| {
                                            p.mobile_explorer_mode == MobileExplorerMode::Layered
                                        }) {
                                            ui::ButtonVariant::Default
                                        } else {
                                            ui::ButtonVariant::Secondary
                                        },
                                    )
                                    .on_press(move |_: &ui::PressEvent| {
                                        app.set_mobile_explorer_mode(MobileExplorerMode::Layered);
                                    })
                                    .child(t(locale, "逐层列表", "Layered")),
                            )
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(
                                        if app.ui_prefs.with(|p| {
                                            p.mobile_explorer_mode == MobileExplorerMode::Tree
                                        }) {
                                            ui::ButtonVariant::Default
                                        } else {
                                            ui::ButtonVariant::Secondary
                                        },
                                    )
                                    .on_press(move |_: &ui::PressEvent| {
                                        app.set_mobile_explorer_mode(MobileExplorerMode::Tree);
                                    })
                                    .child(t(locale, "Tree 树形", "Tree")),
                            ),
                    )),
            ))
            .child(section_card(
                t(locale, "编辑器", "Editor"),
                view()
                    .flex_col()
                    .child(setting_toggle_row(
                        t(locale, "自动保存", "Auto Save"),
                        None,
                        move || app.behavior.with(|b| b.auto_save),
                        move |v| app.update_behavior(|b| b.auto_save = v),
                    ))
                    .child(setting_toggle_row(
                        t(locale, "失去焦点时自动保存", "Auto Save on Focus Change"),
                        None,
                        move || app.behavior.with(|b| b.auto_save_focus_change),
                        move |v| app.update_behavior(|b| b.auto_save_focus_change = v),
                    ))
                    .child(setting_toggle_row(
                        t(
                            locale,
                            "按住 Command / Ctrl 点击打开链接",
                            "Require Command / Ctrl to Open Links",
                        ),
                        None,
                        move || app.behavior.with(|b| b.link_open_requires_ctrl),
                        move |v| app.update_behavior(|b| b.link_open_requires_ctrl = v),
                    )),
            ))
    })
}

fn render_workspace_settings_page(app: AppState, window_id: String) -> impl IntoElement {
    let feedback = signal(None::<String>);
    dynamic(move || {
        let locale = app.locale();
        let Some(ws) = app.workspace_for_window(&window_id) else {
            return ui::empty()
                .child(
                    ui::empty_header()
                        .child(ui::empty_title().child(t(
                            locale,
                            "当前窗口尚未打开工作区",
                            "No Workspace Open",
                        )))
                        .child(ui::empty_description().child(t(
                            locale,
                            "请先打开一个工作区后再修改工作区专属设置（.robin/settings.json）。",
                            "Open a workspace first to edit its .robin/settings.json preferences.",
                        ))),
                )
                .into_element();
        };

        let ws_id = ws.id.clone();
        let draft = signal(app.get_workspace_settings(&ws_id));
        let ws_id_save = ws_id.clone();
        let ws_id_reset = ws_id.clone();

        view()
            .flex_col()
            .gap_4()
            .child(
                text(format!(
                    "{} · {}",
                    t(locale, "当前工作区", "Active Workspace"),
                    ws.display_name
                ))
                .text_size(px(13.))
                .text_color(|| app_theme().muted_foreground),
            )
            .child(section_card(
                t(locale, "文件浏览", "File Browsing"),
                setting_toggle_row(
                    t(locale, "遵循 .gitignore", "Respect .gitignore"),
                    None,
                    move || draft.with(|d| d.follow_gitignore),
                    move |v| draft.update(|d| d.follow_gitignore = v),
                ),
            ))
            .child(section_card(
                t(locale, "自定义忽略规则（每行一条）", "Custom Ignore Rules"),
                view().p_3().child(
                    ui::textarea()
                        .value(move || {
                            Some(SharedString::from(draft.with(|d| d.custom_ignore.clone())))
                        })
                        .on_change(move |val: &String| {
                            draft.update(|d| d.custom_ignore = val.clone());
                        }),
                ),
            ))
            .child(section_card(
                t(locale, "上传与附件目录", "Uploads"),
                view()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(
                        view()
                            .flex_col()
                            .gap_1()
                            .child(
                                text(t(locale, "图片目录", "Images Folder"))
                                    .text_size(px(12.))
                                    .text_color(|| app_theme().muted_foreground),
                            )
                            .child(
                                ui::input()
                                    .value(move || {
                                        Some(SharedString::from(
                                            draft.with(|d| d.upload_image_path.clone()),
                                        ))
                                    })
                                    .on_change(move |val: &String| {
                                        draft.update(|d| d.upload_image_path = val.clone());
                                    }),
                            ),
                    )
                    .child(
                        view()
                            .flex_col()
                            .gap_1()
                            .child(
                                text(t(locale, "附件目录", "Attachments Folder"))
                                    .text_size(px(12.))
                                    .text_color(|| app_theme().muted_foreground),
                            )
                            .child(
                                ui::input()
                                    .value(move || {
                                        Some(SharedString::from(
                                            draft.with(|d| d.upload_attachment_path.clone()),
                                        ))
                                    })
                                    .on_change(move |val: &String| {
                                        draft.update(|d| d.upload_attachment_path = val.clone());
                                    }),
                            ),
                    ),
            ))
            .child(section_card(
                t(locale, "历史快照", "History Snapshots"),
                view()
                    .flex_col()
                    .child(setting_choice_row(
                        t(locale, "保留历史快照数量", "Snapshot Retention"),
                        view()
                            .flex_row()
                            .gap_1()
                            .children([3_usize, 5, 10, 20].map(|n| {
                                let active = draft.with(|d| d.history_snapshot_count == n);
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if active {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Secondary
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        draft.update(|d| d.history_snapshot_count = n);
                                    })
                                    .child(format!("{n}"))
                            })),
                    ))
                    .child(setting_choice_row(
                        t(locale, "快照间隔（分钟）", "Snapshot Interval (min)"),
                        view()
                            .flex_row()
                            .gap_1()
                            .children([1_u32, 5, 15, 30].map(|m| {
                                let active =
                                    draft.with(|d| d.history_snapshot_interval_minutes == m);
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if active {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Secondary
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        draft.update(|d| d.history_snapshot_interval_minutes = m);
                                    })
                                    .child(format!("{m}m"))
                            })),
                    )),
            ))
            .child(
                view()
                    .flex_row()
                    .gap_2()
                    .child(
                        ui::button()
                            .on_press(move |_: &ui::PressEvent| {
                                match app
                                    .save_workspace_settings(&ws_id_save, draft.get_untracked())
                                {
                                    Ok(()) => feedback.set(Some(
                                        t(locale, "已保存工作区设置", "Workspace settings saved")
                                            .to_string(),
                                    )),
                                    Err(err) => feedback.set(Some(err)),
                                }
                            })
                            .child(t(locale, "保存更改", "Save Changes")),
                    )
                    .child(
                        ui::button()
                            .variant(ui::ButtonVariant::Destructive)
                            .on_press(move |_: &ui::PressEvent| {
                                let defaults = WorkspaceSettingsDraft::default();
                                draft.set(defaults.clone());
                                let _ = app.save_workspace_settings(&ws_id_reset, defaults);
                                feedback.set(Some(
                                    t(locale, "已恢复默认工作区设置", "Restored defaults")
                                        .to_string(),
                                ));
                            })
                            .child(t(locale, "恢复默认设置", "Restore Defaults")),
                    ),
            )
            .child(dynamic(move || {
                feedback
                    .get()
                    .map(|msg| {
                        text(msg)
                            .text_size(px(12.))
                            .text_color(|| app_theme().primary)
                            .into_element()
                    })
                    .unwrap_or_else(|| view().hidden().into_element())
            }))
            .into_element()
    })
}

fn render_appearance_page(app: AppState) -> impl IntoElement {
    let custom_hex_input = signal(SharedString::from("#2563eb"));
    let hex_error = signal(None::<String>);

    dynamic(move || {
        let locale = app.locale();
        let current_mode = app.ui_prefs.with(|p| p.appearance);
        let current_accent = app.ui_prefs.with(|p| p.accent.clone());
        let current_layout = app.ui_prefs.with(|p| p.layout_mode);

        view()
            .flex_col()
            .gap_4()
            .child(section_card(
                t(locale, "主题模式", "Theme Mode"),
                setting_choice_row(
                    t(locale, "深浅色外观", "Appearance"),
                    view().flex_row().gap_1().children(
                        [
                            AppearanceMode::System,
                            AppearanceMode::Light,
                            AppearanceMode::Dark,
                        ]
                        .map(|mode| {
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(if current_mode == mode {
                                    ui::ButtonVariant::Default
                                } else {
                                    ui::ButtonVariant::Secondary
                                })
                                .on_press(move |_: &ui::PressEvent| {
                                    app.update_ui_prefs(|p| p.appearance = mode);
                                })
                                .child(mode.label(locale))
                        }),
                    ),
                ),
            ))
            .child(section_card(
                t(locale, "强调色主题（9 套预设 + 自定义）", "Accent Theme"),
                view()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(view().flex_row().flex_wrap().gap_2().children(
                        theme::PRESETS.iter().map(|&(key, seed)| {
                            let is_active =
                                matches!(&current_accent, ThemeAccent::Preset(k) if k == key);
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(if is_active {
                                    ui::ButtonVariant::Default
                                } else {
                                    ui::ButtonVariant::Secondary
                                })
                                .on_press(move |_: &ui::PressEvent| {
                                    hex_error.set(None);
                                    app.update_ui_prefs(|p| {
                                        p.accent = ThemeAccent::Preset(key.to_string());
                                    });
                                })
                                .child(
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap_1()
                                        .child(view().size(px(10.)).rounded_full().bg(rgb(seed)))
                                        .child(text(ThemeAccent::preset_label(key, locale))),
                                )
                        }),
                    ))
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::input()
                                    .value(move || Some(custom_hex_input.get()))
                                    .placeholder("#2563eb")
                                    .on_change(move |v: &String| {
                                        custom_hex_input.set(SharedString::from(v.clone()));
                                    }),
                            )
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(ui::ButtonVariant::Secondary)
                                    .on_press(move |_: &ui::PressEvent| {
                                        let raw = custom_hex_input.get_untracked();
                                        if let Some(hex) = ThemeAccent::parse_hex(raw.as_ref()) {
                                            hex_error.set(None);
                                            app.update_ui_prefs(|p| {
                                                p.accent = ThemeAccent::Custom(hex);
                                            });
                                        } else {
                                            hex_error.set(Some(
                                                t(
                                                    locale,
                                                    "请输入 6 位十六进制颜色，如 #2563eb",
                                                    "Enter a 6-digit hex color like #2563eb",
                                                )
                                                .to_string(),
                                            ));
                                        }
                                    })
                                    .child(t(locale, "应用自定义色", "Apply Custom")),
                            ),
                    )
                    .child(dynamic(move || {
                        hex_error
                            .get()
                            .map(|err| {
                                text(err)
                                    .text_size(px(12.))
                                    .text_color(|| app_theme().destructive)
                                    .into_element()
                            })
                            .unwrap_or_else(|| view().hidden().into_element())
                    })),
            ))
            .child(section_card(
                t(locale, "界面布局模式", "Layout Mode"),
                setting_choice_row(
                    t(locale, "切换桌面 / 移动布局", "UI Layout Style"),
                    view().flex_row().flex_wrap().gap_1().children(
                        [LayoutMode::Auto, LayoutMode::Desktop, LayoutMode::Mobile].map(|mode| {
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(if current_layout == mode {
                                    ui::ButtonVariant::Default
                                } else {
                                    ui::ButtonVariant::Secondary
                                })
                                .on_press(move |_: &ui::PressEvent| {
                                    app.set_layout_mode(mode);
                                })
                                .child(mode.label(locale))
                        }),
                    ),
                ),
            ))
    })
}

fn render_window_page(app: AppState) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let zoom = app.ui_prefs.with(|p| p.zoom_percent);
        let ab = app.desktop_layout.with(|l| l.activity_bar);
        let side = app.desktop_layout.with(|l| l.primary_side);

        view()
            .flex_col()
            .gap_4()
            .child(section_card(
                t(locale, "桌面侧边栏与活动栏", "Workbench Sidebars"),
                view()
                    .flex_col()
                    .child(setting_choice_row(
                        t(locale, "主侧栏活动栏位置", "Activity Bar Location"),
                        view().flex_row().gap_1().children(
                            [
                                ActivityBarLocation::Left,
                                ActivityBarLocation::Top,
                                ActivityBarLocation::Hidden,
                            ]
                            .map(|loc| {
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if ab == loc {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Secondary
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        app.set_activity_bar_location(loc);
                                    })
                                    .child(loc.label(locale))
                            }),
                        ),
                    ))
                    .child(setting_choice_row(
                        t(locale, "主侧边栏停靠位置", "Primary Sidebar Side"),
                        view()
                            .flex_row()
                            .gap_1()
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if side == SidebarSide::Left {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Secondary
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        app.update_desktop_layout(|l| {
                                            l.primary_side = SidebarSide::Left;
                                        });
                                    })
                                    .child(t(locale, "左侧", "Left")),
                            )
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if side == SidebarSide::Right {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Secondary
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        app.update_desktop_layout(|l| {
                                            l.primary_side = SidebarSide::Right;
                                        });
                                    })
                                    .child(t(locale, "右侧", "Right")),
                            ),
                    )),
            ))
            .when(app.capabilities.is_desktop_os, |v| {
                v.child(section_card(
                    t(locale, "桌面窗口", "Desktop Window"),
                    view()
                        .flex_col()
                        .child(setting_toggle_row(
                            t(locale, "记住窗口大小", "Remember Window Size"),
                            None,
                            move || app.ui_prefs.with(|p| p.remember_window_size),
                            move |val| app.update_ui_prefs(|p| p.remember_window_size = val),
                        ))
                        .child(setting_choice_row(
                            t(locale, "界面缩放", "Zoom"),
                            view()
                                .flex_row()
                                .items_center()
                                .gap_1()
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Secondary)
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.update_ui_prefs(|p| p.adjust_zoom(-10));
                                        })
                                        .child("-"),
                                )
                                .child(text(format!("{zoom}%")).px_2().text_size(px(13.)))
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Secondary)
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.update_ui_prefs(|p| p.adjust_zoom(10));
                                        })
                                        .child("+"),
                                )
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Ghost)
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.update_ui_prefs(|p| p.zoom_percent = 100);
                                        })
                                        .child(t(locale, "重置", "Reset")),
                                ),
                        )),
                ))
            })
    })
}

fn render_mobile_nav_page(app: AppState) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let nav = app.ui_prefs.with(|p| p.mobile_nav.clone());

        let mut list = view().flex_col();
        for tab in MobileNavTabId::ALL {
            let pinned = nav.is_pinned(tab);
            let locked = tab.is_locked();
            list = list.child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(|| app_theme().border)
                    .child(
                        view()
                            .flex_col()
                            .gap(px(2.))
                            .child(text(tab.label(locale)).text_size(px(14.)))
                            .when(locked, |v| {
                                v.child(
                                    text(t(locale, "核心入口（常驻锁定）", "Core tab (pinned)"))
                                        .text_size(px(12.))
                                        .text_color(|| app_theme().muted_foreground),
                                )
                            }),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .when(pinned, |v| {
                                v.child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Ghost)
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.update_ui_prefs(|p| {
                                                p.mobile_nav.move_tab(tab, -1);
                                            });
                                        })
                                        .child("↑"),
                                )
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Ghost)
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.update_ui_prefs(|p| {
                                                p.mobile_nav.move_tab(tab, 1);
                                            });
                                        })
                                        .child("↓"),
                                )
                            })
                            .child(ui::switch().checked(pinned).disabled(locked).on_change(
                                move |_: &bool| {
                                    app.update_ui_prefs(|p| {
                                        p.mobile_nav.toggle_pinned(tab);
                                    });
                                },
                            )),
                    ),
            );
        }

        view()
            .flex_col()
            .gap_4()
            .child(section_card(
                t(
                    locale,
                    "移动端底部导航栏固定入口（2–5 项）",
                    "Pinned Bottom Tabs (2–5 items)",
                ),
                list,
            ))
            .child(
                text(t(
                    locale,
                    "未固定到底栏的页面入口将自动保留在笔记主页右上角菜单中兜底访问。",
                    "Unpinned entries remain accessible from the top-right menu on the Notes screen.",
                ))
                .text_size(px(12.))
                .text_color(|| app_theme().muted_foreground),
            )
    })
}

fn render_language_page(app: AppState) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let current = app.ui_prefs.with(|p| p.language);
        let mut rows = view().flex_col();
        for lang in [AppLanguage::System, AppLanguage::ZhCn, AppLanguage::EnUs] {
            let active = current == lang;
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
                    .on_press(move || {
                        app.update_ui_prefs(|p| p.language = lang);
                    })
                    .child(text(lang.display_label(locale)).text_size(px(14.)))
                    .child(text(if active { "✓" } else { "" }).text_color(|| app_theme().primary)),
            );
        }
        section_card(t(locale, "界面语言", "Interface Language"), rows)
    })
}

fn render_about_page(app: AppState) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        section_card(
            t(locale, "关于知更笔记", "About Robin Notes"),
            view()
                .flex_col()
                .gap_2()
                .p_4()
                .child(
                    text(app.app_title())
                        .text_size(px(18.))
                        .font_weight(FontWeight::BOLD),
                )
                .child(
                    text(format!("v{} · NSH 0.11 + nsh-components", env!("CARGO_PKG_VERSION")))
                        .text_size(px(13.))
                        .text_color(|| app_theme().muted_foreground),
                )
                .child(
                    text(t(
                        locale,
                        "一只守在本地数字花园里的知更鸟——纯文件系统存储，全 Rust 跨平台原生体验。",
                        "A local-first Markdown notebook built completely in Rust with NSH and nsh-components.",
                    ))
                    .text_size(px(13.))
                    .text_color(|| app_theme().muted_foreground),
                ),
        )
    })
}
