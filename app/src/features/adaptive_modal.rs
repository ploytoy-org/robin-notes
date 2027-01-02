//! `AdaptiveModal` 统一承载器：
//! - 桌面 OS（`capabilities.supports_multi_window == true`）：自动通过 NSH 同引擎原生子窗口
//!   `desktop::window().kind(WindowKind::Dialog)` 毫秒级瞬开承载；
//! - 移动端 / Web 运行桌面布局（例如 iPad 桌面工作台模式）：自动回退为应用内居中 `ui::dialog()` 承载；
//! - 移动端运行移动布局：表单与详情自动通过 `ui::native_sheet()` 承载。

use crate::{
    features::{entry_forms, settings, workspace},
    i18n::t,
    platform::ResolvedLayout,
    state::{AppState, ModalRequest},
};
use nsh_components::{
    core::{desktop::WindowKind, element::desktop, prelude::*},
    theme::theme as app_theme,
    ui,
};

fn modal_default_size(req: &ModalRequest) -> Size<Points> {
    match req {
        ModalRequest::Settings { .. } => Size::new(px(760.), px(560.)),
        ModalRequest::WorkspaceManager => Size::new(px(680.), px(520.)),
        ModalRequest::CreateWorkspace
        | ModalRequest::EditWorkspace { .. }
        | ModalRequest::RebindWorkspace { .. }
        | ModalRequest::RelocateWorkspace { .. }
        | ModalRequest::WorkspaceDetails { .. }
        | ModalRequest::CreateEntry { .. }
        | ModalRequest::RenameEntry { .. }
        | ModalRequest::TransferEntries { .. }
        | ModalRequest::EntryDetails { .. } => Size::new(px(480.), px(380.)),
    }
}

fn render_modal_body(app: AppState, owner_window_id: String, req: ModalRequest) -> AnyElement {
    if matches!(req, ModalRequest::RebindWorkspace { .. })
        || (app.resolved_layout() == ResolvedLayout::Mobile
            && !matches!(
                req,
                ModalRequest::CreateWorkspace
                    | ModalRequest::Settings { .. }
                    | ModalRequest::WorkspaceManager
            ))
    {
        return mobile_form(app, owner_window_id, req);
    }
    let close = move || app.close_modal();
    match req {
        ModalRequest::RebindWorkspace { .. } => unreachable!(),
        ModalRequest::Settings { initial_page } => {
            settings::desktop_settings_view(app, owner_window_id, initial_page).into_element()
        }
        ModalRequest::WorkspaceManager => workspace::manager_view::workspace_manager_view(
            app,
            owner_window_id,
            true,
            signal(false),
        )
        .into_element(),
        ModalRequest::CreateWorkspace => {
            workspace::forms::create_workspace_form(app, owner_window_id, close).into_element()
        }
        ModalRequest::EditWorkspace { workspace_id } => {
            workspace::forms::edit_workspace_form(app, owner_window_id, workspace_id, close)
                .into_element()
        }
        ModalRequest::RelocateWorkspace { workspace_id } => {
            workspace::forms::relocate_workspace_form(app, owner_window_id, workspace_id, close)
                .into_element()
        }
        ModalRequest::WorkspaceDetails { workspace_id } => {
            workspace::forms::workspace_details_view(app, workspace_id, close).into_element()
        }
        ModalRequest::CreateEntry {
            workspace_id,
            parent_dir,
            is_folder,
        } => entry_forms::create_entry_form(
            app,
            owner_window_id,
            workspace_id,
            parent_dir,
            is_folder,
            close,
        )
        .into_element(),
        ModalRequest::RenameEntry {
            workspace_id,
            rel_path,
        } => entry_forms::rename_entry_form(app, workspace_id, rel_path, close).into_element(),
        ModalRequest::TransferEntries {
            workspace_id,
            paths,
            copy,
        } => {
            entry_forms::transfer_entries_form(app, workspace_id, paths, copy, close).into_element()
        }
        ModalRequest::EntryDetails {
            workspace_id,
            rel_path,
        } => entry_forms::entry_details_view(app, workspace_id, rel_path, close).into_element(),
    }
}

