//! 移动端导航栈 Shell：
//! - 常驻 `nsh_components::ui::tab_bar`（iOS 26 原生 Liquid Glass / 旧 iOS `UITabBar` / Android M3 / 桌面与 Web 回退胶囊），
//!   推入编辑器或图片预览页时自动隐藏底栏与右下角执笔新建按钮（✎ FAB）；
//! - 笔记主页支持「逐层文件夹页面栈」与「Tree 树形结构」自由切换，左上角根目录展示 `[工作区名 ▾]` 胶囊切换器，
//!   子目录展示 `‹ 返回` 按钮，支持全套文件 CRUD、剪贴板、多选编辑与单笔新建 Sheet；
//! - 独立工作区管理页、移动全文搜索/替换页、最近文档页与完整设置子页面栈。

use crate::{
    features::{editor_surface::editor_surface, media_viewer::media_viewer, settings, workspace},
    i18n::t,
    state::{
        AppState, ClipboardMode, EditorViewMode, EntryKind, ExplorerSortMode, MobileExplorerMode,
        MobileNavTabId, ModalRequest, SettingsPageId, entry_file_name,
    },
};
use nsh_components::{
    base::{nav_page, nav_stack},
    core::element::desktop::MenuItem as Menu,
    core::prelude::*,
    theme::theme as app_theme,
    ui::{self, ListAction, ListModel, ListRow, ListSection, TabBarItem, TabIcon},
};
use nsh_components::{core::element::header::HeaderItem, ui::DropdownItem};
use std::collections::BTreeSet;

/// 将文件树可见行转换为 NativeList 模型。行 ID 使用工作区相对路径，供事件回调稳定定位。
fn mobile_note_list_model(
    rows: &[(crate::state::ExplorerEntry, usize, bool)],
    explorer_mode: MobileExplorerMode,
    multi_select: bool,
    selected: &BTreeSet<String>,
    locale: crate::i18n::Locale,
) -> ListModel {
    let mut section = ListSection::new("notes", "");
    for (entry, depth, expanded) in rows {
        let icon = match entry.kind {
            EntryKind::Directory if *expanded => "folder.fill",
            EntryKind::Directory => "folder",
            EntryKind::Markdown => "doc.text",
            EntryKind::Image => "photo",
            EntryKind::Other => "doc",
        };
        let title = entry.name.clone();
        let subtitle = if explorer_mode == MobileExplorerMode::Tree && *depth > 0 {
            format!("{} {}", t(locale, "层级", "Level"), depth + 1)
        } else {
            crate::state::format_timestamp_date(entry.modified_at, locale)
        };
        let mut row = ListRow::new(entry.path.clone(), title)
            .symbol(icon)
            .subtitle(&subtitle)
            .menu(&[
                t(locale, "重命名", "Rename"),
                t(locale, "创建副本", "Duplicate"),
                t(locale, "剪切", "Cut"),
                t(locale, "复制", "Copy"),
                t(locale, "移动到...", "Move To..."),
                t(locale, "复制到...", "Copy To..."),
                t(locale, "查看详情", "Details"),
                t(locale, "删除", "Delete"),
            ]);
        row.kind = nsh_components::ui::ListKind::Navigation;
        row.checked = selected.contains(&entry.path);
        row.selectable = multi_select;
        section = section.row(row);
    }
    ListModel {
        sections: vec![section],
        selected: selected.clone(),
        editing: multi_select,
        bottom_clearance: if multi_select { 0 } else { 160 },
        ..ListModel::default()
    }
}

fn confirm_mobile_delete(app: AppState, ws_id: String, paths: Vec<String>) {
    let locale = app.locale();
    let count = paths.len();
    let desc = if count == 1 {
        format!("{}「{}」？", t(locale, "确定要删除", "Delete"), paths[0])
    } else {
        format!(
            "{} {} {}？",
            t(locale, "确定要删除选中的", "Delete selected"),
            count,
            t(locale, "个项目", "item(s)")
        )
    };
    spawn(async move {
        let opts = ui::native_dialog()
            .title(t(locale, "删除项目", "Delete Entry"))
            .description(desc)
            .cancel("cancel", t(locale, "取消", "Cancel"))
            .destructive("delete", t(locale, "删除", "Delete"));
        if let Ok(ans) = ui::show_native_dialog(opts).await
            && ans.action.as_deref() == Some("delete")
        {
            app.remove_file_entries(&ws_id, &paths);
        }
    });
}

