//! 跨端共享文件/文件夹表单与详情内容（新建笔记、新建文件夹、重命名、移动/复制到、项目属性详情）。

use crate::{
    features::media_viewer::format_bytes,
    i18n::t,
    state::{AppState, EntryKind, entry_file_name, format_timestamp_full_datetime},
};
use nsh_components::{core::prelude::*, theme::theme as app_theme, ui};

/// 新建笔记或新建文件夹表单。
pub fn create_entry_form(
    app: AppState,
    window_id: String,
    workspace_id: String,
    parent_dir: String,
    is_folder: bool,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let name_input = signal(SharedString::from(""));
    let error_msg = signal(None::<String>);

    dynamic(move || {
        let locale = app.locale();
        let win_id = window_id.clone();
        let ws_id = workspace_id.clone();
        let parent = parent_dir.clone();
        let parent_display = if parent.is_empty() {
            t(locale, "工作区根目录 (/)", "Workspace Root (/)").to_string()
        } else {
            format!("/{parent}")
        };

        view()
            .flex_col()
            .gap_4()
            .p_5()
            .bg(|| app_theme().background)
            .text_color(|| app_theme().foreground)
            .child(
                text(format!(
                    "{}: {parent_display}",
                    t(locale, "所在目录", "Location")
                ))
                .text_size(px(12.))
                .text_color(|| app_theme().muted_foreground),
            )
            .child(
                view()
                    .flex_col()
                    .gap_2()
                    .child(
                        text(if is_folder {
                            t(locale, "文件夹名称", "Folder Name")
                        } else {
                            t(
                                locale,
                                "笔记名称（默认自动补 .md）",
                                "Note Name (.md auto-appended)",
                            )
                        })
                        .text_size(px(13.))
                        .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        ui::input()
                            .accessibility_label(t(locale, "新建项目名称", "New Entry Name"))
                            .value(move || Some(name_input.get()))
                            .placeholder(if is_folder {
                                t(locale, "例如：项目资料", "e.g. Projects")
                            } else {
                                t(locale, "例如：周报", "e.g. Weekly Note")
                            })
                            .on_change(move |v: &String| {
                                name_input.set(SharedString::from(v.clone()));
                            }),
                    ),
            )
            .child(dynamic(move || {
                error_msg
                    .get()
                    .map(|msg| {
                        text(msg)
                            .text_size(px(12.))
                            .text_color(|| app_theme().destructive)
                            .into_element()
                    })
                    .unwrap_or_else(|| view().hidden().into_element())
            }))
            .child(
                view()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::button()
                            .variant(ui::ButtonVariant::Secondary)
                            .on_press(move |_: &ui::PressEvent| on_done())
                            .child(t(locale, "取消", "Cancel")),
                    )
                    .child(
                        ui::button()
                            .on_press(move |_: &ui::PressEvent| {
                                let raw = name_input.get_untracked();
                                let res = if is_folder {
                                    app.create_folder_entry(&ws_id, &parent, raw.as_ref())
                                        .map(|_| ())
                                } else {
                                    app.create_note_entry(
                                        &win_id,
                                        &ws_id,
                                        &parent,
                                        raw.as_ref(),
                                        true,
                                    )
                                    .map(|_| ())
                                };
                                match res {
                                    Ok(()) => {
                                        error_msg.set(None);
                                        on_done();
                                    }
                                    Err(err) => error_msg.set(Some(err)),
                                }
                            })
                            .child(if is_folder {
                                t(locale, "创建文件夹", "Create Folder")
                            } else {
                                t(locale, "创建并打开", "Create & Open")
                            }),
                    ),
            )
    })
}

/// 重命名文件或文件夹表单。
pub fn rename_entry_form(
    app: AppState,
    workspace_id: String,
    rel_path: String,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let initial = entry_file_name(&rel_path);
    let name_input = signal(SharedString::from(initial));
    let error_msg = signal(None::<String>);

    dynamic(move || {
        let locale = app.locale();
        let ws_id = workspace_id.clone();
        let old_path = rel_path.clone();

        view()
            .flex_col()
            .gap_4()
            .p_5()
            .bg(|| app_theme().background)
            .text_color(|| app_theme().foreground)
            .child(
                view()
                    .flex_col()
                    .gap_2()
                    .child(
                        text(t(locale, "新名称", "New Name"))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        ui::input()
                            .accessibility_label(t(locale, "重命名名称", "Rename Entry"))
                            .value(move || Some(name_input.get()))
                            .on_change(move |v: &String| {
                                name_input.set(SharedString::from(v.clone()));
                            }),
                    ),
            )
            .child(dynamic(move || {
                error_msg
                    .get()
                    .map(|msg| {
                        text(msg)
                            .text_size(px(12.))
                            .text_color(|| app_theme().destructive)
                            .into_element()
                    })
                    .unwrap_or_else(|| view().hidden().into_element())
            }))
            .child(
                view()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::button()
                            .variant(ui::ButtonVariant::Secondary)
                            .on_press(move |_: &ui::PressEvent| on_done())
                            .child(t(locale, "取消", "Cancel")),
                    )
                    .child(
                        ui::button()
                            .on_press(move |_: &ui::PressEvent| {
                                let raw = name_input.get_untracked();
                                match app.rename_file_entry(&ws_id, &old_path, raw.as_ref()) {
                                    Ok(_) => {
                                        error_msg.set(None);
                                        on_done();
                                    }
                                    Err(err) => error_msg.set(Some(err)),
                                }
                            })
                            .child(t(locale, "确认重命名", "Rename")),
                    ),
            )
    })
}

