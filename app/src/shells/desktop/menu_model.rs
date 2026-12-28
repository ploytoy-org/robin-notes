//! 桌面工作台统一应用菜单树（供 macOS 原生 `NSMenu`、Windows/Linux 与 iPad 桌面顶栏 `ui::title_menu_bar` 共享）。

use crate::{
    i18n::t,
    state::{ActivityBarLocation, AppState, LayoutMode, ModalRequest, SettingsPageId, SidebarSide},
};
use nsh_components::{
    core::{
        desktop::MenuRole,
        element::desktop::{self, MenuItem as DesktopMenuItem},
    },
    ui::{DropdownItem, TitleMenuSection},
};

/// 统一分发桌面菜单动作（macOS `NSMenu` 与 Windows/Linux/iPad 顶栏内联菜单走同一逻辑）。
pub fn dispatch_menu_action(app: AppState, window_id: &str, action_id: &str) {
    match action_id {
        "file.new-note" => {
            if let Some(ws) = app.workspace_for_window(window_id) {
                app.open_modal(
                    window_id,
                    ModalRequest::CreateEntry {
                        workspace_id: ws.id,
                        parent_dir: String::new(),
                        is_folder: false,
                    },
                );
            }
        }
        "file.save" => {
            if let Some(doc) = app.active_document_for_window(window_id) {
                let _ = app.save_document(&doc.id);
            }
        }
        "file.workspaces" => app.open_modal(window_id, ModalRequest::WorkspaceManager),
        "file.create-workspace" => app.open_modal(window_id, ModalRequest::CreateWorkspace),
        "file.new-window" => {
            let _ = app.open_new_workbench_window();
        }
        "file.settings" => app.open_modal(
            window_id,
            ModalRequest::Settings {
                initial_page: SettingsPageId::Global,
            },
        ),
        "view.toggle-primary" => app.toggle_primary_sidebar(),
        "view.toggle-secondary" => app.toggle_secondary_sidebar(),
        "view.swap-primary" => app.swap_primary_sidebar_side(),
        "view.ab-left" => app.set_activity_bar_location(ActivityBarLocation::Left),
        "view.ab-top" => app.set_activity_bar_location(ActivityBarLocation::Top),
        "view.ab-hidden" => app.set_activity_bar_location(ActivityBarLocation::Hidden),
        "view.switch-mobile-layout" => app.set_layout_mode(LayoutMode::Mobile),
        "window.always-on-top" => app.toggle_window_always_on_top(window_id),
        "help.about" => app.open_modal(
            window_id,
            ModalRequest::Settings {
                initial_page: SettingsPageId::About,
            },
        ),
        _ => {}
    }
}

/// 构建 Windows / Linux / iPad / Web 桌面模式使用的顶栏内联菜单分组。
pub fn build_title_menu_sections(app: AppState, window_id: &str) -> Vec<TitleMenuSection> {
    let locale = app.locale();
    let layout = app.desktop_layout.get();
    let caps = app.capabilities;
    let is_pinned = app.windows.with(|wins| {
        wins.iter()
            .find(|w| w.id == window_id)
            .is_some_and(|w| w.always_on_top)
    });

    let mut file_items = vec![
        DropdownItem::new("file.new-note", t(locale, "新建笔记...", "New Note...")),
        DropdownItem::new("file.save", t(locale, "保存当前文档", "Save Document")),
        DropdownItem::new(
            "file.workspaces",
            t(locale, "工作区管理...", "Workspaces..."),
        ),
        DropdownItem::new(
            "file.create-workspace",
            t(locale, "创建工作区...", "Create Workspace..."),
        ),
    ];
    if caps.supports_multi_window {
        file_items.push(DropdownItem::new(
            "file.new-window",
            t(locale, "新建窗口", "New Window"),
        ));
    }
    file_items.push(DropdownItem::new(
        "file.settings",
        t(locale, "设置...", "Settings..."),
    ));

    let swap_label = if layout.primary_side == SidebarSide::Left {
        t(locale, "向右移动主侧栏", "Move Primary Side Bar Right")
    } else {
        t(locale, "向左移动主侧栏", "Move Primary Side Bar Left")
    };

    let view_items = vec![
        DropdownItem::new(
            "view.toggle-primary",
            t(locale, "显示主侧边栏", "Show Primary Side Bar"),
        )
        .checked(layout.primary_visible),
        DropdownItem::new(
            "view.toggle-secondary",
            t(locale, "显示辅助侧边栏", "Show Secondary Side Bar"),
        )
        .checked(layout.secondary_visible),
        DropdownItem::new("view.swap-primary", swap_label),
        DropdownItem::new(
            "view.ab-left",
            t(locale, "活动栏：左侧", "Activity Bar: Left"),
        )
        .checked(layout.activity_bar == ActivityBarLocation::Left),
        DropdownItem::new(
            "view.ab-top",
            t(locale, "活动栏：顶部", "Activity Bar: Top"),
        )
        .checked(layout.activity_bar == ActivityBarLocation::Top),
        DropdownItem::new(
            "view.ab-hidden",
            t(locale, "活动栏：隐藏", "Activity Bar: Hidden"),
        )
        .checked(layout.activity_bar == ActivityBarLocation::Hidden),
        DropdownItem::new(
            "view.switch-mobile-layout",
            t(locale, "切换至移动端导航布局", "Switch to Mobile Layout"),
        ),
    ];

    let mut sections = vec![
        TitleMenuSection::new("file", t(locale, "文件", "File")).items(file_items),
        TitleMenuSection::new("view", t(locale, "视图", "View")).items(view_items),
    ];

    if caps.supports_always_on_top {
        sections.push(
            TitleMenuSection::new("window", t(locale, "窗口", "Window")).items(vec![
                DropdownItem::new(
                    "window.always-on-top",
                    t(locale, "窗口始终置顶", "Always on Top"),
                )
                .checked(is_pinned),
            ]),
        );
    }

    sections.push(
        TitleMenuSection::new("help", t(locale, "帮助", "Help")).items(vec![DropdownItem::new(
            "help.about",
            t(locale, "关于知更笔记", "About Robin Notes"),
        )]),
    );

    sections
}

