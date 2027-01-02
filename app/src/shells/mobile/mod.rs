//! 移动端导航栈 Shell：
//! - 常驻 `nsh_components::ui::tab_bar`（iOS 26 原生 Liquid Glass / 旧 iOS `UITabBar` / Android M3 / 桌面与 Web 回退胶囊），
//!   推入编辑器或图片预览页时自动隐藏底栏与右下角执笔新建按钮（✎ FAB）；
//! - 笔记主页支持「逐层文件夹页面栈」与「Tree 树形结构」自由切换，根目录展示工作区大标题与可折叠的快速切换菜单，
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
    ui::{self, ListAction, ListModel, ListRow, ListSection, NavPageExt, TabBarItem, TabIcon},
};
use nsh_components::{core::element::header::HeaderItem, ui::DropdownItem};
use std::collections::BTreeSet;

/// 移动端分组列表页画布底色：浅色为 `#f2f2f7` 柔和浅灰衬托白色卡片，深色为纯黑，
/// 避免 Android Material 3 动态壁纸表面色透出。
pub(crate) fn mobile_grouped_bg() -> Hsla {
    nsh_components::core::element::color(AdaptiveColor::new(rgb(0xf2f2f7), rgb(0x000000)))
}

/// 统一移动端 `NavPage` 导航栏配色与分组底色：
/// - 默认给 `NavPage` 自身设置 `mobile_grouped_bg`，确保 iOS `ScreenController.view` 原生底层在首帧挂载、
///   底栏重挂与大标题撑开间隙不会透出纯白 `systemBackgroundColor`（编辑页单独覆盖为 `app_theme().background`）；
/// - 所有平台主色着 tint，Android 显式指定底色与文字色以隔离系统动态壁纸色。
pub(crate) fn styled_mobile_nav_page() -> nsh_components::core::element::NavPage {
    nav_page()
        .bg(mobile_grouped_bg)
        .header_style_with(|s| {
            let s = s.tint_color(|| app_theme().primary);
            if cfg!(target_os = "android") {
                s.bg(|| app_theme().background)
                    .text_color(|| app_theme().foreground)
            } else {
                s
            }
        })
        .tint_header()
}

const MIN_PULL_TO_REFRESH_MS: u64 = 450;

/// 执行下拉刷新任务，并保证指示器至少展示一个最小舒适时长（兼容 wasm32）。
pub(crate) async fn run_pull_to_refresh(run: impl FnOnce()) {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let started = std::time::Instant::now();
        run();
        let min_duration = std::time::Duration::from_millis(MIN_PULL_TO_REFRESH_MS);
        if let Some(remaining) = min_duration.checked_sub(started.elapsed()) {
            timer(remaining).await;
        }
    }
    #[cfg(target_arch = "wasm32")]
    {
        run();
        timer(std::time::Duration::from_millis(MIN_PULL_TO_REFRESH_MS)).await;
    }
}

fn is_path_cut(path: &str, cut_paths: &[String]) -> bool {
    cut_paths.iter().any(|cut| {
        let cut_norm = cut.trim_matches('/');
        !cut_norm.is_empty() && (path == cut_norm || path.starts_with(&format!("{cut_norm}/")))
    })
}

struct NoteListViewConfig<'a> {
    explorer_mode: MobileExplorerMode,
    sort_mode: ExplorerSortMode,
    multi_select: bool,
    selected: &'a BTreeSet<String>,
    cut_paths: &'a [String],
    locale: crate::i18n::Locale,
    now: chrono::DateTime<chrono::Local>,
}

/// 将文件树可见行转换为 NativeList 模型。行 ID 使用工作区相对路径，供事件回调稳定定位。
fn mobile_note_list_model(
    rows: &[(crate::state::ExplorerEntry, usize, bool)],
    cfg: &NoteListViewConfig<'_>,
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
        let title = crate::state::display_entry_name(&entry.name, entry.kind.is_dir()).to_string();
        let subtitle = if cfg.explorer_mode == MobileExplorerMode::Tree && *depth > 0 {
            format!("{} {}", t(cfg.locale, "层级", "Level"), depth + 1)
        } else {
            crate::state::format_timestamp_relative_at(
                cfg.sort_mode.entry_timestamp(entry),
                cfg.now,
                cfg.locale,
            )
            .unwrap_or_else(|| t(cfg.locale, "时间未知", "Unknown time").to_string())
        };
        let mut row = ListRow::new(entry.path.clone(), title)
            .symbol(icon)
            .subtitle(&subtitle)
            .menu_items([
                DropdownItem::section(
                    "",
                    [
                        DropdownItem::new("rename", t(cfg.locale, "重命名", "Rename"))
                            .icon("pencil"),
                        DropdownItem::new("duplicate", t(cfg.locale, "创建副本", "Duplicate"))
                            .icon("doc.on.doc"),
                    ],
                ),
                DropdownItem::section(
                    "",
                    [
                        DropdownItem::new("cut", t(cfg.locale, "剪切", "Cut")).icon("scissors"),
                        DropdownItem::new("copy", t(cfg.locale, "复制", "Copy"))
                            .icon("doc.on.clipboard"),
                        DropdownItem::new("move", t(cfg.locale, "移动到...", "Move To..."))
                            .icon("folder"),
                        DropdownItem::new("copy-to", t(cfg.locale, "复制到...", "Copy To..."))
                            .icon("folder.badge.plus"),
                    ],
                ),
                DropdownItem::section(
                    "",
                    [
                        DropdownItem::new("details", t(cfg.locale, "查看详情", "Details"))
                            .icon("info.circle"),
                    ],
                ),
                DropdownItem::new("delete", t(cfg.locale, "删除", "Delete"))
                    .icon("trash")
                    .destructive(true),
            ]);
        // 仅逐层模式下的目录展示右侧披露箭头（Navigation）；文件与树形目录使用无箭头 Action 行。
        if entry.kind.is_dir() && cfg.explorer_mode == MobileExplorerMode::Layered {
            row.kind = ui::ListKind::Navigation;
        }
        if is_path_cut(&entry.path, cfg.cut_paths) {
            row = row.title_color(ui::ListColor::Muted);
        }
        row.checked = cfg.multi_select && cfg.selected.contains(&entry.path);
        row.selectable = cfg.multi_select;
        section = section.row(row);
    }
    ListModel {
        sections: vec![section],
        selected: cfg.selected.clone(),
        editing: cfg.multi_select,
        bottom_clearance: if cfg.multi_select { 100 } else { 160 },
        ..ListModel::default()
    }
}

/// 每层只高亮下一页的入口。侧滑取消不会改变页面栈。
fn opened_note_row<'a>(
    dir: &str,
    stack: &'a [String],
    document: Option<&'a str>,
) -> Option<&'a str> {
    let depth = if dir.is_empty() {
        0
    } else {
        stack.iter().position(|p| p == dir)? + 1
    };
    stack.get(depth).map(String::as_str).or(document)
}

pub(crate) fn selection_title(locale: crate::i18n::Locale, name: &str, count: usize) -> String {
    if count == 0 {
        name.to_owned()
    } else if locale.is_zh() {
        format!("已选定 {count} 项")
    } else {
        format!("{count} Selected")
    }
}

const MOBILE_COMPOSE_SVG: &str = concat!(
    "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' ",
    "stroke='currentColor' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'>",
    "<path d='M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7'/>",
    "<path d='M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z'/>",
    "</svg>"
);

fn note_selection_menu(locale: crate::i18n::Locale, count: usize) -> Vec<DropdownItem> {
    if count != 1 {
        return Vec::new();
    }
    vec![
        DropdownItem::new("rename", t(locale, "重命名", "Rename")),
        DropdownItem::new("details", t(locale, "查看详情", "Details")),
    ]
}

