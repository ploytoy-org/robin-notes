use nsh_components::core::{
    Size,
    platform::{Idiom, Os},
    prelude::*,
};
use nsh_engine::EngineConfig;
use nsh_testing::Headless;
use robin_notes_app::{
    platform::PlatformCapabilities,
    render_app_root,
    state::{
        ActivityBarLocation, AppState, ExplorerSortMode, LayoutMode, MAIN_WINDOW_ID, ModalRequest,
        OpenWorkspaceOutcome, PanelId, SettingsPageId, SidebarSlot, StorageKind,
        WorkspaceGroupMode, WorkspaceSortMode,
    },
};

fn start_with<C: Component<Props = ()>>(os: Os, idiom: Idiom, w: f32, h: f32) -> Headless {
    let mut cfg = EngineConfig::new(nsh_testing::windowed_root::<C>());
    cfg.environment.os = os;
    cfg.environment.idiom = idiom;
    cfg.viewport = Size::new(px(w), px(h));
    let mut app = Headless::start(cfg).unwrap();
    app.first_render().unwrap();
    app
}

#[component]
fn WindowsWorkbenchApp() -> impl IntoElement {
    let caps = PlatformCapabilities::from_env(Os::Windows, Idiom::Desktop);
    let app = AppState::initialize(caps, "zh-CN".into(), false, false);
    render_app_root(app)
}

#[test]
fn windows_desktop_workbench_supports_title_menu_sidebars_and_multi_window() {
    let mut app = start_with::<WindowsWorkbenchApp>(Os::Windows, Idiom::Desktop, 1280., 800.);
    app.wait_for("text:我的笔记 — 知更笔记").unwrap();
    app.wait_for("text:文件").unwrap();
    app.wait_for("text:视图").unwrap();
    app.wait_for("text:窗口").unwrap();
    app.wait_for("text:📌").unwrap();
    app.wait_for("text:工作区: 我的笔记 · 窗口数: 1").unwrap();

    // 移动资源管理器面板至右侧辅助侧栏
    app.press("text:移至辅栏").unwrap();
    app.wait_for("text:移回主栏").unwrap();

    // 通过一体化顶栏「视图」菜单切换活动栏位置与主侧栏位置
    app.press("text:视图").unwrap();
    app.wait_for("text:活动栏：顶部").unwrap();
    app.press("text:活动栏：顶部").unwrap();

    // 新建空白窗口验证多窗口注册表实时更新
    app.press("text:新建空白窗口").unwrap();
    app.wait_for("text:工作区: 我的笔记 · 窗口数: 2").unwrap();
    app.wait_for("text:工作区: 空白窗口 · 窗口数: 2").unwrap();
}

#[component]
fn IpadDesktopModeApp() -> impl IntoElement {
    let caps = PlatformCapabilities::from_env(Os::Ios, Idiom::Pad);
    let app = AppState::initialize(caps, "zh-CN".into(), false, false);
    render_app_root(app)
}

#[test]
fn ipad_desktop_mode_shows_title_menu_hides_pc_pin_and_uses_inline_dialog() {
    let mut app = start_with::<IpadDesktopModeApp>(Os::Ios, Idiom::Pad, 1180., 820.);
    app.wait_for("text:我的笔记 — 知更笔记").unwrap();
    // iPad 桌面布局具备一体化标题菜单，但不显示纯 PC 的「窗口」菜单与置顶图钉
    app.wait_for("text:文件").unwrap();
    app.wait_for("text:视图").unwrap();
    app.wait_for("text:帮助").unwrap();
    assert!(!app.screen().shows("📌"));
    assert!(!app.screen().shows("新建空白窗口"));

    // 点击打开设置，iPad 桌面模式应自动回退应用内 ui::dialog() 承载设置内容
    app.press("text:打开设置").unwrap();
    app.wait_for("text:全局设置").unwrap();
    app.wait_for("text:外观设置").unwrap();
    app.wait_for("text:底栏导航定制").unwrap();
    app.press("text:外观设置").unwrap();
    app.wait_for("text:主题模式").unwrap();
    app.press("text:关闭").unwrap();
}

#[component]
fn MobileFallbackShellApp() -> impl IntoElement {
    // 使用 Web 运行环境并显式指定 Mobile 布局，便于 Headless 直接点击回退底栏文字完成完整交互链路验收
    let caps = PlatformCapabilities::from_env(Os::Web, Idiom::Phone);
    let app = AppState::initialize(caps, "zh-CN".into(), false, false);
    app.set_layout_mode(LayoutMode::Mobile);
    render_app_root(app)
}

