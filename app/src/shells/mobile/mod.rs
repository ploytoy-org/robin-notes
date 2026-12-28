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
        AppState, ClipboardMode, EditorViewMode, EntryKind, ExplorerSortMode, LayoutMode,
        MobileExplorerMode, MobileNavTabId, ModalRequest, SettingsPageId, entry_file_name,
    },
};
use nsh_components::{
    core::prelude::*,
    theme::theme as app_theme,
    ui::{self, DropdownItem, TabBarItem, TabIcon},
};
use std::collections::BTreeSet;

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

fn render_notes_tab(app: AppState, window_id: String) -> impl IntoElement {
    let multi_select = signal(false);
    let selected_paths = signal(BTreeSet::<String>::new());

    dynamic(move || {
        let locale = app.locale();
        let active_ws = app.workspace_for_window(&window_id);
        let all_workspaces = app.workspaces.get();
        let explorer_mode = app.ui_prefs.with(|p| p.mobile_explorer_mode);
        let nav = app.ui_prefs.with(|p| p.mobile_nav.clone());
        let folder_stack = app.mobile_folder_stack.get();
        let cur_dir = if explorer_mode == MobileExplorerMode::Layered {
            folder_stack.last().cloned().unwrap_or_default()
        } else {
            String::new()
        };
        let is_multi = multi_select.get();
        let selected = selected_paths.get();
        let sort_mode = app.explorer_sort.get();

        if let Some(ws) = &active_ws {
            app.ensure_file_tree(&ws.id);
        }

        let ws_label = active_ws
            .as_ref()
            .map(|w| w.display_name.clone())
            .unwrap_or_else(|| t(locale, "选择工作区", "Select Workspace").to_string());

        // 左上角工作区快速切换与管理下拉菜单（根目录展示；逐层子目录展示 ‹ 返回）
        let mut ws_menu_items = vec![
            DropdownItem::new(
                "ws.refresh",
                t(locale, "刷新当前工作区", "Refresh Workspace"),
            ),
            DropdownItem::new(
                "ws.manage",
                t(locale, "工作区管理...", "Manage Workspaces..."),
            ),
        ];
        for ws in &all_workspaces {
            let is_current = active_ws.as_ref().is_some_and(|cur| cur.id == ws.id);
            ws_menu_items.push(
                DropdownItem::new(format!("ws.open:{}", ws.id), ws.display_name.clone())
                    .checked(is_current),
            );
        }
        ws_menu_items.push(DropdownItem::new(
            "ws.create",
            t(locale, "+ 创建 / 添加工作区", "+ Create Workspace"),
        ));

        let mut more_items = vec![
            DropdownItem::new("more.new-folder", t(locale, "新建文件夹", "New Folder")),
            DropdownItem::new(
                "more.multi-select",
                if is_multi {
                    t(locale, "退出多选编辑", "Exit Selection")
                } else {
                    t(locale, "多选编辑", "Select Items")
                },
            ),
            DropdownItem::new(
                "more.toggle-tree",
                if explorer_mode == MobileExplorerMode::Layered {
                    t(locale, "切换为 Tree 树形视图", "Switch to Tree View")
                } else {
                    t(locale, "切换为逐层列表视图", "Switch to Layered View")
                },
            ),
            DropdownItem::new(
                "more.sort-name",
                t(locale, "按名称排序 (A–Z)", "Sort by Name (A–Z)"),
            )
            .checked(sort_mode == ExplorerSortMode::NameAsc),
            DropdownItem::new(
                "more.sort-mod",
                t(locale, "按修改时间排序", "Sort by Modified"),
            )
            .checked(sort_mode == ExplorerSortMode::ModifiedDesc),
            DropdownItem::new(
                "more.create-workspace",
                t(locale, "添加 / 创建工作区", "Create Workspace"),
            ),
            DropdownItem::new(
                "more.switch-desktop",
                t(locale, "切换至桌面工作台布局", "Switch to Desktop Layout"),
            ),
        ];
        for tab in MobileNavTabId::ALL {
            if !nav.is_pinned(tab) {
                more_items.push(DropdownItem::new(
                    format!("more.goto:{tab:?}"),
                    tab.label(locale),
                ));
            }
        }

        let win_ws_menu = window_id.clone();
        let win_more_menu = window_id.clone();
        let ws_id_more = active_ws.as_ref().map(|w| w.id.clone());
        let cur_dir_more = cur_dir.clone();

        let top_left = if explorer_mode == MobileExplorerMode::Layered && !folder_stack.is_empty() {
            let folder_title = entry_file_name(&cur_dir);
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .child(
                    ui::button()
                        .size(ui::Size::Sm)
                        .variant(ui::ButtonVariant::Ghost)
                        .on_press(move |_: &ui::PressEvent| {
                            app.mobile_folder_stack.update(|s| {
                                s.pop();
                            });
                        })
                        .child(t(locale, "‹ 返回", "‹ Back")),
                )
                .child(
                    text(folder_title)
                        .text_size(px(15.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .truncate(),
                )
                .into_element()
        } else {
            ui::dropdown()
                .label(ws_label)
                .items(ws_menu_items)
                .on_select(move |id: &SharedString| match id.as_str() {
                    "ws.refresh" => {
                        let _ = app.scan_managed_workspaces();
                    }
                    "ws.manage" => {
                        if app
                            .ui_prefs
                            .with(|p| p.mobile_nav.is_pinned(MobileNavTabId::Workspaces))
                        {
                            app.mobile_active_tab.set(MobileNavTabId::Workspaces);
                        } else {
                            app.open_modal(win_ws_menu.clone(), ModalRequest::WorkspaceManager);
                        }
                    }
                    "ws.create" => {
                        app.open_modal(win_ws_menu.clone(), ModalRequest::CreateWorkspace);
                    }
                    other => {
                        if let Some(ws_id) = other.strip_prefix("ws.open:") {
                            let _ = app.open_workspace_in_window(&win_ws_menu, ws_id);
                        }
                    }
                })
                .into_element()
        };

        // 构建逐层或 Tree 文件列表
        let mut entries_list = view().flex_col().gap_2();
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
                                            let _ = app.paste_clipboard_into(&ws_paste, &dir_paste);
                                        })
                                        .child(t(locale, "粘贴到此", "Paste Here")),
                                )
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Ghost)
                                        .on_press(move |_: &ui::PressEvent| app.clipboard.set(None))
                                        .child("✕"),
                                ),
                        ),
                );
            }

            if is_multi && !selected.is_empty() {
                let paths_vec: Vec<String> = selected.iter().cloned().collect();
                let count = paths_vec.len();
                let win_move = window_id.clone();
                let ws_move = ws_id.clone();
                let paths_move = paths_vec.clone();
                let ws_del = ws_id.clone();
                let paths_del = paths_vec;

                multi_bar = Some(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px_3()
                        .py_2()
                        .rounded(px(12.))
                        .bg(|| app_theme().accent)
                        .child(
                            text(format!(
                                "{} {count} {}",
                                t(locale, "已选择", "Selected"),
                                t(locale, "项", "item(s)")
                            ))
                            .text_size(px(12.))
                            .font_weight(FontWeight::MEDIUM),
                        )
                        .child(
                            view()
                                .flex_row()
                                .gap_1()
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.open_modal(
                                                win_move.clone(),
                                                ModalRequest::TransferEntries {
                                                    workspace_id: ws_move.clone(),
                                                    paths: paths_move.clone(),
                                                    copy: false,
                                                },
                                            );
                                            multi_select.set(false);
                                            selected_paths.set(BTreeSet::new());
                                        })
                                        .child(t(locale, "移动", "Move")),
                                )
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Destructive)
                                        .on_press(move |_: &ui::PressEvent| {
                                            confirm_mobile_delete(
                                                app,
                                                ws_del.clone(),
                                                paths_del.clone(),
                                            );
                                            multi_select.set(false);
                                            selected_paths.set(BTreeSet::new());
                                        })
                                        .child(t(locale, "删除", "Delete")),
                                ),
                        ),
                );
            }

            let rows: Vec<(crate::state::ExplorerEntry, usize, bool)> = match explorer_mode {
                MobileExplorerMode::Layered => app.file_trees.with(|trees| {
                    trees
                        .get(&ws_id)
                        .map(|t| {
                            t.children_of(&cur_dir, sort_mode, true)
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
                            t.visible_tree_rows(sort_mode, true)
                                .into_iter()
                                .map(|r| (r.entry, r.depth, r.expanded))
                                .collect()
                        })
                        .unwrap_or_default()
                }),
            };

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
                for (entry, depth, expanded) in rows {
                    let path = entry.path.clone();
                    let is_dir = entry.kind.is_dir();
                    let is_checked = selected.contains(&path);
                    let indent = (depth as f32) * 16.0;

                    let leading_icon = if is_dir {
                        if explorer_mode == MobileExplorerMode::Tree {
                            if expanded { "▾ 📁" } else { "▸ 📁" }
                        } else {
                            "📁"
                        }
                    } else {
                        entry.kind.icon_glyph()
                    };
                    let row_title = format!("{leading_icon} {}", entry.name);

                    let ws_tap = ws_id.clone();
                    let win_tap = window_id.clone();
                    let path_tap = path.clone();

                    let ws_menu = ws_id.clone();
                    let win_menu = window_id.clone();
                    let path_menu = path.clone();
                    let path_check = path.clone();

                    let entry_menu = vec![
                        DropdownItem::new("m.rename", t(locale, "重命名", "Rename")),
                        DropdownItem::new("m.duplicate", t(locale, "创建副本", "Duplicate")),
                        DropdownItem::new("m.cut", t(locale, "剪切", "Cut")),
                        DropdownItem::new("m.copy", t(locale, "复制", "Copy")),
                        DropdownItem::new("m.move", t(locale, "移动到...", "Move To...")),
                        DropdownItem::new("m.copy-to", t(locale, "复制到...", "Copy To...")),
                        DropdownItem::new("m.details", t(locale, "查看详情", "Details")),
                        DropdownItem::new("m.delete", t(locale, "删除", "Delete")),
                    ];

                    entries_list = entries_list.child(
                        view().pl(px(indent)).child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .px_3()
                                .py_2()
                                .rounded(px(12.))
                                .bg(|| app_theme().card)
                                .border_1()
                                .border_color(|| app_theme().border)
                                .when(is_multi, |v| {
                                    v.child(
                                        ui::button()
                                            .size(ui::Size::Sm)
                                            .variant(if is_checked {
                                                ui::ButtonVariant::Default
                                            } else {
                                                ui::ButtonVariant::Ghost
                                            })
                                            .on_press(move |_: &ui::PressEvent| {
                                                selected_paths.update(|set| {
                                                    if !set.remove(&path_check) {
                                                        set.insert(path_check.clone());
                                                    }
                                                });
                                            })
                                            .child(if is_checked { "✓" } else { "○" }),
                                    )
                                })
                                .child(
                                    view().flex_1().min_w(px(0.)).child(
                                        ui::button()
                                            .w_full()
                                            .justify_start()
                                            .size(ui::Size::Sm)
                                            .variant(ui::ButtonVariant::Ghost)
                                            .on_press(move |_: &ui::PressEvent| {
                                                if is_dir {
                                                    if explorer_mode == MobileExplorerMode::Layered
                                                    {
                                                        app.mobile_folder_stack.update(|s| {
                                                            s.push(path_tap.clone());
                                                        });
                                                    } else {
                                                        app.file_trees.update(|trees| {
                                                            if let Some(t) = trees.get_mut(&ws_tap)
                                                            {
                                                                t.toggle_expand(&path_tap);
                                                            }
                                                        });
                                                    }
                                                } else {
                                                    app.open_document(
                                                        &win_tap, &ws_tap, &path_tap, None,
                                                    );
                                                }
                                            })
                                            .child(row_title),
                                    ),
                                )
                                .child(
                                    ui::dropdown()
                                        .label("⋯")
                                        .trigger_arrow(false)
                                        .items(entry_menu)
                                        .on_select(move |act: &SharedString| match act.as_str() {
                                            "m.rename" => app.open_modal(
                                                win_menu.clone(),
                                                ModalRequest::RenameEntry {
                                                    workspace_id: ws_menu.clone(),
                                                    rel_path: path_menu.clone(),
                                                },
                                            ),
                                            "m.duplicate" => {
                                                let _ =
                                                    app.duplicate_file_entry(&ws_menu, &path_menu);
                                            }
                                            "m.cut" => app.set_clipboard(
                                                &ws_menu,
                                                vec![path_menu.clone()],
                                                ClipboardMode::Cut,
                                            ),
                                            "m.copy" => app.set_clipboard(
                                                &ws_menu,
                                                vec![path_menu.clone()],
                                                ClipboardMode::Copy,
                                            ),
                                            "m.move" => app.open_modal(
                                                win_menu.clone(),
                                                ModalRequest::TransferEntries {
                                                    workspace_id: ws_menu.clone(),
                                                    paths: vec![path_menu.clone()],
                                                    copy: false,
                                                },
                                            ),
                                            "m.copy-to" => app.open_modal(
                                                win_menu.clone(),
                                                ModalRequest::TransferEntries {
                                                    workspace_id: ws_menu.clone(),
                                                    paths: vec![path_menu.clone()],
                                                    copy: true,
                                                },
                                            ),
                                            "m.details" => app.open_modal(
                                                win_menu.clone(),
                                                ModalRequest::EntryDetails {
                                                    workspace_id: ws_menu.clone(),
                                                    rel_path: path_menu.clone(),
                                                },
                                            ),
                                            "m.delete" => confirm_mobile_delete(
                                                app,
                                                ws_menu.clone(),
                                                vec![path_menu.clone()],
                                            ),
                                            _ => {}
                                        }),
                                ),
                        ),
                    );
                }
            }
        }

        let fab_ws_id = active_ws.as_ref().map(|w| w.id.clone());
        let fab_win_id = window_id.clone();
        let fab_parent = cur_dir.clone();

        view()
            .relative()
            .flex_1()
            .flex_col()
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_3()
                    .border_b_1()
                    .border_color(|| app_theme().border)
                    .child(top_left)
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(ui::ButtonVariant::Secondary)
                                    .on_press(move |_: &ui::PressEvent| {
                                        let next = match app
                                            .ui_prefs
                                            .with(|p| p.mobile_explorer_mode)
                                        {
                                            MobileExplorerMode::Layered => MobileExplorerMode::Tree,
                                            MobileExplorerMode::Tree => MobileExplorerMode::Layered,
                                        };
                                        app.set_mobile_explorer_mode(next);
                                    })
                                    .child(if explorer_mode == MobileExplorerMode::Layered {
                                        t(locale, "Tree", "Tree")
                                    } else {
                                        t(locale, "逐层", "Layered")
                                    }),
                            )
                            .child(
                                ui::dropdown()
                                    .label("⋯")
                                    .trigger_arrow(false)
                                    .items(more_items)
                                    .on_select(move |id: &SharedString| match id.as_str() {
                                        "more.new-folder" => {
                                            if let Some(ws_id) = ws_id_more.clone() {
                                                app.open_modal(
                                                    win_more_menu.clone(),
                                                    ModalRequest::CreateEntry {
                                                        workspace_id: ws_id,
                                                        parent_dir: cur_dir_more.clone(),
                                                        is_folder: true,
                                                    },
                                                );
                                            }
                                        }
                                        "more.multi-select" => {
                                            let next = !multi_select.get_untracked();
                                            multi_select.set(next);
                                            if !next {
                                                selected_paths.set(BTreeSet::new());
                                            }
                                        }
                                        "more.toggle-tree" => {
                                            let next =
                                                match app.ui_prefs.with(|p| p.mobile_explorer_mode)
                                                {
                                                    MobileExplorerMode::Layered => {
                                                        MobileExplorerMode::Tree
                                                    }
                                                    MobileExplorerMode::Tree => {
                                                        MobileExplorerMode::Layered
                                                    }
                                                };
                                            app.set_mobile_explorer_mode(next);
                                        }
                                        "more.sort-name" => {
                                            app.explorer_sort.set(ExplorerSortMode::NameAsc);
                                        }
                                        "more.sort-mod" => {
                                            app.explorer_sort.set(ExplorerSortMode::ModifiedDesc);
                                        }
                                        "more.create-workspace" => {
                                            app.open_modal(
                                                win_more_menu.clone(),
                                                ModalRequest::CreateWorkspace,
                                            );
                                        }
                                        "more.switch-desktop" => {
                                            app.set_layout_mode(LayoutMode::Desktop);
                                        }
                                        other => {
                                            if other == "more.goto:Workspaces" {
                                                app.open_modal(
                                                    win_more_menu.clone(),
                                                    ModalRequest::WorkspaceManager,
                                                );
                                            }
                                        }
                                    }),
                            ),
                    ),
            )
            .child(
                scroll().flex_1().child(
                    view()
                        .flex_col()
                        .gap_3()
                        .p_4()
                        .pb(px(80.))
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(match &active_ws {
                                        Some(w) => format!(
                                            "{}: {}",
                                            t(locale, "当前工作区", "Active Workspace"),
                                            w.display_name
                                        ),
                                        None => t(locale, "尚未打开工作区", "No Workspace Open")
                                            .to_string(),
                                    })
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(|| app_theme().muted_foreground),
                                )
                                .child(
                                    text(match explorer_mode {
                                        MobileExplorerMode::Layered => {
                                            t(locale, "逐层文件夹视图", "Layered Folder View")
                                        }
                                        MobileExplorerMode::Tree => {
                                            t(locale, "Tree 树形文件夹视图", "Tree Folder View")
                                        }
                                    })
                                    .text_size(px(12.))
                                    .text_color(|| app_theme().muted_foreground),
                                ),
                        )
                        .when_some(clipboard_bar, |v, bar| v.child(bar))
                        .when_some(multi_bar, |v, bar| v.child(bar))
                        .child(entries_list),
                ),
            )
            // 右下角单图标执笔新建按钮（✎ FAB，直接拉起创建笔记 Sheet 并在创建后推入编辑器页）
            .when_some(fab_ws_id, |v, ws_id| {
                v.child(
                    view().absolute().right(px(20.)).bottom(px(18.)).child(
                        ui::button()
                            .w(px(52.))
                            .h(px(52.))
                            .rounded_full()
                            .on_press(move |_: &ui::PressEvent| {
                                app.open_modal(
                                    fab_win_id.clone(),
                                    ModalRequest::CreateEntry {
                                        workspace_id: ws_id.clone(),
                                        parent_dir: fab_parent.clone(),
                                        is_folder: false,
                                    },
                                );
                            })
                            .child(text("✎").text_size(px(20.))),
                    ),
                )
            })
            .into_element()
    })
}