/// 顶层统一模态/原生子窗口宿主。
pub fn adaptive_modal_host(app: AppState) -> impl IntoElement {
    // 1. 桌面 OS：自动使用 NSH 同引擎原生子窗口（WindowKind::Dialog）
    if app.capabilities.supports_multi_window {
        return dynamic(move || {
            let Some((owner_win, req)) = app.active_modal.get() else {
                return view().hidden().into_element();
            };
            let locale = app.locale();
            let title = req.title(locale);
            let win_id = req.window_id();
            let size = modal_default_size(&req);
            let owner = owner_win.clone();
            let req_clone = req.clone();
            desktop::window()
                .id(win_id)
                .kind(WindowKind::Dialog)
                .parent(owner.clone())
                .title(title.to_string())
                .default_size(size)
                .open(true)
                .on_open_change(move |change| {
                    if !change.open {
                        app.close_modal();
                    }
                })
                .content(move || {
                    view()
                        .flex_1()
                        .flex_col()
                        .bg(|| app_theme().background)
                        .text_color(|| app_theme().foreground)
                        .child(render_modal_body(app, owner.clone(), req_clone.clone()))
                })
                .into_element()
        })
        .into_element();
    }

    // 2/3. 移动端与 Web：
    // - 移动布局下常驻挂载 `ui::native_sheet().open(signal)` 并保留关闭动画期间的最后一次模态内容，
    //   确保点击背景、下滑或点击按钮关闭时完整播放原生收起动画；
    // - iOS 与 Android 统一使用 `nav_stack() + styled_mobile_nav_page()`，对齐 Gallery NativeSheet 样式。
    let last_modal = signal(None::<(String, ModalRequest)>);
    effect(move || {
        if let Some(current) = app.active_modal.get() {
            last_modal.set(Some(current));
        }
    });
    let sheet_open = computed(move || {
        app.resolved_layout() == ResolvedLayout::Mobile && app.active_modal.with(Option::is_some)
    });

    view()
        .child(dynamic(move || {
            if app.resolved_layout() != ResolvedLayout::Desktop {
                return view().hidden().into_element();
            }
            let Some((owner_win, req)) = app.active_modal.get() else {
                return view().hidden().into_element();
            };
            let locale = app.locale();
            let title = req.title(locale);
            ui::dialog()
                .open(Some(true))
                .on_open_change(move |event: &ui::DialogEvent| {
                    if let ui::DialogEvent::OpenChange(false, _) = event {
                        app.close_modal();
                    }
                })
                .child(
                    ui::dialog_content()
                        .max_w(px(760.))
                        .child(
                            ui::dialog_header()
                                .child(ui::dialog_title().child(title))
                                .child(
                                    ui::button()
                                        .variant(ui::ButtonVariant::Ghost)
                                        .size(ui::Size::Sm)
                                        .on_press(move |_: &ui::PressEvent| app.close_modal())
                                        .child(t(locale, "关闭", "Close")),
                                ),
                        )
                        .child(render_modal_body(app, owner_win, req)),
                )
                .into_element()
        }))
        .child(
            ui::native_sheet()
                .open(sheet_open)
                .detents(vec![SheetDetent::Medium, SheetDetent::Large])
                .default_detent(SheetDetent::Medium)
                .panel_background(|| Some(crate::shells::mobile::mobile_grouped_bg()))
                .close_label(move || Some(SharedString::from(t(app.locale(), "关闭", "Close"))))
                .on_open_change(move |open: &bool| {
                    if !*open {
                        app.close_modal();
                    }
                })
                .child(dynamic(move || {
                    let Some((owner, req)) = last_modal.get() else {
                        return view().hidden().into_element();
                    };
                    let locale = app.locale();
                    let title = req.title(locale);
                    use nsh_components::base::nav_stack;
                    nav_stack()
                        .flex_1()
                        .child(
                            crate::shells::mobile::styled_mobile_nav_page()
                                .title(title)
                                .header_transparent(true)
                                .header_background_on_scroll(true)
                                .child(
                                    view()
                                        .flex_1()
                                        .bg(crate::shells::mobile::mobile_grouped_bg)
                                        .child(render_modal_body(app, owner, req)),
                                ),
                        )
                        .into_element()
                })),
        )
        .into_element()
}

