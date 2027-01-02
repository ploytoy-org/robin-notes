//! 桌面端三大侧边栏核心面板：
//! - 资源管理器文件树（排序、新建笔记/文件夹、展开折叠、剪切/复制/粘贴、重命名、副本、多选批量移动提示条、详情、删除确认）
//! - 工作区全文搜索与替换面板（大小写敏感 `Aa`、正则 `.*`、非法正则安全提示、按文件聚合结果、单文件/全局替换）
//! - 文档标题大纲面板（实时响应当前活跃文档 Markdown `#` 标题，点击定位行号）

use crate::{
    i18n::t,
    state::{AppState, ClipboardMode, EntryKind, ExplorerSortMode, ModalRequest, PanelId},
};
use nsh_components::{
    core::prelude::*,
    theme::theme as app_theme,
    ui::{self, DropdownItem},
};
use std::collections::BTreeSet;

fn confirm_and_delete_entries(app: AppState, ws_id: String, paths: Vec<String>) {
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

fn render_explorer_panel(app: AppState, window_id: String) -> impl IntoElement {
    let multi_select = signal(false);
    let selected_paths = signal(BTreeSet::<String>::new());

    dynamic(move || {
        let locale = app.locale();
        let ws = app.workspace_for_window(&window_id);
        let Some(ws) = ws else {
            let win_open = window_id.clone();
            return view()
                .flex_col()
                .gap_3()
                .p_4()
                .child(
                    text(t(locale, "尚未打开工作区", "No Workspace Open"))
                        .text_size(px(13.))
                        .text_color(|| app_theme().muted_foreground),
                )
                .child(
                    ui::button()
                        .size(ui::Size::Sm)
                        .on_press(move |_: &ui::PressEvent| {
                            app.open_modal(win_open.clone(), ModalRequest::WorkspaceManager);
                        })
                        .child(t(locale, "打开工作区", "Open Workspace")),
                )
                .into_element();
        };

        let ws_id = ws.id.clone();
        app.ensure_file_tree(&ws_id);

        let sort_mode = app.explorer_sort.get();
        let rows = app.file_trees.with(|trees| {
            trees
                .get(&ws_id)
                .map(|t| t.visible_tree_rows(sort_mode, true))
                .unwrap_or_default()
        });
        let active_doc_path = app
            .active_document_for_window(&window_id)
            .filter(|d| d.workspace_id == ws_id)
            .map(|d| d.rel_path);
        let is_multi = multi_select.get();
        let selected = selected_paths.get();
        let clip = app
            .clipboard
            .get()
            .filter(|c| c.workspace_id == ws_id && !c.paths.is_empty());

        let win_new_note = window_id.clone();
        let ws_new_note = ws_id.clone();
        let win_new_dir = window_id.clone();
        let ws_new_dir = ws_id.clone();
        let ws_collapse = ws_id.clone();
        let ws_refresh = ws_id.clone();
        let win_ws_mgr = window_id.clone();

        let sort_items: Vec<DropdownItem> = ExplorerSortMode::ALL
            .iter()
            .map(|&m| DropdownItem::new(format!("{m:?}"), m.label(locale)).checked(m == sort_mode))
            .collect();

        let header = view()
            .flex_col()
            .gap_2()
            .pb_2()
            .border_b_1()
            .border_color(|| app_theme().border)
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_1()
                    .child(
                        text(ws.display_name.clone())
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .truncate(),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.open_modal(win_ws_mgr.clone(), ModalRequest::WorkspaceManager);
                            })
                            .child(t(locale, "切换", "Switch")),
                    ),
            )
            .child(
                view()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .gap_1()
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Secondary)
                            .on_press(move |_: &ui::PressEvent| {
                                app.open_modal(
                                    win_new_note.clone(),
                                    ModalRequest::CreateEntry {
                                        workspace_id: ws_new_note.clone(),
                                        parent_dir: String::new(),
                                        is_folder: false,
                                    },
                                );
                            })
                            .child(t(locale, "+ 笔记", "+ Note")),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.open_modal(
                                    win_new_dir.clone(),
                                    ModalRequest::CreateEntry {
                                        workspace_id: ws_new_dir.clone(),
                                        parent_dir: String::new(),
                                        is_folder: true,
                                    },
                                );
                            })
                            .child(t(locale, "+ 目录", "+ Dir")),
                    )
                    .child(
                        ui::dropdown()
                            .label("⇅")
                            .trigger_arrow(false)
                            .items(sort_items)
                            .on_select(move |id: &SharedString| {
                                let next = match id.as_str() {
                                    "ModifiedDesc" => ExplorerSortMode::ModifiedDesc,
                                    "ModifiedAsc" => ExplorerSortMode::ModifiedAsc,
                                    "CreatedDesc" => ExplorerSortMode::CreatedDesc,
                                    "CreatedAsc" => ExplorerSortMode::CreatedAsc,
                                    "NameAsc" => ExplorerSortMode::NameAsc,
                                    "NameDesc" => ExplorerSortMode::NameDesc,
                                    _ => ExplorerSortMode::default(),
                                };
                                app.set_explorer_sort(next);
                            }),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(if is_multi {
                                ui::ButtonVariant::Default
                            } else {
                                ui::ButtonVariant::Ghost
                            })
                            .on_press(move |_: &ui::PressEvent| {
                                let next = !multi_select.get_untracked();
                                multi_select.set(next);
                                if !next {
                                    selected_paths.set(BTreeSet::new());
                                }
                            })
                            .child(t(locale, "多选", "Select")),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.file_trees.update(|trees| {
                                    if let Some(t) = trees.get_mut(&ws_collapse) {
                                        t.collapse_all();
                                    }
                                });
                            })
                            .child("⊟"),
                    )
                    .child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(ui::ButtonVariant::Ghost)
                            .on_press(move |_: &ui::PressEvent| {
                                app.refresh_file_tree(&ws_refresh);
                            })
                            .child("↻"),
                    ),
            );

        // 剪贴板粘贴提示条
        let clipboard_bar = clip.map(|c| {
            let ws_paste = ws_id.clone();
            let count = c.paths.len();
            let verb = if c.mode == ClipboardMode::Copy {
                t(locale, "复制", "Copied")
            } else {
                t(locale, "剪切", "Cut")
            };
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_1()
                .px_2()
                .py_1()
                .rounded(px(8.))
                .bg(|| app_theme().muted)
                .child(
                    text(format!("{verb} {count} {}", t(locale, "项", "item(s)")))
                        .text_size(px(11.))
                        .text_color(|| app_theme().muted_foreground),
                )
                .child(
                    view()
                        .flex_row()
                        .gap_1()
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Secondary)
                                .on_press(move |_: &ui::PressEvent| {
                                    match app.paste_clipboard_into(&ws_paste, "") {
                                        Ok(n) => app.status_banner.set(Some(format!(
                                            "{} {n} {}",
                                            t(locale, "已粘贴", "Pasted"),
                                            t(locale, "个项目", "item(s)")
                                        ))),
                                        Err(err) => app.status_banner.set(Some(err)),
                                    }
                                })
                                .child(t(locale, "粘贴到根目录", "Paste Root")),
                        )
                        .child(
                            ui::button()
                                .size(ui::Size::Sm)
                                .variant(ui::ButtonVariant::Ghost)
                                .on_press(move |_: &ui::PressEvent| app.clipboard.set(None))
                                .child("✕"),
                        ),
                )
        });

        // 多选批量移动/删除提示条（还原旧版桌面端“移动 N 个项目到...”状态条）
        let multi_bar = if is_multi && !selected.is_empty() {
            let paths_vec: Vec<String> = selected.iter().cloned().collect();
            let count = paths_vec.len();
            let win_move = window_id.clone();
            let ws_move = ws_id.clone();
            let paths_move = paths_vec.clone();
            let ws_del = ws_id.clone();
            let paths_del = paths_vec;

            Some(
                view()
                    .flex_col()
                    .gap_2()
                    .p_2()
                    .rounded(px(8.))
                    .bg(|| app_theme().accent)
                    .border_1()
                    .border_color(|| app_theme().border)
                    .child(
                        text(format!(
                            "{} {count} {}",
                            t(locale, "移动", "Move"),
                            t(locale, "个项目到...", "item(s) to...")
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
                                    .child(t(locale, "选择目标目录", "Choose Folder")),
                            )
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(ui::ButtonVariant::Destructive)
                                    .on_press(move |_: &ui::PressEvent| {
                                        confirm_and_delete_entries(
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
            )
        } else {
            None
        };

        let mut list = view().flex_col().gap_1();
        if rows.is_empty() {
            list = list.child(
                view().p_3().child(
                    text(t(locale, "当前工作区暂无文件", "Workspace is empty"))
                        .text_size(px(12.))
                        .text_color(|| app_theme().muted_foreground),
                ),
            );
        } else {
            for row in rows {
                let entry = row.entry;
                let path = entry.path.clone();
                let is_dir = entry.kind.is_dir();
                let is_active = active_doc_path.as_deref() == Some(path.as_str());
                let is_checked = selected.contains(&path);
                let indent = (row.depth as f32) * 14.0;

                let prefix = if is_dir {
                    if row.expanded { "▾ 📁" } else { "▸ 📁" }
                } else {
                    entry.kind.icon_glyph()
                };
                let display_label = format!("{prefix} {}", entry.name);

                let ws_click = ws_id.clone();
                let win_click = window_id.clone();
                let path_click = path.clone();

                let mut primary_items = Vec::new();
                if is_dir {
                    primary_items.push(DropdownItem::new(
                        "entry.new-note",
                        t(locale, "在此新建笔记", "New Note Here"),
                    ));
                    primary_items.push(DropdownItem::new(
                        "entry.new-folder",
                        t(locale, "在此新建文件夹", "New Folder Here"),
                    ));
                    if app
                        .clipboard
                        .with(|c| c.as_ref().is_some_and(|x| x.workspace_id == ws_id))
                    {
                        primary_items.push(DropdownItem::new(
                            "entry.paste",
                            t(locale, "粘贴到此文件夹", "Paste Here"),
                        ));
                    }
                } else {
                    primary_items.push(DropdownItem::new("entry.open", t(locale, "打开", "Open")));
                }
                let menu_items = vec![
                    DropdownItem::section("", primary_items),
                    DropdownItem::section(
                        "",
                        [
                            DropdownItem::new("entry.rename", t(locale, "重命名", "Rename")),
                            DropdownItem::new(
                                "entry.duplicate",
                                t(locale, "创建副本", "Duplicate"),
                            ),
                        ],
                    ),
                    DropdownItem::section(
                        "",
                        [
                            DropdownItem::new("entry.cut", t(locale, "剪切", "Cut")),
                            DropdownItem::new("entry.copy", t(locale, "复制", "Copy")),
                            DropdownItem::new("entry.move", t(locale, "移动到...", "Move To...")),
                            DropdownItem::new(
                                "entry.copy-to",
                                t(locale, "复制到...", "Copy To..."),
                            ),
                        ],
                    ),
                    DropdownItem::section(
                        "",
                        [DropdownItem::new(
                            "entry.details",
                            t(locale, "查看详情", "Details"),
                        )],
                    ),
                    DropdownItem::new("entry.delete", t(locale, "删除", "Delete"))
                        .destructive(true),
                ];

                let ws_menu = ws_id.clone();
                let win_menu = window_id.clone();
                let path_menu = path.clone();
                let path_check = path.clone();

                list = list.child(
                    view()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .gap_1()
                        .pl(px(indent))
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
                                    .variant(if is_active {
                                        ui::ButtonVariant::Secondary
                                    } else {
                                        ui::ButtonVariant::Ghost
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        if is_dir {
                                            app.file_trees.update(|trees| {
                                                if let Some(t) = trees.get_mut(&ws_click) {
                                                    t.toggle_expand(&path_click);
                                                }
                                            });
                                        } else {
                                            app.open_document(
                                                &win_click,
                                                &ws_click,
                                                &path_click,
                                                None,
                                            );
                                        }
                                    })
                                    .child(display_label),
                            ),
                        )
                        .child(
                            ui::dropdown()
                                .label("⋯")
                                .trigger_arrow(false)
                                .items(menu_items)
                                .on_select(move |action: &SharedString| match action.as_str() {
                                    "entry.open" => {
                                        app.open_document(&win_menu, &ws_menu, &path_menu, None);
                                    }
                                    "entry.new-note" => {
                                        app.open_modal(
                                            win_menu.clone(),
                                            ModalRequest::CreateEntry {
                                                workspace_id: ws_menu.clone(),
                                                parent_dir: path_menu.clone(),
                                                is_folder: false,
                                            },
                                        );
                                    }
                                    "entry.new-folder" => {
                                        app.open_modal(
                                            win_menu.clone(),
                                            ModalRequest::CreateEntry {
                                                workspace_id: ws_menu.clone(),
                                                parent_dir: path_menu.clone(),
                                                is_folder: true,
                                            },
                                        );
                                    }
                                    "entry.paste" => {
                                        match app.paste_clipboard_into(&ws_menu, &path_menu) {
                                            Ok(n) => app.status_banner.set(Some(format!(
                                                "{} {n} {}",
                                                t(locale, "已粘贴", "Pasted"),
                                                t(locale, "个项目", "item(s)")
                                            ))),
                                            Err(err) => app.status_banner.set(Some(err)),
                                        }
                                    }
                                    "entry.rename" => {
                                        app.open_modal(
                                            win_menu.clone(),
                                            ModalRequest::RenameEntry {
                                                workspace_id: ws_menu.clone(),
                                                rel_path: path_menu.clone(),
                                            },
                                        );
                                    }
                                    "entry.duplicate" => {
                                        if let Err(err) =
                                            app.duplicate_file_entry(&ws_menu, &path_menu)
                                        {
                                            app.status_banner.set(Some(err));
                                        }
                                    }
                                    "entry.cut" => {
                                        app.set_clipboard(
                                            &ws_menu,
                                            vec![path_menu.clone()],
                                            ClipboardMode::Cut,
                                        );
                                    }
                                    "entry.copy" => {
                                        app.set_clipboard(
                                            &ws_menu,
                                            vec![path_menu.clone()],
                                            ClipboardMode::Copy,
                                        );
                                    }
                                    "entry.move" => {
                                        app.open_modal(
                                            win_menu.clone(),
                                            ModalRequest::TransferEntries {
                                                workspace_id: ws_menu.clone(),
                                                paths: vec![path_menu.clone()],
                                                copy: false,
                                            },
                                        );
                                    }
                                    "entry.copy-to" => {
                                        app.open_modal(
                                            win_menu.clone(),
                                            ModalRequest::TransferEntries {
                                                workspace_id: ws_menu.clone(),
                                                paths: vec![path_menu.clone()],
                                                copy: true,
                                            },
                                        );
                                    }
                                    "entry.details" => {
                                        app.open_modal(
                                            win_menu.clone(),
                                            ModalRequest::EntryDetails {
                                                workspace_id: ws_menu.clone(),
                                                rel_path: path_menu.clone(),
                                            },
                                        );
                                    }
                                    "entry.delete" => {
                                        confirm_and_delete_entries(
                                            app,
                                            ws_menu.clone(),
                                            vec![path_menu.clone()],
                                        );
                                    }
                                    _ => {}
                                }),
                        ),
                );
            }
        }

        view()
            .flex_col()
            .gap_2()
            .p_3()
            .child(header)
            .when_some(clipboard_bar, |v, bar| v.child(bar))
            .when_some(multi_bar, |v, bar| v.child(bar))
            .child(list)
            .into_element()
    })
}