fn note_selection_actions(
    app: AppState,
    window: String,
    workspace: String,
    multi_select: Signal<bool>,
    selected: Signal<BTreeSet<String>>,
) -> impl IntoElement {
    let l = app.locale();
    let done = move || {
        multi_select.set(false);
        selected.set(BTreeSet::new());
    };
    let delete_ws = workspace.clone();
    let menu = dynamic(move || {
        let items = note_selection_menu(l, selected.with(BTreeSet::len));
        let disabled = items.is_empty();
        let win = window.clone();
        let ws = workspace.clone();
        ui::dropdown()
            .label(t(l, "更多操作", "More Actions"))
            .disabled(disabled)
            .native(Some(true))
            .trigger(
                ui::selection_toolbar_button(t(l, "更多", "More"), || {})
                    .icon(ui::IconName::Ellipsis)
                    .symbol("ellipsis")
                    .disabled(disabled),
            )
            .items(items)
            .on_select(move |id: &SharedString| {
                let paths = selected.get_untracked();
                let Some(path) = paths.first().filter(|_| paths.len() == 1) else {
                    return;
                };
                let req = match id.as_str() {
                    "rename" => ModalRequest::RenameEntry {
                        workspace_id: ws.clone(),
                        rel_path: path.clone(),
                    },
                    "details" => ModalRequest::EntryDetails {
                        workspace_id: ws.clone(),
                        rel_path: path.clone(),
                    },
                    _ => return,
                };
                app.open_modal(win.clone(), req);
                done();
            })
    });
    let delete = dynamic(move || {
        let ws = delete_ws.clone();
        ui::selection_toolbar_button(t(l, "删除", "Delete"), move || {
            let paths = selected.get_untracked();
            if !paths.is_empty() {
                confirm_mobile_delete(app, ws.clone(), paths.into_iter().collect(), done);
            }
        })
        .icon(ui::IconName::Trash2)
        .symbol("trash")
        .tone(ui::SelectionToolbarTone::Destructive)
        .disabled(selected.with(BTreeSet::is_empty))
    });
    ui::selection_toolbar(menu, delete)
}

/// 从笔记列表推入文档，保留列表实例和原生返回手势。
fn native_document_page(app: AppState, window: String, id: String) -> impl IntoElement {
    let l = app.locale();
    let blur_id = id.clone();
    let title_id = id.clone();
    let menu_id = id.clone();
    let body = if app.documents.with_untracked(|docs| {
        docs.get(&id)
            .is_some_and(|doc| doc.kind == EntryKind::Image)
    }) {
        media_viewer(app, id).into_element()
    } else {
        editor_surface(app, id, false).into_element()
    };
    styled_mobile_nav_page()
        .bg(|| app_theme().background)
        .title(move || {
            SharedString::from(app.documents.with(|docs| {
                docs.get(&title_id)
                    .map(|d| {
                        let shown = crate::state::display_entry_name(&d.title, false);
                        if d.is_dirty() {
                            format!("{shown} ●")
                        } else {
                            shown.to_string()
                        }
                    })
                    .unwrap_or_default()
            }))
        })
        .on_dismiss(move || {
            app.save_on_blur(&blur_id);
            app.mobile_active_doc_id.set(None);
        })
        .header_right_items(move || {
            let mut buttons = Vec::new();
            let mut items = Vec::new();
            app.documents.with(|docs| {
                let Some(doc) = docs.get(&menu_id) else {
                    return;
                };
                if doc.kind == EntryKind::Markdown {
                    let save = menu_id.clone();
                    let toggle = menu_id.clone();
                    let preview = doc.view_mode == EditorViewMode::Preview;
                    let save_doc = move || {
                        let _ = app.save_document(&save);
                    };
                    if doc.is_dirty() {
                        buttons
                            .push(HeaderItem::new(t(l, "保存", "Save")).on_press(save_doc.clone()));
                    }
                    items.push(Menu::new(t(l, "保存", "Save")).on_select(save_doc));
                    buttons.push(
                        HeaderItem::new(if preview {
                            t(l, "源码", "Source")
                        } else {
                            t(l, "预览", "Preview")
                        })
                        .on_press(move || {
                            if !preview {
                                app.save_on_blur(&toggle);
                            }
                            app.set_document_view_mode(
                                &toggle,
                                if preview {
                                    EditorViewMode::Source
                                } else {
                                    EditorViewMode::Preview
                                },
                            )
                        }),
                    );
                }
                let win = window.clone();
                let ws = doc.workspace_id.clone();
                let path = doc.rel_path.clone();
                items.push(
                    Menu::new(t(l, "文件属性详情", "File Details")).on_select(move || {
                        app.open_modal(
                            win.clone(),
                            ModalRequest::EntryDetails {
                                workspace_id: ws.clone(),
                                rel_path: path.clone(),
                            },
                        );
                    }),
                );
            });
            items.push(Menu::new(t(l, "应用设置", "Settings")).on_select(move || {
                app.mobile_active_doc_id.set(None);
                app.mobile_active_tab.set(MobileNavTabId::Settings);
            }));
            buttons.push(HeaderItem::symbol("ellipsis").menu(items));
            buttons
        })
        // 主动缩小编辑区，避免键盘把整页连同首行一起推到导航栏上方。
        .child(
            view()
                .flex_1()
                .bg(|| app_theme().background)
                .px_safe_area()
                .pb(|| {
                    let inset = nsh_components::core::element::safe_area().bottom;
                    inset.max(nsh_components::core::element::keyboard_height())
                })
                .child(body),
        )
}

