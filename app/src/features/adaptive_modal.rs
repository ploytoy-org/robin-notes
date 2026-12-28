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
        | ModalRequest::RelocateWorkspace { .. }
        | ModalRequest::WorkspaceDetails { .. }
        | ModalRequest::CreateEntry { .. }
        | ModalRequest::RenameEntry { .. }
        | ModalRequest::TransferEntries { .. }
        | ModalRequest::EntryDetails { .. } => Size::new(px(480.), px(380.)),
    }
}

fn render_modal_body(app: AppState, owner_window_id: String, req: ModalRequest) -> AnyElement {
    let close = move || app.close_modal();
    match req {
        ModalRequest::Settings { initial_page } => {
            settings::desktop_settings_view(app, owner_window_id, initial_page).into_element()
        }
        ModalRequest::WorkspaceManager => {
            workspace::manager_view::workspace_manager_view(app, owner_window_id, true)
                .into_element()
        }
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
    dynamic(move || {
        let Some((owner_win, req)) = app.active_modal.get() else {
            return view().hidden().into_element();
        };

        let locale = app.locale();
        let title = req.title(locale);
        let layout = app.resolved_layout();

        // 1. 桌面 OS：自动使用 NSH 同引擎原生子窗口（WindowKind::Dialog）
        if app.capabilities.supports_multi_window {
            let win_id = req.window_id();
            let size = modal_default_size(&req);
            let owner = owner_win.clone();
            let req_clone = req.clone();
            return desktop::window()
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
                .into_element();
        }

        // 2. 移动端 / Web 处于桌面布局模式（如 iPad 桌面工作台）：自动回退为应用内居中 ui::dialog()
        if layout == ResolvedLayout::Desktop {
            let owner = owner_win.clone();
            let req_clone = req.clone();
            return ui::dialog()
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
                        .child(render_modal_body(app, owner, req_clone)),
                )
                .into_element();
        }

        // 3. 移动布局模式：使用 NativeSheet 承载表单与详情
        let owner = owner_win.clone();
        let req_clone = req.clone();
        ui::native_sheet()
            .open(true)
            .detents(vec![SheetDetent::Medium, SheetDetent::Large])
            .on_open_change(move |open: &bool| {
                if !*open {
                    app.close_modal();
                }
            })
            .child(
                view()
                    .flex_1()
                    .flex_col()
                    .bg(|| app_theme().background)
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
                                text(title)
                                    .text_size(px(16.))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .child(
                                ui::button()
                                    .variant(ui::ButtonVariant::Ghost)
                                    .size(ui::Size::Sm)
                                    .on_press(move |_: &ui::PressEvent| app.close_modal())
                                    .child(t(locale, "关闭", "Close")),
                            ),
                    )
                    .child(
                        scroll()
                            .flex_1()
                            .child(render_modal_body(app, owner, req_clone)),
                    ),
            )
            .into_element()
    })
}
