//! 共享工作区目录管理视图（桌面子窗口 / iPad 内置 Dialog / 移动端工作区页共用核心列表逻辑）。

use crate::{
    i18n::t,
    platform,
    state::{
        AppState, ModalRequest, WorkspaceGroupMode, WorkspaceSortMode, format_timestamp_date,
        group_workspaces,
    },
};
use nsh_components::{
    core::{element::spawn, prelude::*},
    theme::theme as app_theme,
    ui::{self, DropdownItem},
};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};

fn current_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 跨端共享工作区管理主体：支持 8 种排序、3 种分组、扫描、多选删除、桌面单窗口归属徽章与「在新窗口中打开」。
pub fn workspace_manager_view(
    app: AppState,
    window_id: String,
    close_on_open: bool,
) -> impl IntoElement {
    let selecting = signal(false);
    let selected_ids = signal(HashSet::<String>::new());
    let scan_notice = signal(None::<String>);

    let win_toolbar = window_id.clone();
    let win_list = window_id.clone();
    let win_footer = window_id;

    view()
        .flex_1()
        .flex_col()
        .min_h(px(420.))
        .bg(|| app_theme().background)
        .text_color(|| app_theme().foreground)
        .child(dynamic(move || {
            let locale = app.locale();
            let sort = app.workspace_sort.get();
            let group = app.workspace_group.get();
            let is_selecting = selecting.get();
            let win_id = win_toolbar.clone();

            let sort_items: Vec<DropdownItem> = WorkspaceSortMode::ALL
                .iter()
                .enumerate()
                .map(|(i, mode)| DropdownItem::new(format!("sort-{i}"), mode.label(locale)).checked(*mode == sort))
                .collect();

            let group_items: Vec<DropdownItem> = WorkspaceGroupMode::ALL
                .iter()
                .enumerate()
                .map(|(i, mode)| DropdownItem::new(format!("group-{i}"), mode.label(locale)).checked(*mode == group))
                .collect();

            let mut bar = view()
                .flex_row()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap_2()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(|| app_theme().border);

            bar = bar
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .when(close_on_open, |v| {
                            v.child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .on_press({
                                        let win_id = win_id.clone();
                                        move |_: &ui::PressEvent| {
                                            app.open_modal(
                                                win_id.clone(),
                                                ModalRequest::CreateWorkspace,
                                            );
                                        }
                                    })
                                    .child(t(locale, "+ 创建工作区", "+ Create Workspace")),
                            )
                        })
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Secondary)
                                .on_press(move |_: &ui::PressEvent| {
                                    match app.scan_managed_workspaces() {
                                        Ok(summary) => scan_notice.set(Some(format!(
                                            "{}: {} / {}: {}",
                                            t(locale, "已扫描", "Scanned"),
                                            summary.scanned_count,
                                            t(locale, "新登记", "Registered"),
                                            summary.registered_count,
                                        ))),
                                        Err(err) => scan_notice.set(Some(err)),
                                    }
                                })
                                .child(t(locale, "扫描工作区", "Scan")),
                        ),
                )
                .child(
                    view()
                        .flex_row()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .child(
                            ui::dropdown()
                                .label(t(locale, "排序方式", "Sort"))
                                .items(sort_items)
                                .on_select(move |id: &SharedString| {
                                    if let Some(idx) = id
                                        .strip_prefix("sort-")
                                        .and_then(|s| s.parse::<usize>().ok())
                                        && let Some(&mode) = WorkspaceSortMode::ALL.get(idx)
                                    {
                                        app.workspace_sort.set(mode);
                                    }
                                }),
                        )
                        .child(
                            ui::dropdown()
                                .label(t(locale, "分组方式", "Group"))
                                .items(group_items)
                                .on_select(move |id: &SharedString| {
                                    if let Some(idx) = id
                                        .strip_prefix("group-")
                                        .and_then(|s| s.parse::<usize>().ok())
                                        && let Some(&mode) = WorkspaceGroupMode::ALL.get(idx)
                                    {
                                        app.workspace_group.set(mode);
                                    }
                                }),
                        )
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(if is_selecting {
                                    ui::ButtonVariant::Default
                                } else {
                                    ui::ButtonVariant::Ghost
                                })
                                .on_press(move |_: &ui::PressEvent| {
                                    let next = !selecting.get_untracked();
                                    selecting.set(next);
                                    if !next {
                                        selected_ids.update(HashSet::clear);
                                    }
                                })
                                .child(if is_selecting {
                                    t(locale, "完成", "Done")
                                } else {
                                    t(locale, "选择", "Select")
                                }),
                        ),
                );
            bar.into_element()
        }))
        .child(dynamic(move || {
            scan_notice
                .get()
                .map(|msg| {
                    view()
                        .px_4()
                        .py_2()
                        .bg(|| app_theme().secondary)
                        .child(text(msg).text_size(px(12.)))
                        .into_element()
                })
                .unwrap_or_else(|| view().hidden().into_element())
        }))
        .child(
            scroll().flex_1().child(dynamic(move || {
                let locale = app.locale();
                let list = app.workspaces.get();
                let sort = app.workspace_sort.get();
                let group = app.workspace_group.get();
                let sections = group_workspaces(&list, sort, group, current_ms(), locale);
                let is_selecting = selecting.get();
                let checked = selected_ids.get();

                if sections.is_empty() {
                    let win_id = win_list.clone();
                    return view()
                        .p_6()
                        .items_center()
                        .child(
                            ui::empty()
                                .child(
                                    ui::empty_header()
                                        .child(ui::empty_title().child(t(
                                            locale,
                                            "还没有工作区",
                                            "No Workspaces Yet",
                                        )))
                                        .child(ui::empty_description().child(t(
                                            locale,
                                            "创建一个新工作区，或扫描已有托管目录开始记录。",
                                            "Create a workspace or scan managed folders to begin.",
                                        ))),
                                )
                                .child(
                                    ui::button()
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.open_modal(
                                                win_id.clone(),
                                                ModalRequest::CreateWorkspace,
                                            );
                                        })
                                        .child(t(locale, "创建工作区", "Create Workspace")),
                                ),
                        )
                        .into_element();
                }

                let mut body = view().flex_col().gap_4().p_4();
                for sec in sections {
                    let mut group_card = view()
                        .flex_col()
                        .rounded(px(14.))
                        .bg(|| app_theme().card)
                        .border_1()
                        .border_color(|| app_theme().border)
                        .overflow_hidden();

                    for ws in sec.items {
                        let ws_id = ws.id.clone();
                        let ws_name = ws.display_name.clone();
                        let ws_path = ws.native_path.clone();
                        let win_id = win_list.clone();
                        let owner = app
                            .ownership
                            .with(|table| table.owner_of(&ws_id).map(str::to_string));
                        let is_current_win = owner.as_deref() == Some(win_id.as_str());
                        let is_other_win = owner.is_some() && !is_current_win;
                        let editable = app.can_edit_workspace(&win_id, &ws_id);
                        let is_checked = checked.contains(&ws_id);

                        let status_badge = if is_current_win {
                            if app.capabilities.supports_multi_window {
                                Some(t(locale, "已打开（当前窗口）", "Open (This Window)"))
                            } else {
                                Some(t(locale, "当前工作区", "Active"))
                            }
                        } else if is_other_win {
                            Some(t(locale, "已打开（其他窗口）", "Open (Other Window)"))
                        } else {
                            None
                        };

                        let mut actions = Vec::new();
                        if app.capabilities.supports_multi_window {
                            actions.push(
                                DropdownItem::new(
                                    "open-new-window",
                                    t(locale, "在新窗口中打开", "Open in New Window"),
                                )
                                .disabled(is_current_win),
                            );
                        }
                        actions.push(DropdownItem::new(
                            "details",
                            t(locale, "查看详情", "View Details"),
                        ));
                        actions.push(
                            DropdownItem::new("edit", t(locale, "编辑工作区", "Edit Workspace"))
                                .disabled(!editable),
                        );
                        actions.push(
                            DropdownItem::new(
                                "relocate",
                                t(locale, "更改存储位置...", "Change Storage Location..."),
                            )
                            .disabled(!editable),
                        );
                        if app.capabilities.supports_reveal_in_file_manager {
                            actions.push(DropdownItem::new(
                                "reveal",
                                t(locale, "打开所在文件夹", "Reveal in Folder"),
                            ));
                        }
                        actions.push(
                            DropdownItem::new("delete", t(locale, "删除工作区", "Remove Workspace"))
                                .destructive(true)
                                .disabled(!editable),
                        );

                        let ws_id_press = ws_id.clone();
                        let win_id_press = win_id.clone();
                        let ws_id_menu = ws_id.clone();
                        let ws_name_menu = ws_name.clone();
                        let ws_path_menu = ws_path.clone();
                        let win_id_menu = win_id.clone();

                        let row = view()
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
                                    .flex_row()
                                    .items_center()
                                    .gap_3()
                                    .cursor(Cursor::Pointer)
                                    .on_press(move || {
                                        if is_selecting {
                                            selected_ids.update(|set| {
                                                if !set.remove(&ws_id_press) {
                                                    set.insert(ws_id_press.clone());
                                                }
                                            });
                                        } else {
                                            let _ = app.open_workspace_in_window(
                                                &win_id_press,
                                                &ws_id_press,
                                            );
                                            if close_on_open {
                                                app.close_modal();
                                            }
                                        }
                                    })
                                    .when(is_selecting, |v| {
                                        v.child(
                                            text(if is_checked { "●" } else { "○" })
                                                .text_size(px(16.))
                                                .text_color(|| app_theme().primary),
                                        )
                                    })
                                    .child(
                                        view()
                                            .flex_1()
                                            .flex_col()
                                            .gap(px(2.))
                                            .child(
                                                text(ws_name.clone())
                                                    .text_size(px(14.))
                                                    .font_weight(FontWeight::SEMIBOLD),
                                            )
                                            .child(
                                                text(format!(
                                                    "{} · {}",
                                                    format_timestamp_date(ws.modified_at, locale),
                                                    ws_path
                                                ))
                                                .text_size(px(12.))
                                                .text_color(|| app_theme().muted_foreground)
                                                .truncate(),
                                            ),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .gap_2()
                                    .when_some(status_badge, |v, badge_text| {
                                        v.child(
                                            ui::badge()
                                                .variant(ui::BadgeVariant::Secondary)
                                                .child(badge_text),
                                        )
                                    })
                                    .when(!is_selecting, |v| {
                                        v.child(
                                            ui::dropdown()
                                                .label("⋯")
                                                .trigger_arrow(false)
                                                .items(actions)
                                                .on_select(move |action: &SharedString| {
                                                    match action.as_str() {
                                                        "open-new-window" => {
                                                            let _ = app
                                                                .open_workspace_in_new_window(
                                                                    &ws_id_menu,
                                                                );
                                                            if close_on_open {
                                                                app.close_modal();
                                                            }
                                                        }
                                                        "details" => {
                                                            app.open_modal(
                                                                win_id_menu.clone(),
                                                                ModalRequest::WorkspaceDetails {
                                                                    workspace_id: ws_id_menu
                                                                        .clone(),
                                                                },
                                                            );
                                                        }
                                                        "edit" => {
                                                            app.open_modal(
                                                                win_id_menu.clone(),
                                                                ModalRequest::EditWorkspace {
                                                                    workspace_id: ws_id_menu
                                                                        .clone(),
                                                                },
                                                            );
                                                        }
                                                        "relocate" => {
                                                            app.open_modal(
                                                                win_id_menu.clone(),
                                                                ModalRequest::RelocateWorkspace {
                                                                    workspace_id: ws_id_menu
                                                                        .clone(),
                                                                },
                                                            );
                                                        }
                                                        "reveal" => {
                                                            let _ = platform::reveal_in_file_manager(
                                                                &ws_path_menu,
                                                            );
                                                        }
                                                        "delete" => {
                                                            let ws_id_del = ws_id_menu.clone();
                                                            let win_id_del = win_id_menu.clone();
                                                            let title = format!(
                                                                "{}「{}」？",
                                                                t(
                                                                    locale,
                                                                    "移除工作区",
                                                                    "Remove Workspace"
                                                                ),
                                                                ws_name_menu
                                                            );
                                                            spawn(async move {
                                                                let opts = ui::native_dialog()
                                                                    .title(title)
                                                                    .description(t(
                                                                        locale,
                                                                        "将从工作区列表中移除该条目（保留磁盘文件）。",
                                                                        "Remove this entry from the workspace list (files on disk are kept).",
                                                                    ))
                                                                    .cancel(
                                                                        "cancel",
                                                                        t(locale, "取消", "Cancel"),
                                                                    )
                                                                    .destructive(
                                                                        "confirm",
                                                                        t(locale, "移除", "Remove"),
                                                                    );
                                                                if let Ok(ans) =
                                                                    ui::show_native_dialog(opts)
                                                                        .await
                                                                    && ans.action.as_deref()
                                                                        == Some("confirm")
                                                                {
                                                                    let _ = app.remove_workspace(
                                                                        &win_id_del,
                                                                        &ws_id_del,
                                                                        false,
                                                                    );
                                                                }
                                                            });
                                                        }
                                                        _ => {}
                                                    }
                                                }),
                                        )
                                    }),
                            );
                        group_card = group_card.child(row);
                    }

                    body = body.child(
                        view()
                            .flex_col()
                            .gap_2()
                            .child(
                                text(sec.title)
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(|| app_theme().muted_foreground)
                                    .px_1(),
                            )
                            .child(group_card),
                    );
                }
                body.into_element()
            })),
        )
        .child(dynamic(move || {
            if !selecting.get() {
                return view().hidden().into_element();
            }
            let locale = app.locale();
            let count = selected_ids.with(HashSet::len);
            let win_id = win_footer.clone();

            view()
                .flex_row()
                .items_center()
                .justify_between()
                .px_4()
                .py_3()
                .bg(|| app_theme().sidebar)
                .border_t_1()
                .border_color(|| app_theme().border)
                .child(text(format!(
                    "{} {count}",
                    t(locale, "已选择", "Selected")
                )))
                .child(
                    ui::button()
                        .size(ui::Size::Sm)
                        .variant(ui::ButtonVariant::Destructive)
                        .disabled(count == 0)
                        .on_press(move |_: &ui::PressEvent| {
                            let ids: Vec<String> =
                                selected_ids.with(|s| s.iter().cloned().collect());
                            for id in ids {
                                let _ = app.remove_workspace(&win_id, &id, false);
                            }
                            selected_ids.update(HashSet::clear);
                            selecting.set(false);
                        })
                        .child(t(locale, "批量移除", "Remove Selected")),
                )
                .into_element()
        }))
}
