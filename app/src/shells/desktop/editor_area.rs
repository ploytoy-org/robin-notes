//! 桌面工作台四向分屏标签区渲染器（主工作台窗口与分离辅助编辑器窗口共享）。
//!
//! 支持：
//! - 递归 `PaneNode::Split` 横向/纵向任意嵌套分屏；
//! - 每个标签组显示文件名、未保存脏点 `●`、关闭拦截（仅当最后一个引用且未保存时弹出保存/放弃/取消确认）、
//!   以及完整标签操作菜单（关闭/关闭其他/关闭右侧/关闭已保存/全部关闭、四向拆分、移动/复制到新窗口、在资源管理器中显示）；
//! - 空主标签组自动展示工作区欢迎页。

use crate::{
    features::{editor_surface::editor_surface, media_viewer::media_viewer},
    i18n::t,
    state::{
        AppState, EditorGroup, EditorViewMode, EntryKind, ModalRequest, PaneNode, SettingsPageId,
        SplitDirection,
    },
};
use nsh_components::{
    core::prelude::*,
    theme::theme as app_theme,
    ui::{self, DropdownItem},
};

fn close_tab_with_dirty_guard(app: AppState, window_id: String, group_id: String, doc_id: String) {
    if !app.is_last_dirty_ref(&doc_id) {
        app.close_tab(&window_id, &group_id, &doc_id);
        return;
    }
    let locale = app.locale();
    let title = app
        .documents
        .with(|d| d.get(&doc_id).map(|s| s.title.clone()))
        .unwrap_or_else(|| doc_id.clone());

    spawn(async move {
        let opts = ui::native_dialog()
            .title(t(locale, "存在未保存的修改", "Unsaved Changes"))
            .description(format!(
                "{}「{title}」{}",
                t(locale, "文档", "Document"),
                t(
                    locale,
                    "有未保存的更改，关闭前是否保存？",
                    "has unsaved changes. Save before closing?"
                )
            ))
            .cancel("cancel", t(locale, "取消", "Cancel"))
            .action("save", t(locale, "保存并关闭", "Save & Close"))
            .destructive("discard", t(locale, "放弃修改", "Discard"));

        if let Ok(ans) = ui::show_native_dialog(opts).await {
            match ans.action.as_deref() {
                Some("save") => {
                    if app.save_document(&doc_id).is_ok() {
                        app.close_tab(&window_id, &group_id, &doc_id);
                    }
                }
                Some("discard") => {
                    app.close_tab(&window_id, &group_id, &doc_id);
                }
                _ => {}
            }
        }
    });
}

fn render_welcome_empty_state(app: AppState, window_id: String) -> AnyElement {
    let locale = app.locale();
    let ws = app.workspace_for_window(&window_id);
    let win_ws = window_id.clone();
    let win_create_ws = window_id.clone();
    let win_settings = window_id.clone();
    let win_new_note = window_id.clone();

    view()
        .flex_1()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4()
        .p_6()
        .bg(|| app_theme().card)
        .child(
            text(match &ws {
                Some(w) => w.display_name.clone(),
                None => t(locale, "尚未打开工作区", "No Workspace Open").to_string(),
            })
            .text_size(px(22.))
            .font_weight(FontWeight::SEMIBOLD),
        )
        .child(
            text(t(
                locale,
                "从左侧资源管理器打开笔记，或直接新建笔记并体验四向分屏与独立辅助窗口。",
                "Open a note from Explorer, or create one to use four-way splits and detached editor windows.",
            ))
            .text_size(px(13.))
            .text_color(|| app_theme().muted_foreground),
        )
        .child(
            view()
                .flex_row()
                .flex_wrap()
                .gap_2()
                .when_some(ws.as_ref().map(|w| w.id.clone()), |v, ws_id| {
                    v.child(
                        ui::button()
                            .on_press(move |_: &ui::PressEvent| {
                                app.open_modal(
                                    win_new_note.clone(),
                                    ModalRequest::CreateEntry {
                                        workspace_id: ws_id.clone(),
                                        parent_dir: String::new(),
                                        is_folder: false,
                                    },
                                );
                            })
                            .child(t(locale, "新建笔记", "New Note")),
                    )
                })
                .child(
                    ui::button()
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move |_: &ui::PressEvent| {
                            app.open_modal(win_ws.clone(), ModalRequest::WorkspaceManager);
                        })
                        .child(t(locale, "工作区管理", "Manage Workspaces")),
                )
                .child(
                    ui::button()
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move |_: &ui::PressEvent| {
                            app.open_modal(win_create_ws.clone(), ModalRequest::CreateWorkspace);
                        })
                        .child(t(locale, "创建工作区", "Create Workspace")),
                )
                .when(app.capabilities.supports_multi_window, |v| {
                    v.child(
                        ui::button()
                            .variant(ui::ButtonVariant::Secondary)
                            .on_press(move |_: &ui::PressEvent| {
                                let _ = app.open_new_workbench_window();
                            })
                            .child(t(locale, "新建空白窗口", "New Window")),
                    )
                })
                .child(
                    ui::button()
                        .variant(ui::ButtonVariant::Ghost)
                        .on_press(move |_: &ui::PressEvent| {
                            app.open_modal(
                                win_settings.clone(),
                                ModalRequest::Settings {
                                    initial_page: SettingsPageId::Global,
                                },
                            );
                        })
                        .child(t(locale, "打开设置", "Settings")),
                ),
        )
        .into_element()
}