fn render_mobile_editor_page(app: AppState, window_id: String, doc_id: String) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let doc = app.documents.with(|docs| docs.get(&doc_id).cloned());
        let Some(doc) = doc else {
            return view()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .child(text(t(locale, "文档不可用", "Document unavailable")))
                .child(
                    ui::button()
                        .size(ui::Size::Sm)
                        .on_press(move |_: &ui::PressEvent| app.mobile_active_doc_id.set(None))
                        .child(t(locale, "返回列表", "Back to Notes")),
                )
                .into_element();
        };

        let title_display = if doc.is_dirty() {
            format!("{} ●", doc.title)
        } else {
            doc.title.clone()
        };
        let mode = doc.view_mode;
        let is_markdown = doc.kind == EntryKind::Markdown;
        let doc_toggle = doc_id.clone();
        let doc_menu = doc_id.clone();
        let ws_details = doc.workspace_id.clone();
        let path_details = doc.rel_path.clone();
        let win_menu = window_id.clone();

        let mut more_items = Vec::new();
        if is_markdown {
            more_items.push(DropdownItem::new("ed.save", t(locale, "保存", "Save")));
            more_items.push(DropdownItem::new(
                "ed.toggle-mode",
                match mode {
                    EditorViewMode::Preview => t(locale, "切换至源码模式", "Switch to Source"),
                    EditorViewMode::Source => t(locale, "切换至预览模式", "Switch to Preview"),
                },
            ));
        }
        more_items.push(DropdownItem::new(
            "ed.details",
            t(locale, "文件属性详情", "File Details"),
        ));
        more_items.push(DropdownItem::new(
            "ed.settings",
            t(locale, "应用设置", "Settings"),
        ));

        let body = if doc.kind == EntryKind::Image {
            media_viewer(app, doc_id.clone()).into_element()
        } else {
            // 移动端顶部栏已集成模式切换与保存，关闭内联工具条避免出现双行重复按钮
            editor_surface(app, doc_id.clone(), false).into_element()
        };
        let is_dirty = doc.is_dirty();
        let doc_save_btn = doc_id.clone();

        view()
            .flex_1()
            .flex_col()
            .min_h(px(0.))
            .pt_safe_area()
            .pb_safe_area()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_2()
                    .border_b_1()
                    .border_color(|| app_theme().border)
                    .bg(|| app_theme().sidebar)
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| app.mobile_active_doc_id.set(None))
                            .child(t(locale, "‹ 返回", "‹ Back")),
                    )
                    .child(
                        view().flex_1().min_w(px(0.)).items_center().child(
                            text(title_display)
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate(),
                        ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_1()
                            .when(is_markdown && is_dirty, |v| {
                                v.child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .on_press(move |_: &ui::PressEvent| {
                                            let _ = app.save_document(&doc_save_btn);
                                        })
                                        .child(t(locale, "保存", "Save")),
                                )
                            })
                            .when(is_markdown, |v| {
                                v.child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Secondary)
                                        .on_press(move |_: &ui::PressEvent| {
                                            let next = match mode {
                                                EditorViewMode::Preview => EditorViewMode::Source,
                                                EditorViewMode::Source => EditorViewMode::Preview,
                                            };
                                            app.set_document_view_mode(&doc_toggle, next);
                                        })
                                        .child(match mode {
                                            EditorViewMode::Preview => t(locale, "源码", "Source"),
                                            EditorViewMode::Source => t(locale, "预览", "Preview"),
                                        }),
                                )
                            })
                            .child(
                                ui::dropdown()
                                    .label("⋯")
                                    .trigger_arrow(false)
                                    .items(more_items)
                                    .on_select(move |act: &SharedString| match act.as_str() {
                                        "ed.save" => {
                                            let _ = app.save_document(&doc_menu);
                                        }
                                        "ed.toggle-mode" => {
                                            let next = match mode {
                                                EditorViewMode::Preview => EditorViewMode::Source,
                                                EditorViewMode::Source => EditorViewMode::Preview,
                                            };
                                            app.set_document_view_mode(&doc_menu, next);
                                        }
                                        "ed.details" => {
                                            app.open_modal(
                                                win_menu.clone(),
                                                ModalRequest::EntryDetails {
                                                    workspace_id: ws_details.clone(),
                                                    rel_path: path_details.clone(),
                                                },
                                            );
                                        }
                                        "ed.settings" => {
                                            app.mobile_active_doc_id.set(None);
                                            app.mobile_active_tab.set(MobileNavTabId::Settings);
                                        }
                                        _ => {}
                                    }),
                            ),
                    ),
            )
            .child(body)
            .into_element()
    })
}