/// 在 macOS 上同步系统屏幕顶部原生 `NSMenu`（按当前焦点窗口自动分发动作）。
pub fn sync_native_application_menu(app: AppState) {
    if !app.capabilities.uses_system_top_menubar {
        return;
    }
    let locale = app.locale();
    let layout = app.desktop_layout.get();
    let focused_id = app.focused_window_id.get();
    let is_pinned = app.windows.with(|wins| {
        wins.iter()
            .find(|w| w.id == focused_id)
            .is_some_and(|w| w.always_on_top)
    });

    let action = |id: &'static str, label: &'static str, checked: Option<bool>| {
        let mut item = DesktopMenuItem::new(label).on_select(move || {
            let win_id = app.focused_window_id.get_untracked();
            dispatch_menu_action(app, &win_id, id);
        });
        if let Some(c) = checked {
            item = item.checked(c);
        }
        item
    };

    let swap_label = if layout.primary_side == SidebarSide::Left {
        t(locale, "向右移动主侧栏", "Move Primary Side Bar Right")
    } else {
        t(locale, "向左移动主侧栏", "Move Primary Side Bar Left")
    };

    let menus = vec![
        DesktopMenuItem::submenu(
            t(locale, "文件", "File"),
            vec![
                action(
                    "file.new-note",
                    t(locale, "新建笔记...", "New Note..."),
                    None,
                ),
                action(
                    "file.save",
                    t(locale, "保存当前文档", "Save Document"),
                    None,
                ),
                DesktopMenuItem::separator(),
                action(
                    "file.workspaces",
                    t(locale, "工作区管理...", "Workspaces..."),
                    None,
                ),
                action(
                    "file.create-workspace",
                    t(locale, "创建工作区...", "Create Workspace..."),
                    None,
                ),
                action("file.new-window", t(locale, "新建窗口", "New Window"), None),
                DesktopMenuItem::separator(),
                action("file.settings", t(locale, "设置...", "Settings..."), None),
            ],
        ),
        DesktopMenuItem::submenu(
            t(locale, "编辑", "Edit"),
            vec![
                DesktopMenuItem::role(MenuRole::Undo),
                DesktopMenuItem::role(MenuRole::Redo),
                DesktopMenuItem::separator(),
                DesktopMenuItem::role(MenuRole::Cut),
                DesktopMenuItem::role(MenuRole::Copy),
                DesktopMenuItem::role(MenuRole::Paste),
                DesktopMenuItem::role(MenuRole::SelectAll),
            ],
        ),
        DesktopMenuItem::submenu(
            t(locale, "视图", "View"),
            vec![
                action(
                    "view.toggle-primary",
                    t(locale, "显示主侧边栏", "Show Primary Side Bar"),
                    Some(layout.primary_visible),
                ),
                action(
                    "view.toggle-secondary",
                    t(locale, "显示辅助侧边栏", "Show Secondary Side Bar"),
                    Some(layout.secondary_visible),
                ),
                action("view.swap-primary", swap_label, None),
                DesktopMenuItem::separator(),
                action(
                    "view.ab-left",
                    t(locale, "活动栏：左侧", "Activity Bar: Left"),
                    Some(layout.activity_bar == ActivityBarLocation::Left),
                ),
                action(
                    "view.ab-top",
                    t(locale, "活动栏：顶部", "Activity Bar: Top"),
                    Some(layout.activity_bar == ActivityBarLocation::Top),
                ),
                action(
                    "view.ab-hidden",
                    t(locale, "活动栏：隐藏", "Activity Bar: Hidden"),
                    Some(layout.activity_bar == ActivityBarLocation::Hidden),
                ),
                DesktopMenuItem::separator(),
                action(
                    "view.switch-mobile-layout",
                    t(locale, "切换至移动端导航布局", "Switch to Mobile Layout"),
                    None,
                ),
            ],
        ),
        DesktopMenuItem::submenu(
            t(locale, "窗口", "Window"),
            vec![
                action(
                    "window.always-on-top",
                    t(locale, "窗口始终置顶", "Always on Top"),
                    Some(is_pinned),
                ),
                DesktopMenuItem::separator(),
                DesktopMenuItem::role(MenuRole::Minimize),
                DesktopMenuItem::role(MenuRole::Zoom),
            ],
        ),
        DesktopMenuItem::submenu(
            t(locale, "帮助", "Help"),
            vec![action(
                "help.about",
                t(locale, "关于知更笔记", "About Robin Notes"),
                None,
            )],
        ),
    ];

    desktop::set_application_menu(menus);
}