fn render_search_panel(app: AppState, window_id: String) -> impl IntoElement {
    let replace_notice = signal(None::<String>);
    let locale = app.locale();
    let win_for_results = window_id.clone();
    let win_for_replace = window_id.clone();
    let show_replace_sig = computed(move || app.search_options.with(|o| o.show_replace));
    let has_query_sig = computed(move || app.search_options.with(|o| !o.query.is_empty()));
    let flags_sig = computed(move || {
        app.search_options
            .with(|o| (o.case_sensitive, o.use_regex, o.show_replace))
    });

    view()
        .flex_col()
        .gap_2()
        .p_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(dynamic(move || {
                    let show_replace = show_replace_sig.get();
                    ui::button()
                        .size(ui::Size::Sm)
                        .variant(ui::ButtonVariant::Ghost)
                        .on_press(move |_: &ui::PressEvent| {
                            app.search_options
                                .update(|o| o.show_replace = !o.show_replace);
                        })
                        .child(if show_replace { "▾" } else { "▸" })
                        .into_element()
                }))
                .child(
                    view().flex_1().child(
                        ui::input()
                            .accessibility_label(t(locale, "搜索关键词", "Search Query"))
                            .value(move || {
                                Some(SharedString::from(
                                    app.search_options.with(|o| o.query.clone()),
                                ))
                            })
                            .placeholder(t(locale, "搜索当前工作区...", "Search workspace..."))
                            .on_change(move |v: &String| {
                                app.search_options.update(|o| o.query = v.clone());
                            }),
                    ),
                )
                .child(dynamic(move || {
                    if !has_query_sig.get() {
                        return view().hidden().into_element();
                    }
                    ui::button()
                        .size(ui::Size::Sm)
                        .variant(ui::ButtonVariant::Ghost)
                        .on_press(move |_: &ui::PressEvent| {
                            app.search_options.update(|o| o.query.clear());
                        })
                        .child("⌫")
                        .into_element()
                })),
        )
        .child(dynamic(move || {
            let locale = app.locale();
            let (case_sensitive, use_regex, show_replace) = flags_sig.get();
            view()
                .flex_row()
                .items_center()
                .gap_1()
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
            let win_rep = win_for_replace.clone();
            view()
                .flex_row()
                .items_center()
                .gap_1()
                .child(
                    view().flex_1().child(
                        ui::input()
                            .accessibility_label(t(locale, "替换内容", "Replace Text"))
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
                                    Ok(n) => replace_notice.set(Some(format!(
                                        "{} {n} {}",
                                        t(locale, "已全局替换", "Replaced all"),
                                        t(locale, "处", "occurrence(s)")
                                    ))),
                                    Err(err) => replace_notice.set(Some(err)),
                                }
                            }
                        })
                        .child(t(locale, "全部替换", "Replace All")),
                )
                .into_element()
        }))
        .child(dynamic(move || {
            replace_notice
                .get()
                .map(|msg| {
                    text(msg)
                        .text_size(px(12.))
                        .text_color(|| app_theme().primary)
                        .into_element()
                })
                .unwrap_or_else(|| view().hidden().into_element())
        }))
        .child(dynamic(move || {
            let locale = app.locale();
            let Some(ws) = app.workspace_for_window(&win_for_results) else {
                return view()
                    .p_2()
                    .child(
                        text(t(
                            locale,
                            "打开工作区后可进行全文搜索",
                            "Open a workspace to search",
                        ))
                        .text_size(px(12.))
                        .text_color(|| app_theme().muted_foreground),
                    )
                    .into_element();
            };

            let opts = app.search_options.get();
            let outcome = app.search_workspace(&ws.id);

            let mut results_col = view().flex_col().gap_2();
            if let Some(err) = outcome.error {
                results_col = results_col.child(
                    view()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded(px(8.))
                        .bg(|| app_theme().muted)
                        .child(
                            text(t(locale, "正则表达式无效", "Invalid regular expression"))
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(|| app_theme().destructive),
                        )
                        .child(
                            text(err)
                                .text_size(px(11.))
                                .text_color(|| app_theme().destructive),
                        ),
                );
            } else if !opts.query.is_empty() {
                results_col = results_col.child(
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

                for group in outcome.groups {
                    let ws_file = ws.id.clone();
                    let group_path = group.path.clone();
                    let mut file_card = view()
                        .flex_col()
                        .gap_1()
                        .p_2()
                        .rounded(px(8.))
                        .bg(|| app_theme().card)
                        .border_1()
                        .border_color(|| app_theme().border)
                        .overflow_hidden()
                        .child(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    text(format!("📄 {}", group.path))
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .truncate(),
                                )
                                .when(opts.show_replace, |v| {
                                    let ws_rep = ws_file.clone();
                                    let p_rep = group_path.clone();
                                    v.child(
                                        ui::button()
                                            .size(ui::Size::Sm)
                                            .variant(ui::ButtonVariant::Ghost)
                                            .on_press(move |_: &ui::PressEvent| {
                                                match app
                                                    .replace_in_workspace(&ws_rep, Some(&p_rep))
                                                {
                                                    Ok(n) => replace_notice.set(Some(format!(
                                                        "{} {n} {}",
                                                        t(locale, "已替换", "Replaced"),
                                                        t(locale, "处", "occurrence(s)")
                                                    ))),
                                                    Err(err) => replace_notice.set(Some(err)),
                                                }
                                            })
                                            .child(t(locale, "替换", "Replace")),
                                    )
                                }),
                        );

                    for m in group.matches {
                        let win_open = win_for_results.clone();
                        let ws_open = ws.id.clone();
                        let path_open = group.path.clone();
                        let line_no = m.line;
                        let trimmed = m.line_text.trim();
                        let preview: String = if trimmed.chars().count() > 22 {
                            format!("{}…", trimmed.chars().take(21).collect::<String>())
                        } else {
                            trimmed.to_string()
                        };
                        let snippet = format!("L{}: {preview}", m.line);
                        file_card = file_card.child(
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
                                    .child(text(snippet).text_size(px(12.)).truncate()),
                            ),
                        );
                    }
                    results_col = results_col.child(file_card);
                }
            } else {
                results_col = results_col.child(
                    text(t(
                        locale,
                        "输入关键词搜索当前工作区 Markdown 内容，支持大小写与正则。",
                        "Type to search workspace Markdown files with case and regex options.",
                    ))
                    .text_size(px(12.))
                    .text_color(|| app_theme().muted_foreground),
                );
            }

            results_col.into_element()
        }))
}