fn render_editor_group(
    app: AppState,
    window_id: String,
    group: EditorGroup,
    is_active_group: bool,
    is_aux_window: bool,
) -> AnyElement {
    if group.tabs.is_empty() {
        return render_welcome_empty_state(app, window_id);
    }

    let active_tab = group
        .active_tab
        .clone()
        .or_else(|| group.tabs.first().cloned());

    let tabs_for_header = group.tabs.clone();
    let group_id_for_header = group.id.clone();
    let active_tab_for_header = active_tab.clone();
    let win_for_header = window_id.clone();

    let header = dynamic(move || {
        let locale = app.locale();
        let mut tab_strip = view()
            .flex_row()
            .items_center()
            .gap_1()
            .flex_1()
            .min_w(px(0.))
            .overflow_hidden();

        for doc_id in &tabs_for_header {
            let doc = app.documents.with(|d| d.get(doc_id).cloned());
            let Some(doc) = doc else {
                continue;
            };
            let is_selected = active_tab_for_header.as_deref() == Some(doc_id.as_str());
            let dirty = doc.is_dirty();
            let tab_label = if dirty {
                format!("{} ●", doc.title)
            } else {
                doc.title.clone()
            };

            let win_activate = win_for_header.clone();
            let grp_activate = group_id_for_header.clone();
            let doc_activate = doc_id.clone();

            let win_close = win_for_header.clone();
            let grp_close = group_id_for_header.clone();
            let doc_close = doc_id.clone();

            let win_menu = win_for_header.clone();
            let grp_menu = group_id_for_header.clone();
            let doc_menu = doc_id.clone();
            let ws_reveal = doc.workspace_id.clone();
            let path_reveal = doc.rel_path.clone();

            let mut tab_menu_items = vec![
                DropdownItem::new("tab.close", t(locale, "关闭", "Close")),
                DropdownItem::new("tab.close-others", t(locale, "关闭其他", "Close Others")),
                DropdownItem::new(
                    "tab.close-right",
                    t(locale, "关闭右侧", "Close to the Right"),
                ),
                DropdownItem::new("tab.close-saved", t(locale, "关闭已保存", "Close Saved")),
                DropdownItem::new("tab.close-all", t(locale, "全部关闭", "Close All")),
                DropdownItem::new("tab.split-right", t(locale, "向右拆分", "Split Right")),
                DropdownItem::new("tab.split-down", t(locale, "向下拆分", "Split Down")),
                DropdownItem::new("tab.split-left", t(locale, "向左拆分", "Split Left")),
                DropdownItem::new("tab.split-up", t(locale, "向上拆分", "Split Up")),
            ];
            if app.capabilities.supports_multi_window {
                tab_menu_items.push(DropdownItem::new(
                    "tab.move-window",
                    t(locale, "移动到新窗口", "Move to New Window"),
                ));
                tab_menu_items.push(DropdownItem::new(
                    "tab.copy-window",
                    t(locale, "复制到新窗口", "Copy to New Window"),
                ));
            }
            if !is_aux_window {
                tab_menu_items.push(DropdownItem::new(
                    "tab.reveal",
                    t(locale, "在资源管理器中显示", "Reveal in Explorer"),
                ));
            }

            tab_strip = tab_strip.child(
                view()
                    .flex_row()
                    .items_center()
                    .gap(px(2.))
                    .px_1()
                    .py(px(2.))
                    .min_w(px(0.))
                    .max_w(px(200.))
                    .rounded(px(8.))
                    .bg(move || {
                        if is_selected {
                            app_theme().card
                        } else {
                            app_theme().sidebar
                        }
                    })
                    .border_1()
                    .border_color(move || {
                        if is_selected && is_active_group {
                            app_theme().primary
                        } else {
                            app_theme().border
                        }
                    })
                    .child(
                        view().min_w(px(0.)).overflow_hidden().child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Ghost)
                                .px_1()
                                .on_press(move |_: &ui::PressEvent| {
                                    app.activate_tab(&win_activate, &grp_activate, &doc_activate);
                                })
                                .child(text(tab_label).text_size(px(12.)).truncate()),
                        ),
                    )
                    .child(
                        ui::dropdown()
                            .label("▾")
                            .trigger_arrow(false)
                            .items(tab_menu_items)
                            .on_select(move |action: &SharedString| match action.as_str() {
                                "tab.close" => close_tab_with_dirty_guard(
                                    app,
                                    win_menu.clone(),
                                    grp_menu.clone(),
                                    doc_menu.clone(),
                                ),
                                "tab.close-others" => {
                                    app.close_other_tabs(&win_menu, &grp_menu, &doc_menu);
                                }
                                "tab.close-right" => {
                                    app.close_right_tabs(&win_menu, &grp_menu, &doc_menu);
                                }
                                "tab.close-saved" => {
                                    app.close_saved_tabs(&win_menu, &grp_menu);
                                }
                                "tab.close-all" => {
                                    app.close_all_tabs(&win_menu, &grp_menu);
                                }
                                "tab.split-right" => {
                                    app.split_tab(
                                        &win_menu,
                                        &grp_menu,
                                        &doc_menu,
                                        SplitDirection::Right,
                                    );
                                }
                                "tab.split-down" => {
                                    app.split_tab(
                                        &win_menu,
                                        &grp_menu,
                                        &doc_menu,
                                        SplitDirection::Down,
                                    );
                                }
                                "tab.split-left" => {
                                    app.split_tab(
                                        &win_menu,
                                        &grp_menu,
                                        &doc_menu,
                                        SplitDirection::Left,
                                    );
                                }
                                "tab.split-up" => {
                                    app.split_tab(
                                        &win_menu,
                                        &grp_menu,
                                        &doc_menu,
                                        SplitDirection::Up,
                                    );
                                }
                                "tab.move-window" => {
                                    let _ = app.detach_tab_to_aux_window(
                                        &win_menu, &grp_menu, &doc_menu, true,
                                    );
                                }
                                "tab.copy-window" => {
                                    let _ = app.detach_tab_to_aux_window(
                                        &win_menu, &grp_menu, &doc_menu, false,
                                    );
                                }
                                "tab.reveal" => {
                                    app.reveal_in_explorer(&ws_reveal, &path_reveal);
                                }
                                _ => {}
                            }),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .px_1()
                            .on_press(move |_: &ui::PressEvent| {
                                close_tab_with_dirty_guard(
                                    app,
                                    win_close.clone(),
                                    grp_close.clone(),
                                    doc_close.clone(),
                                );
                            })
                            .child("×"),
                    ),
            );
        }

        let trailing_actions = active_tab_for_header.as_ref().and_then(|active_id| {
            let doc = app.documents.with(|d| d.get(active_id).cloned())?;
            let doc_toggle = active_id.clone();
            let doc_split = active_id.clone();
            let win_split = win_for_header.clone();
            let grp_split = group_id_for_header.clone();
            let mode = doc.view_mode;

            Some(
                view()
                    .flex_row()
                    .items_center()
                    .flex_shrink_0()
                    .gap(px(2.))
                    .when(doc.kind == EntryKind::Markdown, |v| {
                        v.child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Ghost)
                                .px_1()
                                .on_press(move |_: &ui::PressEvent| {
                                    let next = match mode {
                                        EditorViewMode::Preview => EditorViewMode::Source,
                                        EditorViewMode::Source => EditorViewMode::Preview,
                                    };
                                    app.set_document_view_mode(&doc_toggle, next);
                                })
                                .child(match mode {
                                    EditorViewMode::Preview => "⌨",
                                    EditorViewMode::Source => "👁",
                                }),
                        )
                    })
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .px_1()
                            .on_press(move |_: &ui::PressEvent| {
                                app.split_tab(
                                    &win_split,
                                    &grp_split,
                                    &doc_split,
                                    SplitDirection::Right,
                                );
                            })
                            .child("◫"),
                    ),
            )
        });

        view()
            .flex_row()
            .items_center()
            .justify_between()
            .gap_2()
            .px_2()
            .py_1()
            .bg(|| app_theme().sidebar)
            .border_b_1()
            .border_color(|| app_theme().border)
            .child(tab_strip)
            .when_some(trailing_actions, |v, a| v.child(a))
            .into_element()
    });

    let body = match active_tab {
        Some(doc_id) => {
            let kind = app
                .documents
                .with_untracked(|d| d.get(&doc_id).map(|s| s.kind))
                .unwrap_or(EntryKind::Markdown);
            if kind == EntryKind::Image {
                media_viewer(app, doc_id).into_element()
            } else {
                editor_surface(app, doc_id, true).into_element()
            }
        }
        None => render_welcome_empty_state(app, window_id),
    };

    view()
        .flex_1()
        .flex_col()
        .min_w(px(0.))
        .min_h(px(0.))
        .bg(|| app_theme().card)
        .child(header)
        .child(body)
        .into_element()
}