#[test]
fn mobile_search_round_trip_and_native_settings() {
    let mut app = start_with::<MobileFallbackShellApp>(Os::Web, Idiom::Phone, 390., 844.);
    app.wait_for("text:README").unwrap();
    for _ in 0..2 {
        app.press("text:搜索").unwrap();
        app.wait_for("text:替换").unwrap();
        app.press("text:设置").unwrap();
        app.wait_for("text:底栏导航定制").unwrap();
        app.press("text:笔记").unwrap();
        app.wait_for("text:docs").unwrap();
    }
    app.press("text:设置").unwrap();
    app.press("text:底栏导航定制").unwrap();
    app.wait_for("text:重置默认值").unwrap();
    app.wait_for("text:已固定标签（拖动右侧排序）").unwrap();
}

#[test]
fn state_level_multi_window_ownership_and_workspace_crud_flow() {
    // 在无头环境中测试完整的状态层工作区生命周期与单窗口归属语义
    #[component]
    fn Harness() -> impl IntoElement {
        let caps = PlatformCapabilities::from_env(Os::MacOs, Idiom::Desktop);
        let app = AppState::initialize(caps, "zh-CN".into(), false, false);

        // 主窗口默认持有第一个工作区 ws-default-notes
        assert_eq!(
            app.workspace_for_window(MAIN_WINDOW_ID).map(|w| w.id),
            Some("ws-default-notes".to_string())
        );

        // 尝试在新窗口打开已被主窗口持有的工作区 -> 聚焦主窗口而非新建窗口
        assert_eq!(
            app.open_workspace_in_new_window("ws-default-notes")
                .unwrap(),
            OpenWorkspaceOutcome::FocusedExistingOwner(MAIN_WINDOW_ID.to_string())
        );
        assert_eq!(app.windows.with(Vec::len), 1);

        // 打开第二个工作区到新窗口 -> 创建新工作台窗口并独占归属
        let outcome = app
            .open_workspace_in_new_window("ws-garden-archive")
            .unwrap();
        let second_win = match outcome {
            OpenWorkspaceOutcome::OpenedInWindow(id) => id,
            other => panic!("expected OpenedInWindow, got {other:?}"),
        };
        assert_eq!(app.windows.with(Vec::len), 2);
        assert!(!app.can_edit_workspace(MAIN_WINDOW_ID, "ws-garden-archive"));
        assert!(app.can_edit_workspace(&second_win, "ws-garden-archive"));
        assert!(
            app.rename_workspace(MAIN_WINDOW_ID, "ws-garden-archive", "越权改名")
                .is_err()
        );

        // 创建、改名、重定位与删除未打开工作区
        let created = app
            .create_workspace("临时数字花园", StorageKind::Managed, None)
            .unwrap();
        app.rename_workspace(MAIN_WINDOW_ID, &created.id, "知更数字花园")
            .unwrap();
        app.relocate_workspace(MAIN_WINDOW_ID, &created.id, "/tmp/robin-garden")
            .unwrap();
        app.remove_workspace(MAIN_WINDOW_ID, &created.id, false)
            .unwrap();

        // 排序与分组偏好同步写入 ui_prefs 以便重启后恢复
        app.set_explorer_sort(ExplorerSortMode::CreatedAsc);
        app.set_explorer_group_by_date(false);
        app.set_workspace_sort(WorkspaceSortMode::OpenedDesc);
        app.set_workspace_group(WorkspaceGroupMode::ByStorage);
        assert_eq!(app.explorer_sort.get(), ExplorerSortMode::CreatedAsc);
        assert!(!app.explorer_group_by_date.get());
        assert_eq!(app.workspace_sort.get(), WorkspaceSortMode::OpenedDesc);
        assert_eq!(app.workspace_group.get(), WorkspaceGroupMode::ByStorage);
        app.ui_prefs.with(|p| {
            assert_eq!(p.explorer_sort, ExplorerSortMode::CreatedAsc);
            assert!(!p.explorer_group_by_date);
            assert_eq!(p.workspace_sort, WorkspaceSortMode::OpenedDesc);
            assert_eq!(p.workspace_group, WorkspaceGroupMode::ByStorage);
        });

        // 布局与弹窗状态切换
        app.set_activity_bar_location(ActivityBarLocation::Top);
        app.move_panel_to_slot(PanelId::Search, SidebarSlot::Secondary);
        app.open_modal(
            MAIN_WINDOW_ID,
            ModalRequest::Settings {
                initial_page: SettingsPageId::Appearance,
            },
        );
        assert!(app.active_modal.get().is_some());
        app.close_modal();

        text("STATE_OK")
    }

    let mut app = start_with::<Harness>(Os::MacOs, Idiom::Desktop, 800., 600.);
    app.wait_for("text:STATE_OK").unwrap();
}
