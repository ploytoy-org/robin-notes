//! 跨端共享的工作区表单与详情内容（创建、编辑名称、更改存储位置/重定位、详情查看）。

use crate::{
    i18n::t,
    state::{AppState, StorageKind, format_timestamp_full_datetime},
};
use nsh_components::{core::prelude::*, theme::theme as app_theme, ui};

/// 创建工作区表单（托管目录 / 外部目录）。
pub fn create_workspace_form(
    app: AppState,
    window_id: String,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let name_input = signal(SharedString::from(""));
    let storage_kind = signal(StorageKind::Managed);
    let external_path = signal(SharedString::from(""));
    let error_msg = signal(None::<String>);

    dynamic(move || {
        let locale = app.locale();
        let kind = storage_kind.get();
        let win_id = window_id.clone();

        if app.resolved_layout() == crate::platform::ResolvedLayout::Mobile {
            let mut form = ui::ListModel::default().section(
                ui::ListSection::new("workspace-create", t(locale, "工作区", "Workspace"))
                    .row(
                        ui::ListRow::new("name", t(locale, "名称", "Name"))
                            .input(name_input.get_untracked().as_ref(), false),
                    )
                    .row(
                        ui::ListRow::new("storage", t(locale, "存储位置", "Storage Location"))
                            .picker(
                                &[
                                    app.capabilities.managed_storage_label(locale.is_zh()),
                                    t(locale, "外部本地目录", "External Folder"),
                                ],
                                if kind == StorageKind::Managed {
                                    app.capabilities.managed_storage_label(locale.is_zh())
                                } else {
                                    t(locale, "外部本地目录", "External Folder")
                                },
                            ),
                    ),
            );
            if kind == StorageKind::External {
                form.sections[0].rows.push(
                    ui::ListRow::new("path", t(locale, "目录路径", "Folder Path"))
                        .input(external_path.get_untracked().as_ref(), false),
                );
            }
            if let Some(error) = error_msg.get() {
                form = form.section(
                    ui::ListSection::new("workspace-create-error", "")
                        .row(ui::ListRow::new("error", error).static_row()),
                );
            }
            form = form.section(
                ui::ListSection::new("submit", "").row(
                    ui::ListRow::new("create", t(locale, "创建工作区", "Create Workspace"))
                        .symbol("plus.circle"),
                ),
            );
            let model = signal(form);
            let window = signal(SharedString::from(window_id.clone()));
            let list = ui::native_list_with_options(
                model,
                false,
                ui::NativeListOptions::default().tint_header(),
                move |row_id, action| match action {
                    ui::ListAction::Input(value) if row_id == "name" => {
                        model.update(|m| {
                            if let Some(r) = m.row_mut(row_id) {
                                r.value = value.clone();
                            }
                        });
                        name_input.set(SharedString::from(value));
                    }
                    ui::ListAction::Input(value) if row_id == "path" => {
                        model.update(|m| {
                            if let Some(r) = m.row_mut(row_id) {
                                r.value = value.clone();
                            }
                        });
                        external_path.set(SharedString::from(value));
                    }
                    ui::ListAction::Choose(value) if row_id == "storage" => {
                        storage_kind.set(
                            if value == app.capabilities.managed_storage_label(locale.is_zh()) {
                                StorageKind::Managed
                            } else {
                                StorageKind::External
                            },
                        );
                    }
                    ui::ListAction::Press if row_id == "create" => {
                        let name = name_input.get_untracked();
                        let kind = storage_kind.get_untracked();
                        let path = external_path.get_untracked();
                        let window = window.get_untracked();
                        match app.create_workspace(
                            name.as_ref(),
                            kind,
                            (kind == StorageKind::External).then_some(path.as_ref()),
                        ) {
                            Ok(created) => {
                                error_msg.set(None);
                                let _ = app.open_workspace_in_window(&window, &created.id);
                                on_done();
                            }
                            Err(error) => error_msg.set(Some(error)),
                        }
                    }
                    _ => {}
                },
            );
            return list;
        }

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
                        text(t(locale, "工作区名称", "Workspace Name"))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        ui::input()
                            .value(move || Some(name_input.get()))
                            .placeholder(t(locale, "例如：我的笔记", "e.g. My Notes"))
                            .on_change(move |v: &String| {
                                name_input.set(SharedString::from(v.clone()));
                            }),
                    ),
            )
            .child(
                view()
                    .flex_col()
                    .gap_2()
                    .child(
                        text(t(locale, "存储位置", "Storage Location"))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(
                        view()
                            .flex_row()
                            .gap_2()
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if kind == StorageKind::Managed {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Secondary
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        storage_kind.set(StorageKind::Managed);
                                    })
                                    .child(app.capabilities.managed_storage_label(locale.is_zh())),
                            )
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if kind == StorageKind::External {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Secondary
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        storage_kind.set(StorageKind::External);
                                    })
                                    .child(t(locale, "外部本地目录", "External Folder")),
                            ),
                    ),
            )
            .when(kind == StorageKind::External, |v| {
                v.child(
                    view()
                        .flex_col()
                        .gap_2()
                        .child(
                            text(t(locale, "目录路径", "Folder Path"))
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM),
                        )
                        .child(
                            ui::input()
                                .value(move || Some(external_path.get()))
                                .placeholder(t(
                                    locale,
                                    "输入本地绝对路径",
                                    "Enter local directory path",
                                ))
                                .on_change(move |val: &String| {
                                    external_path.set(SharedString::from(val.clone()));
                                }),
                        ),
                )
            })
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
                    .pt_2()
                    .child(
                        ui::button()
                            .variant(ui::ButtonVariant::Secondary)
                            .on_press(move |_: &ui::PressEvent| on_done())
                            .child(t(locale, "取消", "Cancel")),
                    )
                    .child(
                        ui::button()
                            .on_press(move |_: &ui::PressEvent| {
                                let name = name_input.get_untracked();
                                let kind = storage_kind.get_untracked();
                                let path = external_path.get_untracked();
                                match app.create_workspace(
                                    name.as_ref(),
                                    kind,
                                    (kind == StorageKind::External).then_some(path.as_ref()),
                                ) {
                                    Ok(created) => {
                                        error_msg.set(None);
                                        let _ = app.open_workspace_in_window(&win_id, &created.id);
                                        on_done();
                                    }
                                    Err(err) => error_msg.set(Some(err)),
                                }
                            })
                            .child(t(locale, "创建工作区", "Create Workspace")),
                    ),
            )
            .into_element()
    })
}