fn render_mobile_search_tab(app: AppState, window_id: String) -> impl IntoElement {
    let notice = signal(None::<String>);
    let locale = app.locale();
    let win_replace = window_id.clone();
    let win_results = window_id.clone();
    let show_replace_sig = computed(move || app.search_options.with(|o| o.show_replace));
    let flags_sig = computed(move || {
        app.search_options
            .with(|o| (o.case_sensitive, o.use_regex, o.show_replace))
    });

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
                    text(t(locale, "搜索", "Search"))
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD),
                ),
        )
        .child(
            scroll().flex_1().child(
                view()
                    .flex_col()
                    .gap_3()
                    .p_4()
                    .child(
                        ui::input()
                            .accessibility_label(t(locale, "移动搜索关键词", "Mobile Search Query"))
                            .value(move || {
                                Some(SharedString::from(
                                    app.search_options.with(|o| o.query.clone()),
                                ))
                            })
                            .placeholder(t(locale, "搜索笔记内容...", "Search notes..."))
                            .on_change(move |v: &String| {
                                app.search_options.update(|o| o.query = v.clone());
                            }),
                    )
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
    let active_subpage = signal(None::<SettingsPageId>);

    dynamic(move || {
        let locale = app.locale();
        if let Some(page_id) = active_subpage.get() {
            let title = settings::settings_page_title(app, page_id);
            return view()
                .flex_1()
                .flex_col()
                .child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .px_4()
                        .py_3()
                        .border_b_1()
                        .border_color(|| app_theme().border)
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Ghost)
                                .on_press(move |_: &ui::PressEvent| active_subpage.set(None))
                                .child(t(locale, "‹ 返回", "‹ Back")),
                        )
                        .child(
                            text(title)
                                .text_size(px(16.))
                                .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(view().w(px(48.))),
                )
                .child(scroll().flex_1().child(view().p_4().child(
                    settings::pages::render_settings_page(app, window_id.clone(), page_id),
                )))
                .into_element();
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
                        text(t(locale, "设置", "Settings"))
                            .text_size(px(20.))
                            .font_weight(FontWeight::BOLD),
                    ),
            )
            .child(settings::mobile_settings_home(
                app,
                window_id.clone(),
                move |id| active_subpage.set(Some(id)),
            ))
            .into_element()
    })
}