fn render_outline_panel(app: AppState, window_id: String) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let active = app.active_document_for_window(&window_id);
        let Some(doc) = active else {
            return view()
                .p_3()
                .child(
                    text(t(
                        locale,
                        "打开 Markdown 文档后将在此显示标题大纲。",
                        "Open a Markdown document to inspect headings outline.",
                    ))
                    .text_size(px(12.))
                    .text_color(|| app_theme().muted_foreground),
                )
                .into_element();
        };

        if doc.kind != EntryKind::Markdown {
            return view()
                .p_3()
                .child(
                    text(t(
                        locale,
                        "当前文件不包含 Markdown 标题结构。",
                        "No Markdown headings in current file.",
                    ))
                    .text_size(px(12.))
                    .text_color(|| app_theme().muted_foreground),
                )
                .into_element();
        }

        let headings = doc.headings();
        if headings.is_empty() {
            return view()
                .p_3()
                .child(
                    text(t(
                        locale,
                        "当前文档暂无标题",
                        "No headings in this document",
                    ))
                    .text_size(px(12.))
                    .text_color(|| app_theme().muted_foreground),
                )
                .into_element();
        }

        let mut list = view().flex_col().gap_1().p_3();
        for h in headings {
            let doc_id = doc.id.clone();
            let line = h.line;
            let indent = (h.level.saturating_sub(1) as f32) * 12.0;
            let label = format!("H{} · {}", h.level, h.text);
            list = list.child(
                view().pl(px(indent)).child(
                    ui::button()
                        .w_full()
                        .justify_start()
                        .size(ui::Size::Sm)
                        .variant(ui::ButtonVariant::Ghost)
                        .on_press(move |_: &ui::PressEvent| {
                            app.jump_document_line(&doc_id, line);
                            app.status_banner.set(Some(format!(
                                "{} {line}",
                                t(locale, "已定位至第", "Jumped to line")
                            )));
                        })
                        .child(label),
                ),
            );
        }
        list.into_element()
    })
}

/// 桌面主/辅侧边栏通用面板分发入口。
pub fn render_panel_content(app: AppState, window_id: &str, panel: PanelId) -> AnyElement {
    let win_id = window_id.to_string();
    match panel {
        PanelId::Explorer => render_explorer_panel(app, win_id).into_element(),
        PanelId::Search => render_search_panel(app, win_id).into_element(),
        PanelId::Outline => render_outline_panel(app, win_id).into_element(),
    }
}