fn render_notes_tab(
    app: AppState,
    window_id: String,
    multi_select: Signal<bool>,
    grouped: Signal<bool>,
) -> impl IntoElement {
    nav_stack().flex_1().child(each(
        move || {
            let mut paths = vec![String::new()];
            if app.ui_prefs.with(|p| p.mobile_explorer_mode) == MobileExplorerMode::Layered {
                paths.extend(app.mobile_folder_stack.get());
            }
            paths
        },
        |path| path.clone(),
        move |path, _| {
            let window_id = window_id.clone();
            let selected_paths = signal(BTreeSet::<String>::new());

            dynamic(move || {
                let locale = app.locale();
                let active_ws = app.workspace_for_window(&window_id);
                let all_workspaces = app.workspaces.get();
                let explorer_mode = app.ui_prefs.with(|p| p.mobile_explorer_mode);

                let cur_dir = path.get();
                let dismiss_dir = cur_dir.clone();
                let is_multi = multi_select.get();
                let selected = selected_paths.get();
                let sort_mode = app.explorer_sort.get();
                let folders_first = app.ui_prefs.with(|p| p.folders_first);
                let by_date = grouped.get() && explorer_mode == MobileExplorerMode::Layered;

                if let Some(ws) = &active_ws {
                    app.ensure_file_tree(&ws.id);
                }

                let ws_label = active_ws
                    .as_ref()
                    .map(|w| w.display_name.clone())
                    .unwrap_or_else(|| t(locale, "选择工作区", "Select Workspace").to_string());

                // 左上角工作区快速切换与管理下拉菜单（根目录展示；逐层子目录展示 ‹ 返回）

                let manage = {
                    let win = window_id.clone();
                    move || {
                        if app
                            .ui_prefs
                            .with_untracked(|p| p.mobile_nav.is_pinned(MobileNavTabId::Workspaces))
                        {
                            app.mobile_active_tab.set(MobileNavTabId::Workspaces)
                        } else {
                            app.open_modal(win.clone(), ModalRequest::WorkspaceManager);
                        }
                    }
                };
                let current = active_ws.as_ref().map(|w| w.id.clone());
                let refresh = current.clone();
                let mut workspaces = vec![
                    Menu::new(t(locale, "刷新当前工作区", "Refresh Workspace")).on_select(
                        move || {
                            if let Some(id) = &refresh {
                                app.refresh_file_tree(id);
                            }
                        },
                    ),
                    Menu::new(t(locale, "工作区管理", "Manage Workspaces"))
                        .on_select(manage.clone()),
                ];
                if !all_workspaces.is_empty() {
                    workspaces.push(Menu::separator());
                }
                for ws in all_workspaces {
                    let win = window_id.clone();
                    workspaces.push(
                        Menu::new(ws.display_name)
                            .checked(current.as_ref() == Some(&ws.id))
                            .on_select(move || {
                                app.mobile_folder_stack.set(vec![]);
                                let _ = app.open_workspace_in_window(&win, &ws.id);
                            }),
                    );
                }
                let left = if is_multi {
                    vec![]
                } else if cur_dir.is_empty() {
                    vec![HeaderItem::symbol_title("chevron.down", ws_label).menu(workspaces)]
                } else {
                    vec![]
                };
                let mut items = vec![
                    Menu::new(t(locale, "选择", "Select"))
                        .on_select(move || multi_select.set(true)),
                ];
                if let Some(id) = current {
                    for (folder, label) in [
                        (false, t(locale, "创建笔记", "Create Note")),
                        (true, t(locale, "创建文件夹", "Create Folder")),
                    ] {
                        let win = window_id.clone();
                        let parent = cur_dir.clone();
                        let id = id.clone();
                        items.push(Menu::new(label).on_select(move || {
                            app.open_modal(
                                win.clone(),
                                ModalRequest::CreateEntry {
                                    workspace_id: id.clone(),
                                    parent_dir: parent.clone(),
                                    is_folder: folder,
                                },
                            )
                        }));
                    }
                }
                items.push(Menu::separator());
                items.push(Menu::submenu(
                    t(locale, "排序方式", "Sort By"),
                    ExplorerSortMode::ALL
                        .into_iter()
                        .zip([
                            t(locale, "名称升序", "Name ↑"),
                            t(locale, "名称降序", "Name ↓"),
                            t(locale, "最近修改", "Newest first"),
                            t(locale, "最早修改", "Oldest first"),
                        ])
                        .map(|(mode, label)| {
                            Menu::new(label)
                                .checked(mode == sort_mode)
                                .on_select(move || app.explorer_sort.set(mode))
                        }),
                ));
                items.push(Menu::separator());
                if explorer_mode == MobileExplorerMode::Layered {
                    items.insert(
                        items.len() - 1,
                        Menu::submenu(
                            t(locale, "分组方式", "Group By"),
                            [
                                Menu::new(t(locale, "修改日期", "Date Modified"))
                                    .checked(by_date)
                                    .on_select(move || grouped.set(true)),
                                Menu::new(t(locale, "不分组", "None"))
                                    .checked(!by_date)
                                    .on_select(move || grouped.set(false)),
                            ],
                        ),
                    );
                }
                items
                    .push(Menu::new(t(locale, "切换工作区", "Switch Workspace")).on_select(manage));
                let mut visible = BTreeSet::new();
                // 构建逐层或 Tree 文件列表
                let mut entries_list = view().flex_1().flex_col();
                let mut clipboard_bar = None;
                let mut multi_bar = None;

                if let Some(ws) = &active_ws {
                    let ws_id = ws.id.clone();

                    if let Some(clip) = app
                        .clipboard
                        .get()
                        .filter(|c| c.workspace_id == ws_id && !c.paths.is_empty())
                    {
                        let ws_paste = ws_id.clone();
                        let dir_paste = cur_dir.clone();
                        let count = clip.paths.len();
                        clipboard_bar = Some(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_3()
                                .py_2()
                                .rounded(px(12.))
                                .bg(|| app_theme().muted)
                                .child(
                                    text(format!(
                                        "{} {count} {}",
                                        if clip.mode == ClipboardMode::Copy {
                                            t(locale, "已复制", "Copied")
                                        } else {
                                            t(locale, "已剪切", "Cut")
                                        },
                                        t(locale, "项", "item(s)")
                                    ))
                                    .text_size(px(12.)),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .gap_2()
                                        .child(
                                            ui::button()
                                                .size(ui::Size::Sm)
                                                .on_press(move |_: &ui::PressEvent| {
                                                    let _ = app.paste_clipboard_into(
                                                        &ws_paste, &dir_paste,
                                                    );
                                                })
                                                .child(t(locale, "粘贴到此", "Paste Here")),
                                        )
                                        .child(
                                            ui::button()
                                                .size(ui::Size::Sm)
                                                .variant(ui::ButtonVariant::Ghost)
                                                .on_press(move |_: &ui::PressEvent| {
                                                    app.clipboard.set(None)
                                                })
                                                .child("✕"),
                                        ),
                                ),
                        );
                    }

                    if is_multi {
                        let n = selected.len();
                        let win = window_id.clone();
                        let edit = ws_id.clone();
                        let del = ws_id.clone();
                        let paths = selected.clone();
                        let single = selected.iter().next().cloned();
                        multi_bar = Some(
                            ui::glass_effect(ui::GlassEffect::Regular, true)
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .mx_4()
                                .mb_safe_area()
                                .rounded_full()
                                .p_2()
                                .child(ui::system_button_with_size(
                                    "",
                                    ui::SystemButtonStyle::Glass,
                                    n != 1,
                                    (44., 44.),
                                    Some("pencil"),
                                    move || {
                                        if let Some(path) = &single {
                                            app.open_modal(
                                                win.clone(),
                                                ModalRequest::RenameEntry {
                                                    workspace_id: edit.clone(),
                                                    rel_path: path.clone(),
                                                },
                                            );
                                            multi_select.set(false);
                                            selected_paths.set(BTreeSet::new());
                                        }
                                    },
                                ))
                                .child(text(format!(
                                    "{} {n} {}",
                                    t(locale, "已选择", "Selected"),
                                    t(locale, "项", "items")
                                )))
                                .child(ui::system_button_with_size(
                                    "",
                                    ui::SystemButtonStyle::Glass,
                                    n == 0,
                                    (44., 44.),
                                    Some("trash"),
                                    move || {
                                        if !paths.is_empty() {
                                            confirm_mobile_delete(
                                                app,
                                                del.clone(),
                                                paths.iter().cloned().collect(),
                                            );
                                            multi_select.set(false);
                                            selected_paths.set(BTreeSet::new());
                                        }
                                    },
                                )),
                        );
                    }
                    let rows: Vec<(crate::state::ExplorerEntry, usize, bool)> = match explorer_mode
                    {
                        MobileExplorerMode::Layered => app.file_trees.with(|trees| {
                            trees
                                .get(&ws_id)
                                .map(|t| {
                                    t.children_of(&cur_dir, sort_mode, folders_first)
                                        .into_iter()
                                        .map(|e| (e, 0, false))
                                        .collect()
                                })
                                .unwrap_or_default()
                        }),
                        MobileExplorerMode::Tree => app.file_trees.with(|trees| {
                            trees
                                .get(&ws_id)
                                .map(|t| {
                                    t.visible_tree_rows(sort_mode, folders_first)
                                        .into_iter()
                                        .map(|r| (r.entry, r.depth, r.expanded))
                                        .collect()
                                })
                                .unwrap_or_default()
                        }),
                    };

                    visible.extend(rows.iter().map(|(e, _, _)| e.path.clone()));
                    if rows.is_empty() {
                        entries_list = entries_list.child(
                            view()
                                .rounded(px(14.))
                                .p_5()
                                .bg(|| app_theme().card)
                                .border_1()
                                .border_color(|| app_theme().border)
                                .child(
                                    text(t(
                                        locale,
                                        "此目录为空，点击右下角 ✎ 即可新建笔记。",
                                        "Folder is empty. Tap ✎ at bottom-right to create a note.",
                                    ))
                                    .text_size(px(13.))
                                    .text_color(|| app_theme().muted_foreground),
                                ),
                        );
                    } else {
                        let mut model = mobile_note_list_model(
                            &rows,
                            explorer_mode,
                            is_multi,
                            &selected,
                            locale,
                        );
                        if by_date {
                            group_notes(
                                &mut model,
                                &rows,
                                locale,
                                chrono::Local::now().date_naive(),
                            );
                        }
                        let model = signal(model);
                        let action_ws = signal(ws_id.clone());
                        let action_win = signal(window_id.clone());
                        entries_list = entries_list.child(ui::native_list(
                            model,
                            false,
                            move |row_id: &str, action: ListAction| {
                                let action_ws = action_ws.get_untracked();
                                let action_win = action_win.get_untracked();
                                match action {
                                    ListAction::Select(checked) => {
                                        selected_paths.update(|paths| {
                                            if checked {
                                                paths.insert(row_id.to_string());
                                            } else {
                                                paths.remove(row_id);
                                            }
                                        });
                                    }
                                    ListAction::Open | ListAction::Press => {
                                        let entry = app.file_trees.with(|trees| {
                                            trees
                                                .get(&action_ws)
                                                .and_then(|tree| tree.entries.get(row_id))
                                                .cloned()
                                        });
                                        if let Some(entry) = entry {
                                            if entry.kind.is_dir() {
                                                if explorer_mode == MobileExplorerMode::Layered {
                                                    app.mobile_folder_stack.update(|stack| {
                                                        stack.push(row_id.to_string())
                                                    });
                                                } else {
                                                    app.file_trees.update(|trees| {
                                                        if let Some(tree) =
                                                            trees.get_mut(&action_ws)
                                                        {
                                                            tree.toggle_expand(row_id);
                                                        }
                                                    });
                                                }
                                            } else {
                                                app.open_document(
                                                    &action_win,
                                                    &action_ws,
                                                    row_id,
                                                    None,
                                                );
                                            }
                                        }
                                    }
                                    ListAction::Menu(action) => {
                                        let path = row_id.to_string();
                                        match action.as_str() {
                                            value if value == t(locale, "重命名", "Rename") => {
                                                app.open_modal(
                                                    action_win.clone(),
                                                    ModalRequest::RenameEntry {
                                                        workspace_id: action_ws.clone(),
                                                        rel_path: path,
                                                    },
                                                )
                                            }
                                            value
                                                if value == t(locale, "创建副本", "Duplicate") =>
                                            {
                                                let _ = app.duplicate_file_entry(&action_ws, &path);
                                            }
                                            value if value == t(locale, "剪切", "Cut") => app
                                                .set_clipboard(
                                                    &action_ws,
                                                    vec![path],
                                                    ClipboardMode::Cut,
                                                ),
                                            value if value == t(locale, "复制", "Copy") => app
                                                .set_clipboard(
                                                    &action_ws,
                                                    vec![path],
                                                    ClipboardMode::Copy,
                                                ),
                                            value
                                                if value
                                                    == t(locale, "移动到...", "Move To...") =>
                                            {
                                                app.open_modal(
                                                    action_win.clone(),
                                                    ModalRequest::TransferEntries {
                                                        workspace_id: action_ws.clone(),
                                                        paths: vec![path],
                                                        copy: false,
                                                    },
                                                )
                                            }
                                            value
                                                if value
                                                    == t(locale, "复制到...", "Copy To...") =>
                                            {
                                                app.open_modal(
                                                    action_win.clone(),
                                                    ModalRequest::TransferEntries {
                                                        workspace_id: action_ws.clone(),
                                                        paths: vec![path],
                                                        copy: true,
                                                    },
                                                )
                                            }
                                            value if value == t(locale, "查看详情", "Details") => {
                                                app.open_modal(
                                                    action_win.clone(),
                                                    ModalRequest::EntryDetails {
                                                        workspace_id: action_ws.clone(),
                                                        rel_path: path,
                                                    },
                                                )
                                            }
                                            value if value == t(locale, "删除", "Delete") => {
                                                confirm_mobile_delete(
                                                    app,
                                                    action_ws.clone(),
                                                    vec![path],
                                                )
                                            }
                                            _ => {}
                                        }
                                    }
                                    _ => {}
                                }
                            },
                        ));
                    }
                }

                let fab_ws_id = active_ws.as_ref().map(|w| w.id.clone());
                let fab_win_id = window_id.clone();
                let fab_parent = cur_dir.clone();

                let all = !visible.is_empty() && visible == selected;
                let right = if is_multi {
                    vec![
                        HeaderItem::new(if all {
                            t(locale, "取消全选", "Deselect All")
                        } else {
                            t(locale, "全选", "Select All")
                        })
                        .shares_background(false)
                        .on_press(move || {
                            selected_paths.set(if all {
                                BTreeSet::new()
                            } else {
                                visible.clone()
                            })
                        }),
                        HeaderItem::new(t(locale, "完成", "Done"))
                            .shares_background(false)
                            .on_press(move || {
                                multi_select.set(false);
                                selected_paths.set(BTreeSet::new());
                            }),
                    ]
                } else {
                    vec![HeaderItem::symbol("ellipsis").menu(items)]
                };
                nav_page()
                    .on_dismiss(move || {
                        if !dismiss_dir.is_empty()
                            && app
                                .mobile_folder_stack
                                .with_untracked(|stack| stack.last() == Some(&dismiss_dir))
                        {
                            app.mobile_folder_stack.update(|s| {
                                s.pop();
                            });
                            multi_select.set(false);
                        }
                    })
                    .title(if cur_dir.is_empty() {
                        String::new()
                    } else {
                        entry_file_name(&cur_dir).to_string()
                    })
                    .header_left_items(left)
                    .header_right_items(right)
                    .child(
                        view()
                            .relative()
                            .flex_1()
                            .flex_col()
                            .when_some(clipboard_bar, |v, bar| v.child(bar))
                            .child(entries_list)
                            .when_some(multi_bar, |v, bar| v.child(bar))
                            .when_some(fab_ws_id.filter(|_| !is_multi), |v, id| {
                                v.child(
                                    view()
                                        .absolute()
                                        .right(px(20.))
                                        .bottom(px(if cfg!(target_os = "ios") {
                                            108.
                                        } else {
                                            18.
                                        }))
                                        .child(ui::system_button_with_size(
                                            "",
                                            ui::SystemButtonStyle::Glass,
                                            false,
                                            (52., 52.),
                                            Some("square.and.pencil"),
                                            move || {
                                                let name = app.file_trees.with_untracked(|trees| {
                                                    trees.get(&id).map(|tree| {
                                                        tree.unique_name_in(
                                                            &fab_parent,
                                                            t(locale, "未命名.md", "Untitled.md"),
                                                        )
                                                    })
                                                });
                                                if name.is_none_or(|name| {
                                                    app.create_note_entry(
                                                        &fab_win_id,
                                                        &id,
                                                        &fab_parent,
                                                        &name,
                                                        true,
                                                    )
                                                    .is_err()
                                                }) {
                                                    app.open_modal(
                                                        fab_win_id.clone(),
                                                        ModalRequest::CreateEntry {
                                                            workspace_id: id.clone(),
                                                            parent_dir: fab_parent.clone(),
                                                            is_folder: false,
                                                        },
                                                    );
                                                }
                                            },
                                        )),
                                )
                            }),
                    )
                    .into_element()
            })
        },
    ))
}