fn confirm_mobile_delete(
    app: AppState,
    ws_id: String,
    paths: Vec<String>,
    on_delete: impl FnOnce() + 'static,
) {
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
            on_delete();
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

        let shown_title = crate::state::display_entry_name(&doc.title, false);
        let title_display = if doc.is_dirty() {
            format!("{shown_title} ●")
        } else {
            shown_title.to_string()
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
            .px_safe_area()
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
) -> impl IntoElement {
    let editor_window = window_id.clone();
    let opened_document = computed(move || {
        if !cfg!(target_os = "ios") {
            return None;
        }
        let id = app.mobile_active_doc_id.get()?;
        app.documents
            .with(|docs| docs.get(&id).map(|doc| doc.rel_path.clone()))
    });
    nav_stack()
        .flex_1()
        .child(each(
            move || {
                let mut paths = vec![String::new()];
                if app.ui_prefs.with(|p| p.mobile_explorer_mode) == MobileExplorerMode::Layered {
                    paths.extend(app.mobile_folder_stack.get());
                }
                paths
            },
            |path| path.clone(),
            move |path, _| {
                let cur_dir = path.get_untracked();
                let root = cur_dir.is_empty();
                let selected_paths = signal(BTreeSet::<String>::new());
                let visible_paths = signal(BTreeSet::<String>::new());
                let model = signal(ListModel::default());
                // 状态与导航页同寿命，刷新文件树时不重置。列表只报告折叠，按钮由页面统一渲染。
                let title_collapsed = signal(false);
                let selecting = computed(move || {
                    multi_select.get()
                        && (app.ui_prefs.with(|p| p.mobile_explorer_mode)
                            == MobileExplorerMode::Tree
                            || app.mobile_folder_stack.with(|stack| {
                                stack.last().map(String::as_str).unwrap_or("") == path.get()
                            }))
                });

                let manage = {
                    let win = signal(window_id.clone());
                    move || {
                        if app.ui_prefs.with_untracked(|p| {
                            p.mobile_nav.is_pinned(MobileNavTabId::Workspaces)
                        }) {
                            app.mobile_active_tab.set(MobileNavTabId::Workspaces)
                        } else {
                            app.open_modal(win.get_untracked(), ModalRequest::WorkspaceManager);
                        }
                    }
                };

                // 列表模型响应式原地更新，避免下拉刷新、排序或编辑文件时重建原生列表打断滚动与刷新指示器。
                {
                    let win_effect = window_id.clone();
                    let dir_effect = cur_dir.clone();
                    effect(move || {
                        let locale = app.locale();
                        let active_ws = app.workspace_for_window(&win_effect);
                        let explorer_mode = app.ui_prefs.with(|p| p.mobile_explorer_mode);
                        let sort_mode = app.explorer_sort.get();
                        let folders_first = app.ui_prefs.with(|p| p.folders_first);
                        let by_date = sort_mode.effective_grouped(app.explorer_group_by_date.get())
                            && explorer_mode == MobileExplorerMode::Layered;
                        let editing = selecting.get();
                        let selected = selected_paths.get();
                        let doc = opened_document.get();
                        let opened = if editing {
                            None
                        } else {
                            app.mobile_folder_stack.with(|stack| {
                                let stack = if explorer_mode == MobileExplorerMode::Layered {
                                    stack.as_slice()
                                } else {
                                    &[]
                                };
                                opened_note_row(&dir_effect, stack, doc.as_deref()).map(str::to_owned)
                            })
                        };

                        let Some(ws) = active_ws else {
                            visible_paths.set(BTreeSet::new());
                            model.set(
                                ListModel::default().section(
                                    ListSection::new("workspace", "").row(
                                        ListRow::new(
                                            "open",
                                            t(locale, "选择工作区", "Select Workspace"),
                                        )
                                        .button(),
                                    ),
                                ),
                            );
                            return;
                        };

                        app.ensure_file_tree(&ws.id);
                        let ws_id = ws.id.clone();
                        let cut_paths: Vec<String> = app
                            .clipboard
                            .get()
                            .filter(|c| c.workspace_id == ws_id && c.mode == ClipboardMode::Cut)
                            .map(|c| c.paths)
                            .unwrap_or_default();

                        let rows: Vec<(crate::state::ExplorerEntry, usize, bool)> =
                            match explorer_mode {
                                MobileExplorerMode::Layered => app.file_trees.with(|trees| {
                                    trees
                                        .get(&ws_id)
                                        .map(|t| {
                                            t.children_of(&dir_effect, sort_mode, folders_first)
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

                        visible_paths
                            .set(rows.iter().map(|(e, _, _)| e.path.clone()).collect());
                        let now = chrono::Local::now();
                        let mut next_model = mobile_note_list_model(
                            &rows,
                            &NoteListViewConfig {
                                explorer_mode,
                                sort_mode,
                                multi_select: editing,
                                selected: &selected,
                                cut_paths: &cut_paths,
                                locale,
                                now,
                            },
                        );
                        if rows.is_empty() {
                            next_model.sections[0].rows.push(
                                ListRow::new(
                                    "empty",
                                    t(
                                        locale,
                                        "此目录为空，点击右下角按钮新建笔记。",
                                        "This folder is empty. Use the bottom-right button to create a note.",
                                    ),
                                )
                                .static_row(),
                            );
                        } else if by_date {
                            group_notes(&mut next_model, &rows, sort_mode, locale, now);
                        }
                        next_model.opened = opened;
                        model.set(next_model);
                    });
                }

                let win_title = window_id.clone();
                let dir_title = cur_dir.clone();
                let win_leading = window_id.clone();
                let win_left = window_id.clone();
                let win_right = window_id.clone();
                let dir_right = cur_dir.clone();
                let win_android_left = window_id.clone();
                let win_android_right = window_id.clone();
                let dir_android_right = cur_dir.clone();
                let win_clip = window_id.clone();
                let dir_clip = cur_dir.clone();
                let win_list = signal(window_id.clone());
                let win_refresh = window_id.clone();
                let win_multi = window_id.clone();
                let win_fab = window_id.clone();
                let dir_fab = cur_dir.clone();
                let dismiss_dir = cur_dir.clone();

                let exit_note_edit = move || {
                    multi_select.set(false);
                    selected_paths.set(BTreeSet::new());
                };
                let refresh_notes = move || {
                    let win = win_refresh.clone();
                    async move {
                        run_pull_to_refresh(move || {
                            if let Some(ws) = app.workspace_for_window(&win) {
                                app.refresh_file_tree(&ws.id);
                            }
                        })
                        .await;
                    }
                };
                let list_options = if root {
                    ui::NativeListOptions::default()
                        .navigation_page()
                        .tint_header()
                        .collapsing_leading_title(move || {
                            let locale = app.locale();
                            app.workspace_for_window(&win_leading)
                                .map(|w| w.display_name)
                                .unwrap_or_else(|| {
                                    t(locale, "选择工作区", "Select Workspace").to_string()
                                })
                        })
                        .large_title_collapsed(title_collapsed)
                        .on_refresh(refresh_notes)
                        .on_exit_edit(exit_note_edit)
                } else {
                    ui::NativeListOptions::default()
                        .navigation_page()
                        .tint_header()
                        .on_refresh(refresh_notes)
                        .on_exit_edit(exit_note_edit)
                };
                let entries_list = view().flex_1().flex_col().child(ui::native_list_with_options(
                    model,
                    false,
                    list_options,
                    move |row_id: &str, action: ListAction| {
                        let action_win = win_list.get_untracked();
                        let Some(ws) = app.workspace_for_window(&action_win) else {
                            if row_id == "open" && action == ListAction::Press {
                                manage();
                            }
                            return;
                        };
                        let action_ws = ws.id;
                        let explorer_mode =
                            app.ui_prefs.with_untracked(|p| p.mobile_explorer_mode);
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
                                let entry = app.file_trees.with_untracked(|trees| {
                                    trees
                                        .get(&action_ws)
                                        .and_then(|tree| tree.entries.get(row_id))
                                        .cloned()
                                });
                                if let Some(entry) = entry {
                                    if entry.kind.is_dir() {
                                        if explorer_mode == MobileExplorerMode::Layered {
                                            app.mobile_folder_stack
                                                .update(|stack| stack.push(row_id.to_string()));
                                        } else {
                                            app.file_trees.update(|trees| {
                                                if let Some(tree) = trees.get_mut(&action_ws) {
                                                    tree.toggle_expand(row_id);
                                                }
                                            });
                                        }
                                    } else {
                                        app.open_document(&action_win, &action_ws, row_id, None);
                                    }
                                }
                            }
                            ListAction::Menu(action) => {
                                let path = row_id.to_string();
                                match action.as_str() {
                                    "rename" => app.open_modal(
                                        action_win,
                                        ModalRequest::RenameEntry {
                                            workspace_id: action_ws,
                                            rel_path: path,
                                        },
                                    ),
                                    "duplicate" => {
                                        let _ = app.duplicate_file_entry(&action_ws, &path);
                                    }
                                    "cut" => app.set_clipboard(
                                        &action_ws,
                                        vec![path],
                                        ClipboardMode::Cut,
                                    ),
                                    "copy" => app.set_clipboard(
                                        &action_ws,
                                        vec![path],
                                        ClipboardMode::Copy,
                                    ),
                                    "move" => app.open_modal(
                                        action_win,
                                        ModalRequest::TransferEntries {
                                            workspace_id: action_ws,
                                            paths: vec![path],
                                            copy: false,
                                        },
                                    ),
                                    "copy-to" => app.open_modal(
                                        action_win,
                                        ModalRequest::TransferEntries {
                                            workspace_id: action_ws,
                                            paths: vec![path],
                                            copy: true,
                                        },
                                    ),
                                    "details" => app.open_modal(
                                        action_win,
                                        ModalRequest::EntryDetails {
                                            workspace_id: action_ws,
                                            rel_path: path,
                                        },
                                    ),
                                    "delete" => {
                                        confirm_mobile_delete(app, action_ws, vec![path], || {})
                                    }
                                    _ => {}
                                }
                            }
                            _ => {}
                        }
                    },
                ));

                styled_mobile_nav_page()
                    .header_title_align(nsh_components::core::HeaderTitleAlign::Center)
                    .header_large_title(move || root && !selecting.get())
                    .header_transparent(true)
                    .header_background_on_scroll(true)
                    .header_back_visible(move || !selecting.get())
                    .pop_on_swipe(move || !selecting.get())
                    .pop_on_back(move || !selecting.get())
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
                    .title(move || {
                        let locale = app.locale();
                        let name = if dir_title.is_empty() {
                            app.workspace_for_window(&win_title)
                                .map(|w| w.display_name)
                                .unwrap_or_else(|| {
                                    t(locale, "选择工作区", "Select Workspace").to_string()
                                })
                        } else {
                            entry_file_name(&dir_title)
                        };
                        SharedString::from(if selecting.get() {
                            selection_title(locale, &name, selected_paths.with(BTreeSet::len))
                        } else {
                            name
                        })
                    })
                    .header_left_items(move || {
                        let locale = app.locale();
                        if !selecting.get() {
                            if !root {
                                return Vec::new();
                            }
                            let active_ws = app.workspace_for_window(&win_left);
                            let workspace_name = active_ws
                                .as_ref()
                                .map(|w| w.display_name.clone())
                                .unwrap_or_else(|| {
                                    t(locale, "选择工作区", "Select Workspace").to_string()
                                });
                            let current = active_ws.as_ref().map(|w| w.id.clone());
                            let refresh = current.clone();
                            let all_workspaces = app.workspaces.get();
                            let mut workspaces = vec![
                                Menu::new(t(locale, "刷新当前工作区", "Refresh Workspace"))
                                    .on_select(move || {
                                        if let Some(id) = &refresh {
                                            app.refresh_file_tree(id);
                                        }
                                    }),
                                Menu::new(t(locale, "工作区管理", "Manage Workspaces"))
                                    .on_select(manage),
                            ];
                            if !all_workspaces.is_empty() {
                                workspaces.push(Menu::separator());
                            }
                            for ws in all_workspaces {
                                let win = win_left.clone();
                                workspaces.push(
                                    Menu::new(ws.display_name)
                                        .checked(current.as_ref() == Some(&ws.id))
                                        .on_select(move || {
                                            app.mobile_folder_stack.set(vec![]);
                                            let _ = app.open_workspace_in_window(&win, &ws.id);
                                        }),
                                );
                            }
                            let icon = MobileNavTabId::Workspaces.sf_symbol();
                            // iOS 上由 `collapsing_leading_title` 在 UIKit 主线程直接以显式
                            // `setLeftBarButtonItems:animated:YES` 执行双向过渡，避免 Rust 侧
                            // 重建 `header_left_items` 走 NSH 非动画替换导致连续拖拽时偶发跳变。
                            let item = if cfg!(target_os = "ios") {
                                HeaderItem::symbol_title(icon, workspace_name.as_str())
                            } else if title_collapsed.get() {
                                HeaderItem::symbol(icon)
                            } else {
                                HeaderItem::symbol_title(icon, workspace_name.as_str())
                            };
                            return vec![
                                item.key("notes.workspace-menu")
                                    .label(format!(
                                        "{}，{}",
                                        t(locale, "切换工作区", "Switch workspace"),
                                        workspace_name
                                    ))
                                    .menu(workspaces),
                            ];
                        }
                        let paths = visible_paths.get();
                        let all = !paths.is_empty() && selected_paths.with(|sel| sel == &paths);
                        vec![
                            HeaderItem::new(if all {
                                t(locale, "取消全选", "Deselect All")
                            } else {
                                t(locale, "全选", "Select All")
                            })
                            .disabled(paths.is_empty())
                            .on_press(move || {
                                selected_paths.set(if all { BTreeSet::new() } else { paths.clone() })
                            }),
                        ]
                    })
                    .header_right_items(move || {
                        let locale = app.locale();
                        if selecting.get() {
                            return vec![HeaderItem::new(t(locale, "完成", "Done")).on_press(
                                move || {
                                    multi_select.set(false);
                                    selected_paths.set(BTreeSet::new());
                                },
                            )];
                        }
                        let current = app.workspace_for_window(&win_right).map(|w| w.id);
                        let explorer_mode = app.ui_prefs.with(|p| p.mobile_explorer_mode);
                        let sort_mode = app.explorer_sort.get();
                        let by_date = sort_mode.effective_grouped(app.explorer_group_by_date.get())
                            && explorer_mode == MobileExplorerMode::Layered;
                        let mut items = vec![
                            Menu::new(t(locale, "选择", "Select"))
                                .on_select(move || multi_select.set(true)),
                        ];
                        if let Some(id) = current {
                            for (folder, label) in [
                                (false, t(locale, "创建笔记", "Create Note")),
                                (true, t(locale, "创建文件夹", "Create Folder")),
                            ] {
                                let win = win_right.clone();
                                let parent = dir_right.clone();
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
                            ExplorerSortMode::ALL.into_iter().map(|mode| {
                                Menu::new(mode.label(locale))
                                    .checked(mode == sort_mode)
                                    .on_select(move || app.set_explorer_sort(mode))
                            }),
                        ));
                        if explorer_mode == MobileExplorerMode::Layered {
                            items.push(Menu::submenu(
                                t(locale, "分组方式", "Group By"),
                                [
                                    Menu::new(t(locale, "按日期分组", "Group by Date"))
                                        .checked(by_date)
                                        .disabled(sort_mode.is_name_sort())
                                        .on_select(move || app.set_explorer_group_by_date(true)),
                                    Menu::new(t(locale, "不分组", "None"))
                                        .checked(!by_date)
                                        .disabled(sort_mode.is_name_sort())
                                        .on_select(move || app.set_explorer_group_by_date(false)),
                                ],
                            ));
                        }
                        items.push(Menu::separator());
                        items.push(
                            Menu::new(t(locale, "切换工作区", "Switch Workspace"))
                                .on_select(manage),
                        );
                        vec![HeaderItem::symbol("ellipsis").menu(items)]
                    })
                    .when(cfg!(target_os = "android") && root, |page| {
                        let win_for_select = win_android_left.clone();
                        page.header_left(view().pl(px(10.)).child(dynamic(move || {
                            let locale = app.locale();
                            if selecting.get() {
                                let paths = visible_paths.get();
                                let all =
                                    !paths.is_empty() && selected_paths.with(|sel| sel == &paths);
                                return ui::button()
                                    .variant(ui::ButtonVariant::Ghost)
                                    .size(ui::Size::Md)
                                    .disabled(paths.is_empty())
                                    .on_press(move |_: &_| {
                                        selected_paths.set(if all {
                                            BTreeSet::new()
                                        } else {
                                            paths.clone()
                                        });
                                    })
                                    .child(
                                        text(if all {
                                            t(locale, "取消全选", "Deselect All")
                                        } else {
                                            t(locale, "全选", "Select All")
                                        })
                                        .text_size(px(16.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(|| app_theme().primary),
                                    )
                                    .into_element();
                            }
                            let cur_id = app.workspace_for_window(&win_for_select).map(|w| w.id);
                            let ws_list = app.workspaces.get();
                            let mut menu_items = vec![
                                DropdownItem::new(
                                    "refresh",
                                    t(locale, "刷新当前工作区", "Refresh Workspace"),
                                ),
                                DropdownItem::new(
                                    "manage",
                                    t(locale, "工作区管理", "Manage Workspaces"),
                                ),
                            ];
                            if !ws_list.is_empty() {
                                menu_items.push(
                                    DropdownItem::section(
                                        t(locale, "切换工作区", "Workspaces"),
                                        ws_list.iter().map(|ws| {
                                            DropdownItem::new(
                                                format!("ws:{}", ws.id),
                                                ws.display_name.clone(),
                                            )
                                            .checked(cur_id.as_ref() == Some(&ws.id))
                                        }),
                                    )
                                    .single_selection(true),
                                );
                            }
                            let refresh_id = cur_id.clone();
                            let win_open = win_for_select.clone();
                            ui::dropdown()
                                .label(t(locale, "切换工作区", "Switch workspace"))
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
                                                .name(ui::IconName::Folder)
                                                .w(px(20.))
                                                .h(px(20.))
                                                .text_color(|| app_theme().primary),
                                        ),
                                )
                                .items(menu_items)
                                .on_select(move |id: &SharedString| match id.as_str() {
                                    "refresh" => {
                                        if let Some(ws_id) = &refresh_id {
                                            app.refresh_file_tree(ws_id);
                                        }
                                    }
                                    "manage" => manage(),
                                    other => {
                                        if let Some(ws_id) = other.strip_prefix("ws:") {
                                            app.mobile_folder_stack.set(vec![]);
                                            let _ = app.open_workspace_in_window(&win_open, ws_id);
                                        }
                                    }
                                })
                                .into_element()
                        })))
                    })
                    .when(cfg!(target_os = "android"), |page| {
                        let win_action = win_android_right.clone();
                        let dir_action = dir_android_right.clone();
                        page.header_right(dynamic(move || {
                            let locale = app.locale();
                            if selecting.get() {
                                let paths = visible_paths.get();
                                let all =
                                    !paths.is_empty() && selected_paths.with(|sel| sel == &paths);
                                return view()
                                    .flex_row()
                                    .items_center()
                                    .gap_1()
                                    .when(!root, |v| {
                                        v.child(
                                            ui::button()
                                                .variant(ui::ButtonVariant::Ghost)
                                                .size(ui::Size::Md)
                                                .disabled(paths.is_empty())
                                                .on_press(move |_: &_| {
                                                    selected_paths.set(if all {
                                                        BTreeSet::new()
                                                    } else {
                                                        paths.clone()
                                                    });
                                                })
                                                .child(
                                                    text(if all {
                                                        t(locale, "取消全选", "Deselect All")
                                                    } else {
                                                        t(locale, "全选", "Select All")
                                                    })
                                                    .text_size(px(16.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(|| app_theme().primary),
                                                ),
                                        )
                                    })
                                    .child(
                                        ui::button()
                                            .variant(ui::ButtonVariant::Ghost)
                                            .size(ui::Size::Md)
                                            .on_press(move |_: &_| {
                                                multi_select.set(false);
                                                selected_paths.set(BTreeSet::new());
                                            })
                                            .child(
                                                text(t(locale, "完成", "Done"))
                                                    .text_size(px(16.))
                                                    .font_weight(FontWeight::MEDIUM)
                                                    .text_color(|| app_theme().primary),
                                            ),
                                    )
                                    .into_element();
                            }
                            let cur_id = app.workspace_for_window(&win_action).map(|w| w.id);
                            let explorer_mode = app.ui_prefs.with(|p| p.mobile_explorer_mode);
                            let sort_mode = app.explorer_sort.get();
                            let by_date =
                                sort_mode.effective_grouped(app.explorer_group_by_date.get())
                                    && explorer_mode == MobileExplorerMode::Layered;
                            let mut actions = vec![DropdownItem::new(
                                "select",
                                t(locale, "选择", "Select"),
                            )];
                            if cur_id.is_some() {
                                actions.push(DropdownItem::new(
                                    "create-note",
                                    t(locale, "创建笔记", "Create Note"),
                                ));
                                actions.push(DropdownItem::new(
                                    "create-folder",
                                    t(locale, "创建文件夹", "Create Folder"),
                                ));
                            }
                            actions.push(
                                DropdownItem::submenu(
                                    t(locale, "排序方式", "Sort By"),
                                    ExplorerSortMode::ALL.into_iter().enumerate().map(
                                        |(idx, mode)| {
                                            DropdownItem::new(
                                                format!("sort:{idx}"),
                                                mode.label(locale),
                                            )
                                            .checked(mode == sort_mode)
                                        },
                                    ),
                                )
                                .single_selection(true),
                            );
                            if explorer_mode == MobileExplorerMode::Layered {
                                actions.push(
                                    DropdownItem::submenu(
                                        t(locale, "分组方式", "Group By"),
                                        [
                                            DropdownItem::new(
                                                "group:date",
                                                t(locale, "按日期分组", "Group by Date"),
                                            )
                                            .checked(by_date),
                                            DropdownItem::new(
                                                "group:none",
                                                t(locale, "不分组", "None"),
                                            )
                                            .checked(!by_date),
                                        ],
                                    )
                                    .single_selection(true)
                                    .disabled(sort_mode.is_name_sort()),
                                );
                            }
                            actions.push(DropdownItem::new(
                                "switch-ws",
                                t(locale, "切换工作区", "Switch Workspace"),
                            ));
                            let win_action = win_action.clone();
                            let dir_action = dir_action.clone();
                            ui::dropdown()
                                .label(t(locale, "更多操作", "More Actions"))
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
                                    "select" => multi_select.set(true),
                                    "create-note" => {
                                        if let Some(ws_id) = &cur_id {
                                            app.open_modal(
                                                win_action.clone(),
                                                ModalRequest::CreateEntry {
                                                    workspace_id: ws_id.clone(),
                                                    parent_dir: dir_action.clone(),
                                                    is_folder: false,
                                                },
                                            );
                                        }
                                    }
                                    "create-folder" => {
                                        if let Some(ws_id) = &cur_id {
                                            app.open_modal(
                                                win_action.clone(),
                                                ModalRequest::CreateEntry {
                                                    workspace_id: ws_id.clone(),
                                                    parent_dir: dir_action.clone(),
                                                    is_folder: true,
                                                },
                                            );
                                        }
                                    }
                                    "group:date" => app.set_explorer_group_by_date(true),
                                    "group:none" => app.set_explorer_group_by_date(false),
                                    "switch-ws" => manage(),
                                    other => {
                                        if let Some(idx) = other
                                            .strip_prefix("sort:")
                                            .and_then(|s| s.parse::<usize>().ok())
                                            && let Some(&mode) = ExplorerSortMode::ALL.get(idx)
                                        {
                                            app.set_explorer_sort(mode);
                                        }
                                    }
                                })
                                .into_element()
                        }))
                    })
                    .child(
                        view()
                            .relative()
                            .flex_1()
                            .flex_col()
                            .bg(mobile_grouped_bg)
                            .child(dynamic(move || {
                                let locale = app.locale();
                                let Some(ws) = app.workspace_for_window(&win_clip) else {
                                    return view().hidden().into_element();
                                };
                                let ws_id = ws.id;
                                let Some(clip) = app
                                    .clipboard
                                    .get()
                                    .filter(|c| c.workspace_id == ws_id && !c.paths.is_empty())
                                else {
                                    return view().hidden().into_element();
                                };
                                let ws_paste = ws_id;
                                let dir_paste = dir_clip.clone();
                                let count = clip.paths.len();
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
                                    )
                                    .into_element()
                            }))
                            .child(entries_list)
                            .child(when(
                                move || selecting.get(),
                                move || {
                                    let win = win_multi.clone();
                                    dynamic(move || {
                                        let Some(ws) = app.workspace_for_window(&win) else {
                                            return view().hidden().into_element();
                                        };
                                        note_selection_actions(
                                            app,
                                            win.clone(),
                                            ws.id,
                                            multi_select,
                                            selected_paths,
                                        )
                                        .into_element()
                                    })
                                },
                            ))
                            .child(when(
                                {
                                    let win_show = win_fab.clone();
                                    move || {
                                        !selecting.get()
                                            && app.workspace_for_window(&win_show).is_some()
                                    }
                                },
                                move || {
                                    let fab_parent = dir_fab.clone();
                                    let fab_win_id = win_fab.clone();
                                    let locale = app.locale();
                                    ui::floating_action_button(
                                        ui::FabIcon::Svg(MOBILE_COMPOSE_SVG),
                                        t(locale, "新建笔记", "New Note"),
                                        move || {
                                            let locale = app.locale();
                                            let Some(ws) = app.workspace_for_window(&fab_win_id)
                                            else {
                                                return;
                                            };
                                            let id = ws.id;
                                            let name =
                                                app.file_trees.with_untracked(|trees| {
                                                    trees.get(&id).map(|tree| {
                                                        tree.default_new_entry_name(
                                                            &fab_parent,
                                                            false,
                                                            locale,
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
                                                        workspace_id: id,
                                                        parent_dir: fab_parent.clone(),
                                                        is_folder: false,
                                                    },
                                                );
                                            }
                                        },
                                    )
                                    .symbol("square.and.pencil")
                                    .above_tab_bar(true)
                                },
                            )),
                    )
            },
        ))
        .child(when(
            move || cfg!(target_os = "ios") && app.mobile_active_doc_id.get().is_some(),
            move || {
                let id = app.mobile_active_doc_id.get_untracked().unwrap_or_default();
                native_document_page(app, editor_window.clone(), id)
            },
        ))
}

fn render_mobile_search_tab(app: AppState, window_id: String) -> impl IntoElement {
    let notice = signal(String::new());
    let window = signal(window_id);
    let model = signal(ListModel::default());
    let matches = signal(std::collections::HashMap::new());
    let opened = signal(None::<String>);
    let query = signal(app.search_options.with_untracked(|o| o.query.clone()));
    // 双向同步搜索栏输入与全局搜索选项，避免重入更新。
    effect(move || {
        let next = query.get();
        if app.search_options.with_untracked(|o| o.query != next) {
            notice.set(String::new());
            app.search_options.update(|o| o.query = next);
        }
    });
    effect(move || {
        let external = app.search_options.with(|o| o.query.clone());
        if query.get_untracked() != external {
            query.set(external);
        }
    });
    let outcome = computed(move || {
        let ws = app.workspace_for_window(&window.get())?;
        let results = app.search_workspace(&ws.id);
        Some((ws.id, results))
    });
    effect(move || {
        let locale = app.locale();
        let opts = app.search_options.get();
        let mut rows = ListModel {
            bottom_clearance: 100,
            ..Default::default()
        }
        .section(
            ListSection::new("options", "")
                .row(
                    ListRow::new("case", t(locale, "区分大小写", "Match case"))
                        .switch(opts.case_sensitive),
                )
                .row(
                    ListRow::new("regex", t(locale, "正则表达式", "Regular expression"))
                        .switch(opts.use_regex),
                )
                .row(
                    ListRow::new("toggle", t(locale, "替换", "Replace")).switch(opts.show_replace),
                ),
        );
        let result = outcome.get();
        let count = result.as_ref().map_or(0, |(_, out)| out.total_matches);
        if opts.show_replace {
            rows = rows.section(
                ListSection::new("replace", "")
                    .row(
                        ListRow::new("value", t(locale, "替换为", "Replace with"))
                            .input(&opts.replace, false),
                    )
                    .row(
                        ListRow::new("apply", t(locale, "全部替换", "Replace All"))
                            .button()
                            .disabled(count == 0),
                    )
                    .footer(&notice.get()),
            );
        }
        let mut links = std::collections::HashMap::new();
        let message = match result {
            None => Some(t(locale, "请先打开工作区", "Open a workspace to search").to_owned()),
            Some((_, out)) if out.error.is_some() => out.error,
            Some(_) if opts.query.is_empty() => None,
            Some(_) if count == 0 => {
                Some(t(locale, "没有找到匹配的笔记", "No matching notes").to_owned())
            }
            Some((ws, out)) => {
                let summary = if locale.is_zh() {
                    format!("{} 个文件中有 {count} 个结果", out.groups.len())
                } else {
                    format!("{count} matches in {} files", out.groups.len())
                };
                rows.sections[0].footer = summary;
                for group in out.groups {
                    let mut section =
                        ListSection::new(&format!("file:{}", group.path), &group.path);
                    for hit in group.matches {
                        let id = format!("hit:{}:{}:{}", hit.line, hit.column, group.path);
                        let mut preview = hit.line_text.trim().chars().take(90).collect::<String>();
                        if hit.line_text.trim().chars().count() > 90 {
                            preview.push('…');
                        }
                        section.rows.push(
                            ListRow::new(&id, preview)
                                .subtitle(&format!(
                                    "{} {} · {} {}",
                                    t(locale, "行", "Line"),
                                    hit.line,
                                    t(locale, "列", "Column"),
                                    hit.column
                                ))
                                .navigation(),
                        );
                        links.insert(id, (ws.clone(), group.path.clone(), hit.line));
                    }
                    rows.sections.push(section);
                }
                None
            }
        };
        if let Some(message) = message {
            rows.sections[0].footer = message;
        }
        rows.opened = app
            .mobile_active_doc_id
            .get_untracked()
            .and_then(|_| opened.get_untracked());
        matches.set(links);
        model.set(rows);
    });
    effect(move || {
        let key = app.mobile_active_doc_id.get().and_then(|_| opened.get());
        if model.with_untracked(|m| m.opened != key) {
            model.update(|m| m.opened = key);
        }
    });
    let locale = app.locale();
    let collapsible = ui::collapsible_search_scroll();
    view()
        .relative()
        .flex_1()
        .child(ui::native_list_with_options(
            model,
            false,
            ui::NativeListOptions::default()
                .navigation_page()
                .tint_header()
                .collapsible_search(collapsible.clone()),
            move |id, action| {
                let locale = app.locale();
                notice.set(String::new());
                match (id, action) {
                    ("case", ListAction::Switch(v)) => {
                        app.search_options.update(|o| o.case_sensitive = v)
                    }
                    ("regex", ListAction::Switch(v)) => {
                        app.search_options.update(|o| o.use_regex = v)
                    }
                    ("toggle", ListAction::Switch(v)) => {
                        app.search_options.update(|o| o.show_replace = v)
                    }
                    ("value", ListAction::Input(v)) => app.search_options.update(|o| o.replace = v),
                    ("apply", ListAction::Press) => {
                        let Some((ws, results)) = outcome.get_untracked() else {
                            return;
                        };
                        let options = app.search_options.get_untracked();
                        let n = results.groups.len();
                        let title = if locale.is_zh() {
                            format!("替换 {n} 个文件中的全部匹配？")
                        } else {
                            format!("Replace all matches in {n} files?")
                        };
                        spawn(async move {
                            let dialog = ui::native_dialog()
                                .title(title)
                                .description(t(
                                    locale,
                                    "将修改工作区中的笔记文件。",
                                    "This changes note files in the workspace.",
                                ))
                                .cancel("cancel", t(locale, "取消", "Cancel"))
                                .destructive("apply", t(locale, "全部替换", "Replace All"));
                            if let Ok(answer) = ui::show_native_dialog(dialog).await
                                && answer.action.as_deref() == Some("apply")
                            {
                                if app.search_options.get_untracked() != options
                                    || outcome.get_untracked() != Some((ws.clone(), results))
                                {
                                    notice.set(
                                        t(
                                            locale,
                                            "搜索结果已更改，请重试",
                                            "Results changed. Try again.",
                                        )
                                        .into(),
                                    );
                                    return;
                                }
                                notice.set(match app.replace_in_workspace(&ws, None) {
                                    Ok(n) => format!(
                                        "{} {n} {}",
                                        t(locale, "已替换", "Replaced"),
                                        t(locale, "处", "matches")
                                    ),
                                    Err(e) => e,
                                });
                            }
                        });
                    }
                    (_, ListAction::Open) => {
                        if let Some((ws, path, line)) =
                            matches.with_untracked(|m| m.get(id).cloned())
                        {
                            opened.set(Some(id.to_owned()));
                            app.open_document(&window.get_untracked(), &ws, &path, Some(line));
                        }
                    }
                    _ => {}
                }
            },
        ))
        .child(
            ui::search_bar(query, t(locale, "搜索笔记内容", "Search notes"))
                .collapsible_scroll(collapsible),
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
                let shown_title = crate::state::display_entry_name(&doc.title, false);
                let label = if doc.is_dirty() {
                    format!("{} {} ●", doc.kind.icon_glyph(), shown_title)
                } else {
                    format!("{} {}", doc.kind.icon_glyph(), shown_title)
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
            .bg(|| app_theme().background)
            .pt_safe_area()
            .px_safe_area()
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
    nav_stack()
        .flex_1()
        .child(
            styled_mobile_nav_page()
                .title(move || t(app.locale(), "设置", "Settings"))
                .header_large_title(true)
                .header_transparent(true)
                .header_background_on_scroll(true)
                .child(
                    view()
                        .flex_1()
                        .bg(mobile_grouped_bg)
                        .child(settings::mobile_settings_home(app, window_id.clone(), page)),
                ),
        )
        .child(when(
            move || page.get().is_some(),
            move || {
                let id = page.get().unwrap();
                styled_mobile_nav_page()
                    .title(move || settings::settings_page_title(app, id))
                    .header_transparent(true)
                    .header_background_on_scroll(true)
                    .on_dismiss(move || page.set(None))
                    .child(
                        view()
                            .flex_1()
                            .bg(mobile_grouped_bg)
                            .child(settings::pages::mobile_page(app, window_id.clone(), id)),
                    )
            },
        ))
}

/// 移动端常驻底栏导航外壳（推入编辑器/媒体预览页时自动隐藏底部 `ui::tab_bar` 与 FAB）。
pub fn mobile_shell(app: AppState, window_id: String) -> impl IntoElement {
    let win_content = window_id.clone();
    let multi_select = signal(false);

    view()
        .flex_1()
        .flex_col()
        .bg(mobile_grouped_bg)
        .text_color(|| app_theme().foreground)
        // 根外壳必须横向全幅铺满屏幕，由各原生导航栏、`NativeList`、`SearchBar`、`FAB` 与独立编辑页
        // 各自处理对称的左右安全区；若在外壳叠加 `px_safe_area()`，横屏时会在屏幕边缘露出空白断层并挤压导航栈。
        // 不同页签的导航栈不能按位置复用，否则 UIKit 会把根页面替换视作推入。
        .child(view().flex_1().min_h(px(0.)).child(each(
            move || vec![app.mobile_active_tab.get()],
            |tab| *tab,
            move |tab, _| {
                let active = tab.get_untracked();
                let win_content = win_content.clone();
                dynamic(move || {
                    if !(cfg!(target_os = "ios")
                        && matches!(active, MobileNavTabId::Notes | MobileNavTabId::Search))
                        && let Some(doc_id) = app.mobile_active_doc_id.get()
                    {
                        return render_mobile_editor_page(app, win_content.clone(), doc_id)
                            .into_element();
                    }

                    match active {
                        MobileNavTabId::Notes => {
                            render_notes_tab(app, win_content.clone(), multi_select).into_element()
                        }
                        MobileNavTabId::Workspaces => {
                            workspace::manager_view::workspace_manager_view(
                                app,
                                win_content.clone(),
                                false,
                                multi_select,
                            )
                            .into_element()
                        }
                        MobileNavTabId::Search => {
                            nav_stack()
                                .flex_1()
                                .child(
                                    styled_mobile_nav_page()
                                        .header_title_align(
                                            nsh_components::core::HeaderTitleAlign::Center,
                                        )
                                        .title(move || t(app.locale(), "搜索", "Search"))
                                        .header_large_title(false)
                                        .header_transparent(true)
                                        .header_background_on_scroll(true)
                                        .child(view().flex_1().bg(mobile_grouped_bg).child(
                                            render_mobile_search_tab(app, win_content.clone()),
                                        )),
                                )
                                .child(when(
                                    move || {
                                        cfg!(target_os = "ios")
                                            && app.mobile_active_doc_id.get().is_some()
                                    },
                                    {
                                        let window = win_content.clone();
                                        move || {
                                            let id = app
                                                .mobile_active_doc_id
                                                .get_untracked()
                                                .unwrap_or_default();
                                            native_document_page(app, window.clone(), id)
                                        }
                                    },
                                ))
                                .into_element()
                        }
                        MobileNavTabId::Recent => {
                            render_mobile_recent_tab(app, win_content.clone()).into_element()
                        }
                        MobileNavTabId::Settings => {
                            render_mobile_settings_tab(app, win_content.clone()).into_element()
                        }
                    }
                })
            },
        )))
        .child(
            view()
                .when(cfg!(target_os = "ios"), |v| {
                    v.absolute()
                        .inset_0()
                        .flex_col()
                        .justify_end()
                        .pointer_events(PointerEvents::BoxNone)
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
                                        let icon = TabIcon::svg_with_fallback(
                                            tab.svg_markup(),
                                            tab.sf_symbol(),
                                        );
                                        TabBarItem::new(tab.label(locale)).icon(icon)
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
                        .search_tab_index(move || {
                            app.ui_prefs.with(|p| {
                                p.mobile_nav
                                    .minimize_on_scroll
                                    .then(|| {
                                        p.mobile_nav
                                            .pinned_tabs
                                            .iter()
                                            .position(|&t| t == MobileNavTabId::Search)
                                            .map(|i| i as u32)
                                    })
                                    .flatten()
                            })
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

/// 按设备所在时区的日历日期归档，复用统一 iOS 备忘录日期分组规则并尊重排序方向。
fn group_notes(
    model: &mut ListModel,
    entries: &[(crate::state::ExplorerEntry, usize, bool)],
    sort_mode: ExplorerSortMode,
    locale: crate::i18n::Locale,
    now: chrono::DateTime<chrono::Local>,
) {
    let zipped: Vec<(ListRow, Option<u64>)> = model
        .sections
        .remove(0)
        .rows
        .into_iter()
        .zip(entries)
        .map(|(row, (entry, _, _))| (row, sort_mode.entry_timestamp(entry)))
        .collect();
    let grouped = crate::state::group_items_by_date_at(
        zipped,
        |(_, ts)| *ts,
        sort_mode.date_group_direction(),
        now,
        locale,
    );
    model.sections = grouped
        .into_iter()
        .map(|section| {
            let mut list_section =
                ListSection::new(&format!("date-{}", section.id), &section.title);
            list_section.rows = section.items.into_iter().map(|(row, _)| row).collect();
            list_section
        })
        .collect();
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
            created_at: None,
            modified_at: None,
            content: None,
        }
    }

    #[test]
    fn navigation_tracks_only_the_immediate_child_and_clears_on_pop() {
        let stack = vec!["assets".to_owned(), "assets/images".to_owned()];
        assert_eq!(opened_note_row("", &stack, None), Some("assets"));
        assert_eq!(
            opened_note_row("assets", &stack, None),
            Some("assets/images")
        );
        assert_eq!(
            opened_note_row("assets/images", &stack, Some("assets/images/a.png")),
            Some("assets/images/a.png")
        );
        assert_eq!(opened_note_row("assets", &stack[..1], None), None);
        assert_eq!(
            opened_note_row("assets/images", &stack[..1], Some("a.md")),
            None
        );
        assert_eq!(opened_note_row("", &[], None), None);
    }

    #[test]
    fn selection_menu_only_exposes_single_entry_actions() {
        use crate::i18n::Locale;
        for count in [0, 2, 34] {
            assert!(note_selection_menu(Locale::Zh, count).is_empty());
        }
        let items = note_selection_menu(Locale::Zh, 1);
        assert_eq!(
            items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>(),
            ["rename", "details"]
        );
    }

    #[test]
    fn selection_title_replaces_the_name_only_when_nonempty() {
        use crate::i18n::Locale;
        assert_eq!(selection_title(Locale::Zh, "工作区", 0), "工作区");
        assert_eq!(selection_title(Locale::Zh, "工作区", 4), "已选定 4 项");
        assert_eq!(selection_title(Locale::En, "Notes", 1), "1 Selected");
    }

    #[test]
    fn native_note_rows_keep_paths_titles_icons_and_menu_actions() {
        let rows = vec![
            (entry("Ideas", "Ideas", EntryKind::Directory), 0, true),
            (entry("hello.md", "hello.md", EntryKind::Markdown), 0, false),
            (entry("cover.png", "cover.png", EntryKind::Image), 0, false),
        ];
        let empty = BTreeSet::new();
        let model = mobile_note_list_model(
            &rows,
            &NoteListViewConfig {
                explorer_mode: MobileExplorerMode::Layered,
                sort_mode: ExplorerSortMode::ModifiedDesc,
                multi_select: false,
                selected: &empty,
                cut_paths: &[],
                locale: crate::i18n::Locale::En,
                now: chrono::Local::now(),
            },
        );
        let mapped: Vec<_> = model.sections[0]
            .rows
            .iter()
            .map(|row| (row.id.as_str(), row.title.as_str(), row.kind.clone()))
            .collect();
        assert_eq!(mapped[0].0, "Ideas");
        assert_eq!(mapped[0].1, "Ideas");
        assert_eq!(mapped[1].0, "hello.md");
        // Markdown 文件在列表标题中隐藏 .md 后缀，非 Markdown 文件保留原扩展名
        assert_eq!(mapped[1].1, "hello");
        assert_eq!(mapped[2].0, "cover.png");
        assert_eq!(mapped[2].1, "cover.png");
        // 右侧箭头（Navigation）仅目录显示，文件使用 Action 无箭头
        assert!(matches!(
            mapped[0].2,
            nsh_components::ui::ListKind::Navigation
        ));
        assert!(matches!(mapped[1].2, nsh_components::ui::ListKind::Action));
        assert!(matches!(mapped[2].2, nsh_components::ui::ListKind::Action));
        let menu = model.sections[0].rows[0].menu.as_ref().unwrap();
        assert_eq!(menu.len(), 4);
        assert!(menu[0].inline);
        assert_eq!(menu[0].items[0].id.as_str(), "rename");
        assert_eq!(menu[0].items[0].label.as_str(), "Rename");
        assert_eq!(menu[3].id.as_str(), "delete");
        assert_eq!(menu[3].label.as_str(), "Delete");
        assert!(menu[3].destructive);
        assert!(model.accepts("Ideas", &ListAction::Menu("rename".into())));
        assert!(model.accepts("Ideas", &ListAction::Menu("delete".into())));
    }

    #[test]
    fn native_note_rows_preserve_tree_depth_and_selection() {
        let rows = vec![(entry("folder/a.md", "a.md", EntryKind::Markdown), 2, false)];
        let selected = BTreeSet::from(["folder/a.md".to_string()]);
        let cut = vec!["folder/a.md".to_string()];
        let model = mobile_note_list_model(
            &rows,
            &NoteListViewConfig {
                explorer_mode: MobileExplorerMode::Tree,
                sort_mode: ExplorerSortMode::ModifiedDesc,
                multi_select: true,
                selected: &selected,
                cut_paths: &cut,
                locale: crate::i18n::Locale::En,
                now: chrono::Local::now(),
            },
        );
        let row = &model.sections[0].rows[0];
        assert_eq!(row.id, "folder/a.md");
        assert_eq!(row.title, "a");
        assert_eq!(row.subtitle, "Level 3");
        assert_eq!(row.title_color, ui::ListColor::Muted);
        assert!(row.selectable);
        assert!(row.checked);
        assert!(model.editing);
        assert!(model.bottom_clearance >= 88);
    }

    #[test]
    fn mobile_note_rows_show_ios_notes_relative_time_for_today_and_recent_dates() {
        use chrono::{Local, TimeZone};
        let now = Local
            .with_ymd_and_hms(2027, 1, 2, 19, 38, 0)
            .single()
            .unwrap();
        let ts_ms = |y, m, d, hh, mm| -> Option<u64> {
            Some(
                Local
                    .with_ymd_and_hms(y, m, d, hh, mm, 0)
                    .single()
                    .unwrap()
                    .timestamp_millis() as u64,
            )
        };

        let mut today_entry = entry("today.md", "today.md", EntryKind::Markdown);
        today_entry.modified_at = ts_ms(2027, 1, 2, 9, 5);

        let mut yesterday_entry = entry("yesterday.md", "yesterday.md", EntryKind::Markdown);
        yesterday_entry.modified_at = ts_ms(2027, 1, 1, 22, 10);

        // 2026-12-29 是星期二，距 2027-01-02 为 4 天
        let mut weekday_entry = entry("weekday.md", "weekday.md", EntryKind::Markdown);
        weekday_entry.modified_at = ts_ms(2026, 12, 29, 10, 0);

        let mut older_entry = entry("older.md", "older.md", EntryKind::Markdown);
        older_entry.modified_at = ts_ms(2026, 12, 13, 10, 0);

        let unknown_entry = entry("unknown.md", "unknown.md", EntryKind::Markdown);

        let rows = vec![
            (today_entry, 0, false),
            (yesterday_entry, 0, false),
            (weekday_entry, 0, false),
            (older_entry, 0, false),
            (unknown_entry, 0, false),
        ];

        let empty = BTreeSet::new();
        let mut desc_model = mobile_note_list_model(
            &rows,
            &NoteListViewConfig {
                explorer_mode: MobileExplorerMode::Layered,
                sort_mode: ExplorerSortMode::ModifiedDesc,
                multi_select: false,
                selected: &empty,
                cut_paths: &[],
                locale: crate::i18n::Locale::Zh,
                now,
            },
        );
        let subtitles: Vec<&str> = desc_model.sections[0]
            .rows
            .iter()
            .map(|r| r.subtitle.as_str())
            .collect();
        assert_eq!(
            subtitles,
            vec!["09:05", "昨天", "星期二", "2026/12/13", "时间未知"]
        );

        group_notes(
            &mut desc_model,
            &rows,
            ExplorerSortMode::ModifiedDesc,
            crate::i18n::Locale::Zh,
            now,
        );
        let desc_titles: Vec<&str> = desc_model
            .sections
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(
            desc_titles,
            vec!["今天", "昨天", "过去 7 天", "过去 30 天", "日期未知"]
        );

        // 升序排序时，日期分组应最旧在前且日期未知仍在末尾
        let mut asc_model = mobile_note_list_model(
            &rows,
            &NoteListViewConfig {
                explorer_mode: MobileExplorerMode::Layered,
                sort_mode: ExplorerSortMode::ModifiedAsc,
                multi_select: false,
                selected: &empty,
                cut_paths: &[],
                locale: crate::i18n::Locale::Zh,
                now,
            },
        );
        group_notes(
            &mut asc_model,
            &rows,
            ExplorerSortMode::ModifiedAsc,
            crate::i18n::Locale::Zh,
            now,
        );
        let asc_titles: Vec<&str> = asc_model
            .sections
            .iter()
            .map(|s| s.title.as_str())
            .collect();
        assert_eq!(
            asc_titles,
            vec!["过去 30 天", "过去 7 天", "昨天", "今天", "日期未知"]
        );
    }
}