/// 编辑工作区名称表单。
pub fn edit_workspace_form(
    app: AppState,
    window_id: String,
    workspace_id: String,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let initial_name = app
        .workspaces
        .with(|list| {
            list.iter()
                .find(|w| w.id == workspace_id)
                .map(|w| w.display_name.clone())
        })
        .unwrap_or_default();
    let name_input = signal(SharedString::from(initial_name));
    let error_msg = signal(None::<String>);

    dynamic(move || {
        let locale = app.locale();
        let win_id = window_id.clone();
        let ws_id = workspace_id.clone();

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
                        text(t(locale, "工作区显示名称", "Workspace Display Name"))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(ui::input().value(move || Some(name_input.get())).on_change(
                        move |v: &String| {
                            name_input.set(SharedString::from(v.clone()));
                        },
                    )),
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
                                match app.rename_workspace(&win_id, &ws_id, raw.as_ref()) {
                                    Ok(()) => {
                                        error_msg.set(None);
                                        on_done();
                                    }
                                    Err(err) => error_msg.set(Some(err)),
                                }
                            })
                            .child(t(locale, "保存", "Save")),
                    ),
            )
    })
}

/// 更改工作区存储位置 / 重新定位工作区表单。
pub fn relocate_workspace_form(
    app: AppState,
    window_id: String,
    workspace_id: String,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    let initial_path = app
        .workspaces
        .with(|list| {
            list.iter()
                .find(|w| w.id == workspace_id)
                .map(|w| w.native_path.clone())
        })
        .unwrap_or_default();
    let path_input = signal(SharedString::from(initial_path));
    let error_msg = signal(None::<String>);

    dynamic(move || {
        let locale = app.locale();
        let win_id = window_id.clone();
        let ws_id = workspace_id.clone();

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
                        text(t(locale, "新的本地存储路径", "Target Directory Path"))
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .child(ui::input().value(move || Some(path_input.get())).on_change(
                        move |v: &String| {
                            path_input.set(SharedString::from(v.clone()));
                        },
                    )),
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
                                let path = path_input.get_untracked();
                                match app.relocate_workspace(&win_id, &ws_id, path.as_ref()) {
                                    Ok(()) => {
                                        error_msg.set(None);
                                        on_done();
                                    }
                                    Err(err) => error_msg.set(Some(err)),
                                }
                            })
                            .child(t(locale, "确认迁移", "Relocate")),
                    ),
            )
    })
}

/// 工作区详情只读面板。
pub fn workspace_details_view(
    app: AppState,
    workspace_id: String,
    on_done: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let ws = app
            .workspaces
            .with(|list| list.iter().find(|w| w.id == workspace_id).cloned());
        let owner = app
            .ownership
            .with(|table| table.owner_of(&workspace_id).map(str::to_string));

        let Some(ws) = ws else {
            return view()
                .p_5()
                .child(text(t(locale, "未找到该工作区", "Workspace not found")))
                .into_element();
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
                    .child(detail_row(t(locale, "名称", "Name"), ws.display_name))
                    .child(detail_row(t(locale, "工作区 ID", "Workspace ID"), ws.id))
                    .child(detail_row(
                        t(locale, "存储位置", "Storage"),
                        ws.storage_provider,
                    ))
                    .child(detail_row(t(locale, "本地路径", "Path"), ws.native_path))
                    .child(detail_row(
                        t(locale, "最近修改", "Modified"),
                        format_timestamp_full_datetime(ws.modified_at, locale),
                    ))
                    .child(detail_row(
                        t(locale, "创建时间", "Created"),
                        format_timestamp_full_datetime(ws.created_at, locale),
                    ))
                    .child(detail_row(
                        t(locale, "上次打开时间", "Last Opened"),
                        format_timestamp_full_datetime(ws.last_opened_at, locale),
                    ))
                    .child(detail_row(
                        t(locale, "窗口归属状态", "Window Status"),
                        match owner {
                            Some(win) => format!("{} ({win})", t(locale, "已打开", "Open")),
                            None => t(locale, "未打开", "Closed").to_string(),
                        },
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