fn render_mobile_search_tab(app: AppState, window_id: String) -> impl IntoElement {
    let notice = signal(None::<String>);
    let query = signal(
        app.search_options
            .with_untracked(|options| options.query.clone()),
    );
    let locale = app.locale();
    let win_replace = window_id.clone();
    let win_results = window_id.clone();
    let show_replace_sig = computed(move || app.search_options.with(|o| o.show_replace));
    let flags_sig = computed(move || {
        app.search_options
            .with(|o| (o.case_sensitive, o.use_regex, o.show_replace))
    });

    view().flex_1().child(
        scroll().flex_1().child(
            view()
                .flex_col()
                .gap_3()
                .p_4()
                .child(ui::search_field(
                    query,
                    t(locale, "搜索笔记内容...", "Search notes..."),
                    move |value| app.search_options.update(|options| options.query = value),
                    move || app.search_options.update(|options| options.query.clear()),
                ))
                .child(dynamic(move || {
                    let value = query.get();
                    if app.search_options.with_untracked(|o| o.query != value) {
                        app.search_options.update(|o| o.query = value);
                    }
                    view().hidden()
                }))
                .child(dynamic(move || {
                    let locale = app.locale();
                    let (case_sensitive, use_regex, show_replace) = flags_sig.get();
                    view()
                        .flex_row()
                        .gap_2()
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(if case_sensitive {
                                    ui::ButtonVariant::Default
                                } else {
                                    ui::ButtonVariant::Secondary
                                })
                                .on_press(move |_: &ui::PressEvent| {
                                    app.search_options
                                        .update(|o| o.case_sensitive = !o.case_sensitive);
                                })
                                .child("Aa"),
                        )
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(if use_regex {
                                    ui::ButtonVariant::Default
                                } else {
                                    ui::ButtonVariant::Secondary
                                })
                                .on_press(move |_: &ui::PressEvent| {
                                    app.search_options.update(|o| o.use_regex = !o.use_regex);
                                })
                                .child(".*"),
                        )
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(if show_replace {
                                    ui::ButtonVariant::Default
                                } else {
                                    ui::ButtonVariant::Ghost
                                })
                                .on_press(move |_: &ui::PressEvent| {
                                    app.search_options
                                        .update(|o| o.show_replace = !o.show_replace);
                                })
                                .child(t(locale, "替换", "Replace")),
                        )
                        .into_element()
                }))
                .child(dynamic(move || {
                    if !show_replace_sig.get() {
                        return view().hidden().into_element();
                    }
                    let locale = app.locale();
                    let win_rep = win_replace.clone();
                    view()
                        .flex_row()
                        .gap_2()
                        .child(
                            view().flex_1().child(
                                ui::input()
                                    .accessibility_label(t(
                                        locale,
                                        "移动替换内容",
                                        "Mobile Replace Text",
                                    ))
                                    .value(move || {
                                        Some(SharedString::from(
                                            app.search_options.with(|o| o.replace.clone()),
                                        ))
                                    })
                                    .placeholder(t(locale, "替换为...", "Replace with..."))
                                    .on_change(move |v: &String| {
                                        app.search_options.update(|o| o.replace = v.clone());
                                    }),
                            ),
                        )
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .on_press(move |_: &ui::PressEvent| {
                                    if let Some(ws) = app.workspace_for_window(&win_rep) {
                                        match app.replace_in_workspace(&ws.id, None) {
                                            Ok(n) => notice.set(Some(format!(
                                                "{} {n} {}",
                                                t(locale, "已替换", "Replaced"),
                                                t(locale, "处", "occurrence(s)")
                                            ))),
                                            Err(err) => notice.set(Some(err)),
                                        }
                                    }
                                })
                                .child(t(locale, "全部替换", "Replace All")),
                        )
                        .into_element()
                }))
                .child(dynamic(move || {
                    notice
                        .get()
                        .map(|m| {
                            text(m)
                                .text_size(px(12.))
                                .text_color(|| app_theme().primary)
                                .into_element()
                        })
                        .unwrap_or_else(|| view().hidden().into_element())
                }))
                .child(dynamic(move || {
                    let locale = app.locale();
                    let Some(ws) = app.workspace_for_window(&win_results) else {
                        return view().hidden().into_element();
                    };
                    let opts = app.search_options.get();
                    let outcome = app.search_workspace(&ws.id);
                    let mut results = view().flex_col().gap_2();
                    if let Some(err) = outcome.error {
                        results = results.child(
                            text(err)
                                .text_size(px(12.))
                                .text_color(|| app_theme().destructive),
                        );
                    } else if !opts.query.is_empty() {
                        results = results.child(
                            text(format!(
                                "{} {} {} {}",
                                outcome.groups.len(),
                                t(locale, "个文件中有", "file(s),"),
                                outcome.total_matches,
                                t(locale, "个结果", "match(es)")
                            ))
                            .text_size(px(12.))
                            .text_color(|| app_theme().muted_foreground),
                        );
                        for g in outcome.groups {
                            let mut card = view()
                                .flex_col()
                                .gap_1()
                                .p_3()
                                .rounded(px(12.))
                                .bg(|| app_theme().card)
                                .border_1()
                                .border_color(|| app_theme().border)
                                .overflow_hidden()
                                .child(
                                    text(format!("📄 {}", g.path))
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD),
                                );
                            for m in g.matches {
                                let win_open = win_results.clone();
                                let ws_open = ws.id.clone();
                                let path_open = g.path.clone();
                                let line_no = m.line;
                                let trimmed = m.line_text.trim();
                                let preview: String = if trimmed.chars().count() > 36 {
                                    format!("{}…", trimmed.chars().take(35).collect::<String>())
                                } else {
                                    trimmed.to_string()
                                };
                                card = card.child(
                                    view().w_full().min_w(px(0.)).overflow_hidden().child(
                                        ui::button()
                                            .w_full()
                                            .justify_start()
                                            .size(ui::Size::Sm)
                                            .variant(ui::ButtonVariant::Ghost)
                                            .on_press(move |_: &ui::PressEvent| {
                                                app.open_document(
                                                    &win_open,
                                                    &ws_open,
                                                    &path_open,
                                                    Some(line_no),
                                                );
                                            })
                                            .child(
                                                text(format!("L{}: {preview}", m.line))
                                                    .text_size(px(12.))
                                                    .truncate(),
                                            ),
                                    ),
                                );
                            }
                            results = results.child(card);
                        }
                    }
                    results.into_element()
                })),
        ),
    )
}