/// 移动或复制一个/多个项目至目标文件夹表单。
pub fn transfer_entries_form(
    app: AppState,
    workspace_id: String,
    paths: Vec<String>,
    copy: bool,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let selected_dir = signal(String::new());
    let error_msg = signal(None::<String>);

    dynamic(move || {
        let locale = app.locale();
        let ws_id = workspace_id.clone();
        let dirs = app.file_trees.with(|trees| {
            trees
                .get(&workspace_id)
                .map(|t| t.all_directories())
                .unwrap_or_else(|| vec![String::new()])
        });
        let cur_target = selected_dir.get();
        let sources = paths.clone();

        let mut dir_list = view().flex_col().gap_1();
        for dir in dirs {
            let is_selected = cur_target == dir;
            let label = if dir.is_empty() {
                t(locale, "工作区根目录 (/)", "Workspace Root (/)").to_string()
            } else {
                format!("📁 /{dir}")
            };
            let dir_click = dir.clone();
            dir_list = dir_list.child(
                ui::button()
                    .size(ui::Size::Sm)
                    .variant(if is_selected {
                        ui::ButtonVariant::Default
                    } else {
                        ui::ButtonVariant::Ghost
                    })
                    .on_press(move |_: &ui::PressEvent| {
                        selected_dir.set(dir_click.clone());
                    })
                    .child(label),
            );
        }

        view()
            .flex_col()
            .gap_4()
            .p_5()
            .bg(|| app_theme().background)
            .text_color(|| app_theme().foreground)
            .child(
                text(format!(
                    "{} {} {}",
                    if copy {
                        t(locale, "准备复制", "Copy")
                    } else {
                        t(locale, "准备移动", "Move")
                    },
                    paths.len(),
                    t(
                        locale,
                        "个项目，请选择目标目录：",
                        "item(s). Choose target folder:"
                    )
                ))
                .text_size(px(13.)),
            )
            .child(
                scroll().max_h(px(220.)).child(
                    view()
                        .rounded(px(10.))
                        .p_2()
                        .bg(|| app_theme().card)
                        .border_1()
                        .border_color(|| app_theme().border)
                        .child(dir_list),
                ),
            )
            .child(dynamic(move || {
                error_msg
                    .get()
                    .map(|msg| {
                        text(msg)
                            .text_size(px(12.))
                            .text_color(|| app_theme().destructive)
                            .into_element()
                    })
                    .unwrap_or_else(|| view().hidden().into_element())
            }))
            .child(
                view()
                    .flex_row()
                    .justify_end()
                    .gap_2()
                    .child(
                        ui::button()
                            .variant(ui::ButtonVariant::Secondary)
                            .on_press(move |_: &ui::PressEvent| on_done())
                            .child(t(locale, "取消", "Cancel")),
                    )
                    .child(
                        ui::button()
                            .on_press(move |_: &ui::PressEvent| {
                                let target = selected_dir.get_untracked();
                                match app.transfer_file_entries(&ws_id, &sources, &target, copy) {
                                    Ok(_) => {
                                        error_msg.set(None);
                                        on_done();
                                    }
                                    Err(err) => error_msg.set(Some(err)),
                                }
                            })
                            .child(if copy {
                                t(locale, "复制到此处", "Copy Here")
                            } else {
                                t(locale, "移动到此处", "Move Here")
                            }),
                    ),
            )
    })
}

/// 文件或文件夹只读详情面板。
pub fn entry_details_view(
    app: AppState,
    workspace_id: String,
    rel_path: String,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let entry = app.file_trees.with(|trees| {
            trees
                .get(&workspace_id)
                .and_then(|t| t.entries.get(&rel_path).cloned())
        });
        let Some(entry) = entry else {
            return view()
                .p_5()
                .child(text(t(locale, "未找到该项目", "Entry not found")))
                .into_element();
        };

        let kind_label = match entry.kind {
            EntryKind::Directory => t(locale, "文件夹", "Folder"),
            EntryKind::Markdown => t(locale, "Markdown 笔记", "Markdown Note"),
            EntryKind::Image => t(locale, "图片资源", "Image"),
            EntryKind::Other => t(locale, "其他文件", "File"),
        };

        let detail_row = |label: &'static str, value: String| {
            view()
                .flex_row()
                .justify_between()
                .gap_3()
                .px_4()
                .py_3()
                .border_b_1()
                .border_color(|| app_theme().border)
                .child(
                    text(label)
                        .text_size(px(13.))
                        .text_color(|| app_theme().muted_foreground),
                )
                .child(text(value).text_size(px(13.)))
        };

        view()
            .flex_col()
            .gap_4()
            .p_5()
            .bg(|| app_theme().background)
            .text_color(|| app_theme().foreground)
            .child(
                view()
                    .rounded(px(14.))
                    .bg(|| app_theme().card)
                    .border_1()
                    .border_color(|| app_theme().border)
                    .overflow_hidden()
                    .child(detail_row(t(locale, "名称", "Name"), entry.name))
                    .child(detail_row(t(locale, "相对路径", "Path"), entry.path))
                    .child(detail_row(
                        t(locale, "类型", "Kind"),
                        kind_label.to_string(),
                    ))
                    .child(detail_row(
                        t(locale, "大小", "Size"),
                        if entry.kind.is_dir() {
                            "—".to_string()
                        } else {
                            format_bytes(entry.size_bytes)
                        },
                    ))
                    .child(detail_row(
                        t(locale, "创建时间", "Created"),
                        format_timestamp_full_datetime(entry.created_at, locale),
                    ))
                    .child(detail_row(
                        t(locale, "最近修改", "Modified"),
                        format_timestamp_full_datetime(entry.modified_at, locale),
                    )),
            )
            .child(
                view().flex_row().justify_end().child(
                    ui::button()
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move |_: &ui::PressEvent| on_done())
                        .child(t(locale, "关闭", "Close")),
                ),
            )
            .into_element()
    })
}
