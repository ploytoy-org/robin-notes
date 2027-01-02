//! 共享工作区目录管理视图（桌面子窗口 / iPad 内置 Dialog / 移动端工作区页共用核心列表逻辑）。

use crate::{
    i18n::t,
    platform,
    state::{
        AppState, ModalRequest, WorkspaceGroupMode, WorkspaceSectionGroup, WorkspaceSortMode,
        group_workspaces,
    },
};
use nsh_components::{
    core::{element::spawn, prelude::*},
    theme::theme as app_theme,
    ui::{self, DropdownItem, ListAction, ListModel, ListRow, ListSection},
};
use std::collections::{BTreeSet, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

fn current_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

/// 将已排序分组映射为移动工作区原生列表模型。
fn mobile_workspace_list_model(
    sections: &[WorkspaceSectionGroup],
    sort: WorkspaceSortMode,
    current_workspace_id: Option<&str>,
    selected_ids: &HashSet<String>,
    editing: bool,
    locale: crate::i18n::Locale,
) -> ListModel {
    let now = chrono::Local::now();
    let mut model = ListModel {
        cards: true,
        bottom_clearance: 100,
        editing,
        selected: selected_ids.iter().cloned().collect::<BTreeSet<_>>(),
        ..ListModel::default()
    };
    for section in sections {
        let mut list_section = ListSection::new(&section.key, &section.title);
        for workspace in &section.items {
            let is_current = current_workspace_id == Some(workspace.id.as_str());
            let status = is_current.then(|| t(locale, "当前工作区", "Current Workspace"));
            let time_label = sort.workspace_subtitle_at(workspace, now, locale);
            let subtitle = status.map_or_else(
                || time_label.clone(),
                |status| format!("{status} · {time_label}"),
            );
            list_section = list_section.row(
                ListRow::new(workspace.id.clone(), workspace.display_name.clone())
                    .subtitle(&subtitle)
                    .symbol(match workspace.storage_kind {
                        crate::state::StorageKind::Managed => "internaldrive",
                        crate::state::StorageKind::External => "folder",
                    })
                    .checked(is_current)
                    .selectable(true)
                    .menu_items([
                        DropdownItem::section(
                            "",
                            [
                                DropdownItem::new("details", t(locale, "查看详情", "View Details"))
                                    .icon("info.circle"),
                                DropdownItem::new(
                                    "edit",
                                    t(locale, "编辑工作区", "Edit Workspace"),
                                )
                                .icon("pencil"),
                            ],
                        ),
                        DropdownItem::section(
                            "",
                            [
                                DropdownItem::new(
                                    "relocate",
                                    t(locale, "更改存储位置...", "Change Storage Location..."),
                                )
                                .icon("folder"),
                                DropdownItem::new(
                                    "rebind",
                                    t(locale, "重新定位工作区", "Locate Workspace"),
                                )
                                .icon("magnifyingglass"),
                            ],
                        ),
                        DropdownItem::new("remove", t(locale, "删除工作区", "Remove Workspace"))
                            .icon("trash")
                            .destructive(true),
                    ]),
            );
        }
        model = model.section(list_section);
    }
    model
}

/// 跨端共享工作区管理主体：支持 8 种排序、3 种分组、扫描、多选删除、桌面单窗口归属徽章与「在新窗口中打开」。
pub fn workspace_manager_view(
    app: AppState,
    window_id: String,
    close_on_open: bool,
    selecting: Signal<bool>,
) -> impl IntoElement {
    let selected_ids = signal(HashSet::<String>::new());
    let scan_notice = signal(None::<String>);

    let win_toolbar = window_id.clone();
    let win_list = window_id.clone();
    let win_create = window_id.clone();
    let mobile = app.resolved_layout() == platform::ResolvedLayout::Mobile && !close_on_open;
    let win_footer = window_id.clone();

    let body=view().relative()
        .flex_1()
        .flex_col()
        .min_h(px(420.))
        .when(mobile, |v| v.bg(crate::shells::mobile::mobile_grouped_bg))
        .when(!mobile, |v| v.bg(|| app_theme().background))
        .text_color(|| app_theme().foreground)
        .child(dynamic(move || {
            let locale = app.locale();
            if mobile{return view().hidden().into_element();}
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
                .map(|(i, mode)| {
                    DropdownItem::new(format!("group-{i}"), mode.label(locale))
                        .checked(*mode == sort.effective_group_mode(group))
                })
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
                                        app.set_workspace_sort(mode);
                                    }
                                }),
                        )
                        .child(
                            ui::dropdown()
                                .label(t(locale, "分组方式", "Group"))
                                .disabled(sort.is_title_sort())
                                .items(group_items)
                                .on_select(move |id: &SharedString| {
                                    if let Some(idx) = id
                                        .strip_prefix("group-")
                                        .and_then(|s| s.parse::<usize>().ok())
                                        && let Some(&mode) = WorkspaceGroupMode::ALL.get(idx)
                                    {
                                        app.set_workspace_group(mode);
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
            view().flex_1().child(dynamic(move || {
                if app.resolved_layout() == platform::ResolvedLayout::Mobile {
                    let is_empty = app.workspaces.with(Vec::is_empty);
                    if is_empty {
                        let locale = app.locale();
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
                                        ui::button().on_press(move |_: &ui::PressEvent| {
                                            app.open_modal(
                                                win_id.clone(),
                                                ModalRequest::CreateWorkspace,
                                            );
                                        }).child(t(locale, "创建工作区", "Create Workspace")),
                                    ),
                            )
                            .into_element();
                    }
                    // 移动端工作区列表保持稳定挂载，通过 effect 原地更新模型，保证下拉刷新动画连续不中断。
                    let model = signal(ListModel::default());
                    let win_effect = win_list.clone();
                    effect(move || {
                        let locale = app.locale();
                        let list = app.workspaces.get();
                        let sort = app.workspace_sort.get();
                        let effective_group = sort.effective_group_mode(app.workspace_group.get());
                        let sections =
                            group_workspaces(&list, sort, effective_group, current_ms(), locale);
                        let current_id = app
                            .workspace_for_window(&win_effect)
                            .map(|workspace| workspace.id);
                        let editing = selecting.get();
                        let ids = selected_ids.get();
                        model.set(mobile_workspace_list_model(
                            &sections,
                            sort,
                            current_id.as_deref(),
                            &ids,
                            editing,
                            locale,
                        ));
                    });
                    let win_id = signal(SharedString::from(win_list.clone()));
                    return ui::native_list_with_options(
                            model,
                            false,
                            ui::NativeListOptions::default()
                                .navigation_page()
                                .tint_header()
                                .on_refresh(move || async move {
                                    crate::shells::mobile::run_pull_to_refresh(move || {
                                        app.refresh_workspaces();
                                    })
                                    .await;
                                })
                                .on_exit_edit(move || {
                                    selecting.set(false);
                                    selected_ids.update(HashSet::clear);
                                }),
                            move |row_id, action| {
                                let locale = app.locale();
                                match action {
                                ListAction::Open | ListAction::Press => {
                                    let current_win = win_id.get_untracked();
                                    let _ = app.open_workspace_in_window(&current_win, row_id);
                                    if close_on_open {
                                        app.close_modal();
                                    }
                                }
                                ListAction::Select(checked) => {
                                    selected_ids.update(|ids| {
                                        if checked {
                                            ids.insert(row_id.to_string());
                                        } else {
                                            ids.remove(row_id);
                                        }
                                    });
                                }
                                ListAction::Menu(action) => {
                                    let current_win = win_id.get_untracked();
                                    let Some(workspace) = app.workspaces.with_untracked(|items| {
                                        items.iter().find(|item| item.id == row_id).cloned()
                                    }) else { return };
                                    match action.as_str() {
                                        "details" => {
                                            app.open_modal(
                                                current_win.to_string(),
                                                ModalRequest::WorkspaceDetails {
                                                    workspace_id: row_id.to_string(),
                                                },
                                            );
                                        }
                                        "edit" if app.can_edit_workspace(&current_win, row_id) => {
                                            app.open_modal(
                                                current_win.to_string(),
                                                ModalRequest::EditWorkspace {
                                                    workspace_id: row_id.to_string(),
                                                },
                                            );
                                        }
                                        "relocate"
                                            if app.can_edit_workspace(&current_win, row_id) =>
                                        {
                                            app.open_modal(
                                                current_win.to_string(),
                                                ModalRequest::RelocateWorkspace {
                                                    workspace_id: row_id.to_string(),
                                                },
                                            );
                                        }
                                        "rebind"
                                            if app.can_edit_workspace(&current_win, row_id) =>
                                        {
                                            app.open_modal(
                                                current_win.to_string(),
                                                ModalRequest::RebindWorkspace {
                                                    workspace_id: row_id.into(),
                                                },
                                            );
                                        }
                                        "remove"
                                            if app.can_edit_workspace(&current_win, row_id) =>
                                        {
                                            let title = format!(
                                                "{}「{}」？",
                                                t(locale, "移除工作区", "Remove Workspace"),
                                                workspace.display_name
                                            );
                                            let workspace_id = row_id.to_string();
                                            let app = app;
                                            let win_id = current_win.to_string();
                                            spawn(async move {
                                                let opts = ui::native_dialog()
                                                    .title(title)
                                                    .description(t(
                                                        locale,
                                                        "将从工作区列表中移除该条目（保留磁盘文件）。",
                                                        "Remove this entry from the workspace list (files on disk are kept).",
                                                    ))
                                                    .cancel("cancel", t(locale, "取消", "Cancel"))
                                                    .destructive("confirm", t(locale, "移除", "Remove"));
                                                if let Ok(answer) = ui::show_native_dialog(opts).await
                                                    && answer.action.as_deref() == Some("confirm")
                                                {
                                                    let _ = app.remove_workspace(
                                                        &win_id,
                                                        &workspace_id,
                                                        false,
                                                    );
                                                }
                                            });
                                        }
                                        _ => {}
                                    }
                                }
                                _ => {}
                            }},
                        ).into_element();
                }

                let locale = app.locale();
                let list = app.workspaces.get();
                let sort = app.workspace_sort.get();
                let effective_group = sort.effective_group_mode(app.workspace_group.get());
                let sections = group_workspaces(&list, sort, effective_group, current_ms(), locale);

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

                        let mut primary_actions = Vec::new();
                        if app.capabilities.supports_multi_window {
                            primary_actions.push(
                                DropdownItem::new(
                                    "open-new-window",
                                    t(locale, "在新窗口中打开", "Open in New Window"),
                                )
                                .disabled(is_current_win),
                            );
                        }
                        primary_actions.push(DropdownItem::new(
                            "details",
                            t(locale, "查看详情", "View Details"),
                        ));
                        primary_actions.push(
                            DropdownItem::new("edit", t(locale, "编辑工作区", "Edit Workspace"))
                                .disabled(!editable),
                        );

                        let mut storage_actions = vec![
                            DropdownItem::new(
                                "relocate",
                                t(locale, "更改存储位置...", "Change Storage Location..."),
                            )
                            .disabled(!editable),
                        ];
                        if app.capabilities.supports_reveal_in_file_manager {
                            storage_actions.push(DropdownItem::new(
                                "reveal",
                                t(locale, "打开所在文件夹", "Reveal in Folder"),
                            ));
                        }

                        let actions = vec![
                            DropdownItem::section("", primary_actions),
                            DropdownItem::section("", storage_actions),
                            DropdownItem::new("delete", t(locale, "删除工作区", "Remove Workspace"))
                                .destructive(true)
                                .disabled(!editable),
                        ];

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
                                                    sort.workspace_subtitle(&ws, locale),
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
                scroll().flex_1().child(body).into_element()
            })),
        )
        .child(dynamic(move || {
            if !selecting.get() {
                return view().hidden().into_element();
            }
            let locale = app.locale();
            if mobile {
                return workspace_selection_actions(app,win_footer.clone(),selecting,selected_ids);
            }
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
        }));
    if !mobile {
        return body.into_element();
    }
    use nsh_components::{
        base::nav_stack,
        core::element::{desktop::MenuItem as Menu, header::HeaderItem},
    };
    let l = app.locale();
    let win_create_android = win_create.clone();
    nav_stack()
        .flex_1()
        .child(
            crate::shells::mobile::styled_mobile_nav_page()
                .header_title_align(nsh_components::core::HeaderTitleAlign::Center)
                .title(move || {
                    SharedString::from(crate::shells::mobile::selection_title(
                        l,
                        t(l, "工作区", "Workspaces"),
                        selected_ids.with(HashSet::len),
                    ))
                })
                .header_large_title(move || !selecting.get())
                .header_transparent(true)
                .header_background_on_scroll(true)
                .header_left_items(move || {
                    if !selecting.get() {
                        let win = win_create.clone();
                        return vec![HeaderItem::symbol("plus").on_press(move || {
                            app.open_modal(win.clone(), ModalRequest::CreateWorkspace)
                        })];
                    }
                    let ids = app
                        .workspaces
                        .with(|list| list.iter().map(|w| w.id.clone()).collect::<HashSet<_>>());
                    let all = !ids.is_empty() && selected_ids.with(|set| set == &ids);
                    vec![
                        HeaderItem::new(if all {
                            t(l, "取消全选", "Deselect All")
                        } else {
                            t(l, "全选", "Select All")
                        })
                        .disabled(ids.is_empty())
                        .on_press(move || {
                            selected_ids.set(if all { HashSet::new() } else { ids.clone() })
                        }),
                    ]
                })
                .header_right_items(move || {
                    if selecting.get() {
                        return vec![HeaderItem::new(t(l, "完成", "Done")).on_press(move || {
                            selecting.set(false);
                            selected_ids.update(HashSet::clear);
                        })];
                    }
                    let sort = app.workspace_sort.get();
                    let group = app.workspace_group.get();
                    vec![HeaderItem::symbol("ellipsis").menu([
                        Menu::new(t(l, "选择", "Select")).on_select(move || selecting.set(true)),
                        Menu::new(t(l, "扫描工作区", "Scan")).on_select(move || {
                            let result = app.scan_managed_workspaces();
                            let message = result
                                .map(|r| {
                                    format!(
                                        "{} {} · {} {}",
                                        t(l, "已扫描", "Scanned"),
                                        r.scanned_count,
                                        t(l, "新登记", "Registered"),
                                        r.registered_count
                                    )
                                })
                                .unwrap_or_else(|e| e);
                            spawn(async move {
                                let _ = ui::show_native_dialog(
                                    ui::native_dialog()
                                        .title(message)
                                        .cancel("ok", t(l, "好", "OK")),
                                )
                                .await;
                            });
                        }),
                        Menu::separator(),
                        Menu::submenu(
                            t(l, "排序方式", "Sort By"),
                            WorkspaceSortMode::ALL.iter().copied().map(|m| {
                                Menu::new(m.label(l))
                                    .checked(m == sort)
                                    .on_select(move || app.set_workspace_sort(m))
                            }),
                        ),
                        Menu::submenu(
                            t(l, "分组方式", "Group By"),
                            WorkspaceGroupMode::ALL.iter().copied().map(|m| {
                                Menu::new(m.label(l))
                                    .checked(m == sort.effective_group_mode(group))
                                    .disabled(sort.is_title_sort())
                                    .on_select(move || app.set_workspace_group(m))
                            }),
                        ),
                    ])]
                })
                .when(cfg!(target_os = "android"), |page| {
                    let win_create_android = win_create_android.clone();
                    page.header_left(view().pl(px(10.)).child(dynamic(move || {
                        if !selecting.get() {
                            let win = win_create_android.clone();
                            return ui::button()
                                .variant(ui::ButtonVariant::Ghost)
                                .size(ui::Size::Sm)
                                .icon_only(true)
                                .accessibility_label(t(l, "创建工作区", "Create Workspace"))
                                .on_press(move |_: &_| {
                                    app.open_modal(win.clone(), ModalRequest::CreateWorkspace)
                                })
                                .child(
                                    ui::icon()
                                        .name(ui::IconName::Plus)
                                        .w(px(20.))
                                        .h(px(20.))
                                        .text_color(|| app_theme().primary),
                                )
                                .into_element();
                        }
                        let ids = app
                            .workspaces
                            .with(|list| list.iter().map(|w| w.id.clone()).collect::<HashSet<_>>());
                        let all = !ids.is_empty() && selected_ids.with(|set| set == &ids);
                        ui::button()
                            .variant(ui::ButtonVariant::Ghost)
                            .size(ui::Size::Md)
                            .disabled(ids.is_empty())
                            .on_press(move |_: &_| {
                                selected_ids.set(if all { HashSet::new() } else { ids.clone() })
                            })
                            .child(
                                text(if all {
                                    t(l, "取消全选", "Deselect All")
                                } else {
                                    t(l, "全选", "Select All")
                                })
                                .text_size(px(16.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(|| app_theme().primary),
                            )
                            .into_element()
                    })))
                    .header_right(dynamic(move || {
                        if selecting.get() {
                            return ui::button()
                                .variant(ui::ButtonVariant::Ghost)
                                .size(ui::Size::Md)
                                .on_press(move |_: &_| {
                                    selecting.set(false);
                                    selected_ids.update(HashSet::clear);
                                })
                                .child(
                                    text(t(l, "完成", "Done"))
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(|| app_theme().primary),
                                )
                                .into_element();
                        }
                        let sort = app.workspace_sort.get();
                        let group = app.workspace_group.get();
                        let actions = vec![
                            DropdownItem::new("select", t(l, "选择", "Select")),
                            DropdownItem::new("scan", t(l, "扫描工作区", "Scan")),
                            DropdownItem::submenu(
                                t(l, "排序方式", "Sort By"),
                                WorkspaceSortMode::ALL.iter().copied().enumerate().map(
                                    |(idx, m)| {
                                        DropdownItem::new(format!("sort:{idx}"), m.label(l))
                                            .checked(m == sort)
                                    },
                                ),
                            )
                            .single_selection(true),
                            DropdownItem::submenu(
                                t(l, "分组方式", "Group By"),
                                WorkspaceGroupMode::ALL.iter().copied().enumerate().map(
                                    |(idx, m)| {
                                        DropdownItem::new(format!("group:{idx}"), m.label(l))
                                            .checked(m == sort.effective_group_mode(group))
                                    },
                                ),
                            )
                            .single_selection(true)
                            .disabled(sort.is_title_sort()),
                        ];
                        ui::dropdown()
                            .label(t(l, "更多操作", "More Actions"))
                            .native_trigger(false)
                            .trigger(
                                view()
                                    .flex_row()
                                    .items_center()
                                    .justify_center()
                                    .px_2()
                                    .py_1()
                                    .rounded_full()
                                    .child(
                                        ui::icon()
                                            .name(ui::IconName::Ellipsis)
                                            .w(px(20.))
                                            .h(px(20.))
                                            .text_color(|| app_theme().primary),
                                    ),
                            )
                            .items(actions)
                            .on_select(move |id: &SharedString| match id.as_str() {
                                "select" => selecting.set(true),
                                "scan" => {
                                    let result = app.scan_managed_workspaces();
                                    let message = result
                                        .map(|r| {
                                            format!(
                                                "{} {} · {} {}",
                                                t(l, "已扫描", "Scanned"),
                                                r.scanned_count,
                                                t(l, "新登记", "Registered"),
                                                r.registered_count
                                            )
                                        })
                                        .unwrap_or_else(|e| e);
                                    spawn(async move {
                                        let _ = ui::show_native_dialog(
                                            ui::native_dialog()
                                                .title(message)
                                                .cancel("ok", t(l, "好", "OK")),
                                        )
                                        .await;
                                    });
                                }
                                other => {
                                    if let Some(idx) = other
                                        .strip_prefix("sort:")
                                        .and_then(|s| s.parse::<usize>().ok())
                                        && let Some(&mode) = WorkspaceSortMode::ALL.get(idx)
                                    {
                                        app.set_workspace_sort(mode);
                                    } else if let Some(idx) = other
                                        .strip_prefix("group:")
                                        .and_then(|s| s.parse::<usize>().ok())
                                        && let Some(&mode) = WorkspaceGroupMode::ALL.get(idx)
                                    {
                                        app.set_workspace_group(mode);
                                    }
                                }
                            })
                            .into_element()
                    }))
                })
                .child(body),
        )
        .into_element()
}

fn workspace_selection_actions(
    app: AppState,
    window: String,
    selecting: Signal<bool>,
    selected: Signal<HashSet<String>>,
) -> AnyElement {
    let l = app.locale();
    let win = window.clone();
    let done = move || {
        selected.update(HashSet::clear);
        selecting.set(false);
    };
    let menu = dynamic(move || {
        let single =
            selected.with(|ids| (ids.len() == 1).then(|| ids.iter().next().unwrap().clone()));
        let mut items = vec![DropdownItem::new(
            "details",
            t(l, "查看详情", "View Details"),
        )];
        if single
            .as_ref()
            .is_some_and(|id| app.can_edit_workspace(&win, id))
        {
            items.push(DropdownItem::new(
                "edit",
                t(l, "编辑工作区", "Edit Workspace"),
            ));
        }
        let win = win.clone();
        ui::dropdown()
            .native(Some(true))
            .label(t(l, "更多操作", "More Actions"))
            .disabled(single.is_none())
            .trigger(
                ui::selection_toolbar_button(t(l, "更多", "More"), || {})
                    .icon(ui::IconName::Ellipsis)
                    .symbol("ellipsis")
                    .disabled(single.is_none()),
            )
            .items(items)
            .on_select(move |key: &SharedString| {
                let Some(workspace_id) = single.clone() else {
                    return;
                };
                let request = match key.as_str() {
                    "edit" => ModalRequest::EditWorkspace { workspace_id },
                    "details" => ModalRequest::WorkspaceDetails { workspace_id },
                    _ => return,
                };
                done();
                app.open_modal(win.clone(), request);
            })
    });
    let delete = dynamic(move || {
        let win = window.clone();
        ui::selection_toolbar_button(t(l, "删除", "Delete"), move || {
            let ids = selected.get_untracked();
            let win = win.clone();
            if ids.is_empty() {
                return;
            }
            spawn(async move {
                let count = ids.len();
                let title = if l.is_zh() {
                    format!("移除选中的 {count} 个工作区？")
                } else {
                    format!("Remove {count} selected workspace(s)?")
                };
                let dialog = ui::native_dialog()
                    .title(title)
                    .description(t(
                        l,
                        "仅从列表中移除，保留磁盘文件。",
                        "Files on disk will be kept.",
                    ))
                    .cancel("cancel", t(l, "取消", "Cancel"))
                    .destructive("remove", t(l, "移除", "Remove"));
                if let Ok(answer) = ui::show_native_dialog(dialog).await
                    && answer.action.as_deref() == Some("remove")
                {
                    for id in ids {
                        if let Err(err) = app.remove_workspace(&win, &id, false) {
                            let _ = ui::show_native_dialog(
                                ui::native_dialog()
                                    .title(err)
                                    .cancel("ok", t(l, "好", "OK")),
                            )
                            .await;
                            return;
                        }
                        selected.update(|set| {
                            set.remove(&id);
                        });
                    }
                    done();
                }
            });
        })
        .icon(ui::IconName::Trash2)
        .symbol("trash")
        .tone(ui::SelectionToolbarTone::Destructive)
        .disabled(selected.with(HashSet::is_empty))
    });
    ui::selection_toolbar(menu, delete).into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_workspace_model_preserves_groups_status_selection_and_actions() {
        let workspace = crate::state::WorkspaceSummary {
            id: "ws-current".into(),
            display_name: "研究笔记".into(),
            storage_kind: crate::state::StorageKind::Managed,
            storage_provider: "local".into(),
            native_path: "/tmp/robin-test".into(),
            created_at: None,
            last_opened_at: None,
            modified_at: None,
        };
        let sections = vec![WorkspaceSectionGroup {
            key: "managed".into(),
            title: "托管工作区".into(),
            items: vec![workspace],
        }];
        let selected = HashSet::from(["ws-current".to_string()]);
        let model = mobile_workspace_list_model(
            &sections,
            WorkspaceSortMode::ModifiedDesc,
            Some("ws-current"),
            &selected,
            true,
            crate::i18n::Locale::Zh,
        );

        assert!(model.editing);
        assert!(model.cards);
        assert!(model.selected.contains("ws-current"));
        assert_eq!(model.sections[0].title, "托管工作区");
        let row = &model.sections[0].rows[0];
        assert_eq!(row.title, "研究笔记");
        assert!(row.subtitle.contains("当前工作区"));
        assert!(row.subtitle.contains("修改时间未知"));
        let menu = row.menu.as_ref().unwrap();
        assert_eq!(menu.len(), 3);
        assert!(menu[0].inline);
        assert_eq!(menu[0].items[0].id.as_str(), "details");
        assert_eq!(menu[0].items[0].label.as_str(), "查看详情");
        assert_eq!(menu[2].id.as_str(), "remove");
        assert!(menu[2].destructive);
        assert_eq!(model.press("ws-current"), Some(ListAction::Select(false)));
    }
}