fn render_mobile_recent_tab(app: AppState, window_id: String) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let recents = app.recent_documents();

        let mut list = view().flex_col().gap_2();
        if recents.is_empty() {
            list = list.child(
                text(t(locale, "暂无最近打开的文档", "No recent documents yet"))
                    .text_size(px(13.))
                    .text_color(|| app_theme().muted_foreground),
            );
        } else {
            for doc in recents {
                let win_open = window_id.clone();
                let ws_id = doc.workspace_id.clone();
                let rel_path = doc.rel_path.clone();
                let label = if doc.is_dirty() {
                    format!("{} {} ●", doc.kind.icon_glyph(), doc.title)
                } else {
                    format!("{} {}", doc.kind.icon_glyph(), doc.title)
                };
                list = list.child(
                    view()
                        .flex_col()
                        .gap_1()
                        .p_3()
                        .rounded(px(12.))
                        .bg(|| app_theme().card)
                        .border_1()
                        .border_color(|| app_theme().border)
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Ghost)
                                .on_press(move |_: &ui::PressEvent| {
                                    app.open_document(&win_open, &ws_id, &rel_path, None);
                                })
                                .child(label),
                        )
                        .child(
                            text(doc.rel_path)
                                .text_size(px(12.))
                                .text_color(|| app_theme().muted_foreground),
                        ),
                );
            }
        }

        view()
            .flex_1()
            .flex_col()
            .child(
                view()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(|| app_theme().border)
                    .child(
                        text(t(locale, "最近文档", "Recent"))
                            .text_size(px(20.))
                            .font_weight(FontWeight::BOLD),
                    ),
            )
            .child(scroll().flex_1().child(view().p_4().child(list)))
            .into_element()
    })
}