fn mobile_form(app: AppState, win: String, req: ModalRequest) -> AnyElement {
    use ModalRequest::*;
    use ui::{ListAction, ListModel, ListRow as Row, ListSection as Section};
    let l = app.locale();
    let mut g = Section::new("fields", "");
    let mut initial = String::new();
    let mut submit = t(l, "保存", "Save");
    let name = t(l, "名称", "Name");
    let path = t(l, "目录路径", "Folder path");
    match &req {
        CreateEntry { parent_dir, .. } => {
            submit = t(l, "创建", "Create");
            g = g
                .row(Row::new("input", name).input("", false))
                .row(Row::info(
                    "parent",
                    t(l, "位置", "Location"),
                    format!("/{parent_dir}"),
                ));
        }
        RenameEntry { rel_path, .. } => {
            initial = crate::state::entry_file_name(rel_path).to_string();
            g = g.row(Row::new("input", name).input(&initial, false));
        }
        EditWorkspace { workspace_id } => {
            initial = app.workspaces.with_untracked(|w| {
                w.iter()
                    .find(|w| w.id == *workspace_id)
                    .map(|w| w.display_name.clone())
                    .unwrap_or_default()
            });
            g = g.row(Row::new("input", name).input(&initial, false));
        }
        RebindWorkspace { .. } | RelocateWorkspace { .. } => {
            let rebind = matches!(req, RebindWorkspace { .. });
            submit = if rebind {
                t(l, "重新定位", "Locate")
            } else {
                t(l, "确认迁移", "Move Workspace")
            };
            g = g
                .row(Row::new("input", path).input("", false))
                .footer(if rebind {
                    t(
                        l,
                        "选择已有工作区目录。仅更新绑定，不移动文件。",
                        "Use the existing workspace folder. Files stay in place.",
                    )
                } else {
                    t(
                        l,
                        "将工作区数据迁移到目标目录。",
                        "Move workspace data to the destination folder.",
                    )
                });
        }
        WorkspaceDetails { workspace_id } => {
            submit = "";
            if let Some(w) = app
                .workspaces
                .with_untracked(|v| v.iter().find(|w| w.id == *workspace_id).cloned())
            {
                g = g
                    .row(Row::info("name", name, w.display_name))
                    .row(Row::new("path", path).subtitle(&w.native_path).static_row())
                    .row(Row::new("id", "ID").subtitle(workspace_id).static_row())
                    .row(Row::info(
                        "modified",
                        t(l, "修改时间", "Modified"),
                        crate::state::format_timestamp_full_datetime(w.modified_at, l),
                    ))
                    .row(Row::info(
                        "created",
                        t(l, "创建时间", "Created"),
                        crate::state::format_timestamp_full_datetime(w.created_at, l),
                    ))
                    .row(Row::info(
                        "opened",
                        t(l, "上次打开时间", "Last Opened"),
                        crate::state::format_timestamp_full_datetime(w.last_opened_at, l),
                    ));
            }
        }
        EntryDetails {
            workspace_id,
            rel_path,
        } => {
            submit = "";
            if let Some(e) = app.file_trees.with_untracked(|v| {
                v.get(workspace_id)
                    .and_then(|v| v.entries.get(rel_path))
                    .cloned()
            }) {
                g = g
                    .row(Row::info("name", name, e.name))
                    .row(
                        Row::new("path", t(l, "相对路径", "Path"))
                            .subtitle(rel_path)
                            .static_row(),
                    )
                    .row(Row::info(
                        "created",
                        t(l, "创建时间", "Created"),
                        crate::state::format_timestamp_full_datetime(e.created_at, l),
                    ))
                    .row(Row::info(
                        "modified",
                        t(l, "修改时间", "Modified"),
                        crate::state::format_timestamp_full_datetime(e.modified_at, l),
                    ));
                if !e.kind.is_dir() {
                    g = g.row(Row::info(
                        "size",
                        t(l, "大小", "Size"),
                        format!("{} B", e.size_bytes),
                    ));
                }
            }
        }
        TransferEntries {
            workspace_id, copy, ..
        } => {
            submit = if *copy {
                t(l, "复制", "Copy")
            } else {
                t(l, "移动", "Move")
            };
            let dirs = app
                .file_trees
                .with_untracked(|v| {
                    v.get(workspace_id)
                        .map(|v| v.all_directories())
                        .unwrap_or_default()
                })
                .into_iter()
                .map(|d| format!("/{d}"))
                .collect::<Vec<_>>();
            g = g.row(
                Row::new("input", path)
                    .picker(&dirs.iter().map(String::as_str).collect::<Vec<_>>(), "/"),
            );
        }
        _ => unreachable!(),
    }
    let mut m = ListModel::default().section(g);
    if !submit.is_empty() {
        m = m.section(Section::new("action", "").row(Row::new("submit", submit)));
    }
    let model = signal(m);
    let input = signal(initial);
    let req = signal(req);
    let win = signal(win);
    ui::native_list_with_options(
        model,
        false,
        ui::NativeListOptions::default()
            .navigation_page()
            .tint_header(),
        move |id, a| match (id, a) {
            ("input", ListAction::Input(v) | ListAction::Choose(v)) => {
                model.update(|m| {
                    if let Some(r) = m.row_mut(id) {
                        r.value = v.clone();
                    }
                });
                input.set(v)
            }
            ("submit", ListAction::Press) => {
                let v = input.get_untracked();
                let v = v.trim();
                let w = win.get_untracked();
                let res = match req.get_untracked() {
                    CreateEntry {
                        workspace_id,
                        parent_dir,
                        is_folder,
                    } => {
                        if is_folder {
                            app.create_folder_entry(&workspace_id, &parent_dir, v)
                                .map(|_| ())
                        } else {
                            app.create_note_entry(&w, &workspace_id, &parent_dir, v, true)
                                .map(|_| ())
                        }
                    }
                    RenameEntry {
                        workspace_id,
                        rel_path,
                    } => app
                        .rename_file_entry(&workspace_id, &rel_path, v)
                        .map(|_| ()),
                    TransferEntries {
                        workspace_id,
                        paths,
                        copy,
                    } => app
                        .transfer_file_entries(
                            &workspace_id,
                            &paths,
                            v.trim_start_matches('/'),
                            copy,
                        )
                        .map(|_| ()),
                    EditWorkspace { workspace_id } => app.rename_workspace(&w, &workspace_id, v),
                    RelocateWorkspace { workspace_id } => {
                        app.relocate_workspace(&w, &workspace_id, v)
                    }
                    #[cfg(not(target_arch = "wasm32"))]
                    RebindWorkspace { workspace_id }
                        if app.can_edit_workspace(&w, &workspace_id) =>
                    {
                        use crate::state::workspace_state::core_bridge;
                        core_bridge::rebind_external(&workspace_id, v).map(|_| {
                            if let Some(list) = core_bridge::list_workspaces() {
                                app.workspaces.set(list);
                            }
                        })
                    }
                    _ => Err(t(l, "当前无法执行该操作", "Action unavailable").into()),
                };
                match res {
                    Ok(()) => app.close_modal(),
                    Err(e) => model.update(|m| {
                        m.sections.retain(|s| s.id != "error");
                        m.sections
                            .push(Section::new("error", "").row(Row::new("error", e).static_row()));
                    }),
                }
            }
            _ => {}
        },
    )
}