/// 移动端常驻底栏导航外壳（推入编辑器/媒体预览页时自动隐藏底部 `ui::tab_bar` 与 FAB）。
pub fn mobile_shell(app: AppState, window_id: String) -> impl IntoElement {
    let win_content = window_id.clone();

    view()
        .flex_1()
        .flex_col()
        .bg(|| app_theme().background)
        .text_color(|| app_theme().foreground)
        // 原生 UITabBar / Android 导航栏本身已包含底部 Home Indicator 安全区，
        // 根容器仅保留顶部与左右安全区，避免在底栏下方叠出双倍空白；推入编辑页隐藏底栏时再自行应用 pb_safe_area。
        .pt_safe_area()
        .px_safe_area()
        .child(view().flex_1().min_h(px(0.)).child(dynamic(move || {
            if let Some(doc_id) = app.mobile_active_doc_id.get() {
                return render_mobile_editor_page(app, win_content.clone(), doc_id).into_element();
            }

            let active = app.mobile_active_tab.get();
            let locale = app.locale();
            match active {
                MobileNavTabId::Notes => render_notes_tab(app, win_content.clone()).into_element(),
                MobileNavTabId::Workspaces => {
                    let win_create = win_content.clone();
                    view()
                        .flex_1()
                        .flex_col()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .px_4()
                                .py_3()
                                .border_b_1()
                                .border_color(|| app_theme().border)
                                .child(
                                    ui::button()
                                        .size(ui::Size::Sm)
                                        .variant(ui::ButtonVariant::Secondary)
                                        .on_press(move |_: &ui::PressEvent| {
                                            app.open_modal(
                                                win_create.clone(),
                                                ModalRequest::CreateWorkspace,
                                            );
                                        })
                                        .child("+"),
                                )
                                .child(
                                    text(t(locale, "工作区", "Workspaces"))
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::SEMIBOLD),
                                )
                                .child(view().w(px(36.))),
                        )
                        .child(workspace::manager_view::workspace_manager_view(
                            app,
                            win_content.clone(),
                            false,
                        ))
                        .into_element()
                }
                MobileNavTabId::Search => {
                    render_mobile_search_tab(app, win_content.clone()).into_element()
                }
                MobileNavTabId::Recent => {
                    render_mobile_recent_tab(app, win_content.clone()).into_element()
                }
                MobileNavTabId::Settings => {
                    render_mobile_settings_tab(app, win_content.clone()).into_element()
                }
            }
        })))
        .child(
            ui::tab_bar()
                .hidden(move || app.mobile_active_doc_id.get().is_some())
                .items(move || {
                    let locale = app.locale();
                    app.ui_prefs.with(|p| {
                        p.mobile_nav
                            .pinned_tabs
                            .iter()
                            .map(|&tab| {
                                TabBarItem::new(tab.label(locale)).icon(TabIcon::svg_with_fallback(
                                    tab.svg_markup(),
                                    tab.sf_symbol(),
                                ))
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
                .minimize_on_scroll(move || app.ui_prefs.with(|p| p.mobile_nav.minimize_on_scroll))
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
        )
}