fn render_mobile_settings_tab(app: AppState, window_id: String) -> impl IntoElement {
    let page = signal(None::<SettingsPageId>);
    let locale = app.locale();
    nav_stack()
        .flex_1()
        .child(
            nav_page()
                .title(t(locale, "设置", "Settings"))
                .header_large_title(true)
                .header_transparent(true)
                .header_background_on_scroll(true)
                .child(settings::mobile_settings_home(
                    app,
                    window_id.clone(),
                    move |id| page.set(Some(id)),
                )),
        )
        .child(when(
            move || page.get().is_some(),
            move || {
                let id = page.get().unwrap();
                nav_page()
                    .title(settings::settings_page_title(app, id))
                    .on_dismiss(move || page.set(None))
                    .child(settings::pages::mobile_page(app, window_id.clone(), id))
            },
        ))
}

/// 移动端常驻底栏导航外壳（推入编辑器/媒体预览页时自动隐藏底部 `ui::tab_bar` 与 FAB）。
pub fn mobile_shell(app: AppState, window_id: String) -> impl IntoElement {
    let win_content = window_id.clone();
    let multi_select = signal(false);
    let grouped = signal(true);

    view()
        .flex_1()
        .flex_col()
        .bg(|| app_theme().background)
        .text_color(|| app_theme().foreground)
        // 原生 UITabBar / Android 导航栏本身已包含底部 Home Indicator 安全区，
        // 根容器仅保留顶部与左右安全区，避免在底栏下方叠出双倍空白；推入编辑页隐藏底栏时再自行应用 pb_safe_area。
        .px_safe_area()
        .child(view().flex_1().min_h(px(0.)).child(dynamic(move || {
            if let Some(doc_id) = app.mobile_active_doc_id.get() {
                return render_mobile_editor_page(app, win_content.clone(), doc_id).into_element();
            }

            let active = app.mobile_active_tab.get();
            let locale = app.locale();
            match active {
                MobileNavTabId::Notes => {
                    render_notes_tab(app, win_content.clone(), multi_select, grouped).into_element()
                }
                MobileNavTabId::Workspaces => {
                    workspace::manager_view::workspace_manager_view(app, win_content.clone(), false)
                        .into_element()
                }
                MobileNavTabId::Search => nav_stack()
                    .flex_1()
                    .child(
                        nav_page()
                            .title(t(locale, "搜索", "Search"))
                            .header_large_title(true)
                            .child(render_mobile_search_tab(app, win_content.clone())),
                    )
                    .into_element(),
                MobileNavTabId::Recent => {
                    render_mobile_recent_tab(app, win_content.clone()).into_element()
                }
                MobileNavTabId::Settings => {
                    render_mobile_settings_tab(app, win_content.clone()).into_element()
                }
            }
        })))
        .child(
            view()
                .when(cfg!(target_os = "ios"), |v| {
                    v.absolute().bottom(px(0.)).left(px(0.)).right(px(0.))
                })
                .child(
                    ui::tab_bar()
                        .hidden(move || {
                            app.mobile_active_doc_id.get().is_some() || multi_select.get()
                        })
                        .items(move || {
                            let locale = app.locale();
                            app.ui_prefs.with(|p| {
                                p.mobile_nav
                                    .pinned_tabs
                                    .iter()
                                    .map(|&tab| {
                                        TabBarItem::new(tab.label(locale)).icon(
                                            TabIcon::svg_with_fallback(
                                                tab.svg_markup(),
                                                tab.sf_symbol(),
                                            ),
                                        )
                                    })
                                    .collect::<Vec<_>>()
                            })
                        })
                        .selected_index(move || {
                            let active = app.mobile_active_tab.get();
                            app.ui_prefs.with(|p| {
                                p.mobile_nav
                                    .pinned_tabs
                                    .iter()
                                    .position(|&t| t == active)
                                    .unwrap_or(0)
                            }) as u32
                        })
                        .minimize_on_scroll(move || {
                            app.ui_prefs.with(|p| p.mobile_nav.minimize_on_scroll)
                        })
                        .on_change(move |idx: &u32| {
                            let target = app.ui_prefs.with(|p| {
                                p.mobile_nav
                                    .pinned_tabs
                                    .get(*idx as usize)
                                    .copied()
                                    .unwrap_or(MobileNavTabId::Notes)
                            });
                            app.mobile_active_tab.set(target);
                        }),
                ),
        )
}