/// 递归渲染任意嵌套的四向分屏 `PaneNode` 树。
pub fn render_pane_node(
    app: AppState,
    window_id: String,
    node: PaneNode,
    active_group_id: String,
    is_aux_window: bool,
) -> AnyElement {
    match node {
        PaneNode::Group(group) => {
            let is_active = group.id == active_group_id;
            render_editor_group(app, window_id, group, is_active, is_aux_window)
        }
        PaneNode::Split {
            axis,
            first,
            second,
        } => {
            let first_el = render_pane_node(
                app,
                window_id.clone(),
                *first,
                active_group_id.clone(),
                is_aux_window,
            );
            let second_el =
                render_pane_node(app, window_id, *second, active_group_id, is_aux_window);
            match axis {
                crate::state::SplitAxis::Horizontal => view()
                    .flex_1()
                    .flex_row()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .child(first_el)
                    .child(view().w(px(1.)).bg(|| app_theme().border))
                    .child(second_el)
                    .into_element(),
                crate::state::SplitAxis::Vertical => view()
                    .flex_1()
                    .flex_col()
                    .min_w(px(0.))
                    .min_h(px(0.))
                    .child(first_el)
                    .child(view().h(px(1.)).bg(|| app_theme().border))
                    .child(second_el)
                    .into_element(),
            }
        }
    }
}

/// 渲染主工作台中央编辑区域（独立响应本窗口的分屏树变化，不牵连侧边栏重建）。
pub fn render_workbench_editor_area(app: AppState, window_id: &str) -> AnyElement {
    let win_id = window_id.to_string();
    dynamic(move || {
        let (tree, active_group) = app.workbench_panes.with(|panes| {
            panes.get(&win_id).cloned().unwrap_or_else(|| {
                let t = PaneNode::default();
                let g = t.first_group_id();
                (t, g)
            })
        });
        render_pane_node(app, win_id.clone(), tree, active_group, false)
    })
    .into_element()
}