/// 按设备所在时区的日历日期归档，跨夏令时也使用自然日。
fn group_notes(
    model: &mut ListModel,
    entries: &[(crate::state::ExplorerEntry, usize, bool)],
    l: crate::i18n::Locale,
    today: chrono::NaiveDate,
) {
    use chrono::{Datelike, Local, TimeZone};
    let mut groups = std::collections::BTreeMap::new();
    for (row, (entry, _, _)) in model.sections.remove(0).rows.into_iter().zip(entries) {
        let date = entry
            .modified_at
            .map(crate::state::workspace_state::normalize_timestamp_ms)
            .and_then(|v| i64::try_from(v).ok())
            .and_then(|v| Local.timestamp_millis_opt(v).single())
            .map(|d| d.date_naive());
        let (key, title) = match date {
            None => (i64::MAX, t(l, "更早", "Earlier").to_owned()),
            Some(d) => match (today - d).num_days() {
                ..=0 => (0, t(l, "今天", "Today").into()),
                1 => (1, t(l, "昨天", "Yesterday").into()),
                2..=6 => (2, t(l, "过去 7 天", "Previous 7 Days").into()),
                7..=29 => (3, t(l, "过去 30 天", "Previous 30 Days").into()),
                _ if d.year() == today.year() => (
                    20 - i64::from(d.month()),
                    if l.is_zh() {
                        format!("{}月", d.month())
                    } else {
                        d.format("%B").to_string()
                    },
                ),
                _ => (
                    100 + i64::from(today.year() - d.year()),
                    d.year().to_string(),
                ),
            },
        };
        groups
            .entry(key)
            .or_insert_with(|| ListSection::new(&format!("date-{key}"), &title))
            .rows
            .push(row);
    }
    model.sections = groups.into_values().collect();
}

#[cfg(test)]
mod mobile_note_list_tests {
    use super::*;

    fn entry(path: &str, name: &str, kind: EntryKind) -> crate::state::ExplorerEntry {
        crate::state::ExplorerEntry {
            path: path.into(),
            name: name.into(),
            parent: String::new(),
            kind,
            size_bytes: 0,
            modified_at: None,
            content: None,
        }
    }

    #[test]
    fn native_note_rows_keep_paths_titles_icons_and_menu_actions() {
        let rows = vec![
            (entry("Ideas", "Ideas", EntryKind::Directory), 0, true),
            (entry("hello.md", "hello.md", EntryKind::Markdown), 0, false),
            (entry("cover.png", "cover.png", EntryKind::Image), 0, false),
        ];
        let model = mobile_note_list_model(
            &rows,
            MobileExplorerMode::Layered,
            false,
            &BTreeSet::new(),
            crate::i18n::Locale::En,
        );
        let mapped: Vec<_> = model.sections[0]
            .rows
            .iter()
            .map(|row| (row.id.as_str(), row.title.as_str(), row.kind.clone()))
            .collect();
        assert_eq!(mapped[0].0, "Ideas");
        assert_eq!(mapped[0].1, "Ideas");
        assert_eq!(mapped[1].0, "hello.md");
        assert!(mapped[1].1.contains("hello.md"));
        assert_eq!(mapped[2].0, "cover.png");
        assert!(mapped[2].1.contains("cover.png"));
        assert!(
            mapped
                .iter()
                .all(|(_, _, kind)| matches!(kind, nsh_components::ui::ListKind::Navigation))
        );
        assert_eq!(
            model.sections[0].rows[0].menu.as_ref().unwrap()[0],
            "Rename"
        );
        assert_eq!(
            model.sections[0].rows[0].menu.as_ref().unwrap()[7],
            "Delete"
        );
    }

    #[test]
    fn native_note_rows_preserve_tree_depth_and_selection() {
        let rows = vec![(entry("folder/a.md", "a.md", EntryKind::Markdown), 2, false)];
        let selected = BTreeSet::from(["folder/a.md".to_string()]);
        let model = mobile_note_list_model(
            &rows,
            MobileExplorerMode::Tree,
            true,
            &selected,
            crate::i18n::Locale::En,
        );
        let row = &model.sections[0].rows[0];
        assert_eq!(row.id, "folder/a.md");
        assert_eq!(row.subtitle, "Level 3");
        assert!(row.selectable);
        assert!(row.checked);
        assert!(model.editing);
    }
}
