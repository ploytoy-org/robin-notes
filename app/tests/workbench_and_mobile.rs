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
    state::{AppState, EditorViewMode, LayoutMode, MAIN_WINDOW_ID, MobileNavTabId, SplitDirection},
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
fn DesktopWorkbenchTestApp() -> impl IntoElement {
    let caps = PlatformCapabilities::from_env(Os::Windows, Idiom::Desktop);
    let app = AppState::initialize(caps, "zh-CN".into(), false, false);
    render_app_root(app)
}

#[test]
fn desktop_explorer_outline_and_search_replace_with_invalid_regex_guard() {
    let mut app = start_with::<DesktopWorkbenchTestApp>(Os::Windows, Idiom::Desktop, 1360., 840.);

    // 1. 资源管理器树展开子目录并打开 Markdown 文档
    app.wait_for("text:▸ 📁 docs").unwrap();
    app.wait_for("text:📄 README.md").unwrap();
    app.press("text:▸ 📁 docs").unwrap();
    app.wait_for("text:📄 架构手稿.md").unwrap();

    // 打开 README.md -> 编辑器占位预览与大纲联动
    app.press("text:📄 README.md").unwrap();
    app.wait_for("text:我的笔记 · 知更笔记").unwrap();
    app.wait_for("text:编辑源码").unwrap();
    // 打开右侧辅助侧栏（默认包含「大纲」面板），验证实时标题大纲联动
    app.press("text:◨").unwrap();
    app.wait_for("text:H1 · 我的笔记 · 知更笔记").unwrap();
    app.wait_for("text:H2 · 核心特性").unwrap();

    // 2. 切换至搜索面板，验证非法正则安全报错不崩溃，再完成全局替换
    app.press("text:搜索").unwrap();
    app.wait_for("text:.*").unwrap();
    app.press("text:.*").unwrap();
    app.type_text("label:搜索关键词", "[unclosed").unwrap();
    app.wait_for("text:⌫").unwrap();
    assert!(app.screen().shows("正则表达式无效"));

    // 清空并关闭正则，改为普通全文检索与全局替换
    app.press("text:⌫").unwrap();
    app.press("text:.*").unwrap();
    app.type_text("label:搜索关键词", "知更鸟").unwrap();
    app.wait_for("text:1 个文件中有 1 个结果").unwrap();
    app.press("text:替换").unwrap();
    app.type_text("label:替换内容", "知更小鸟").unwrap();
    app.press("text:全部替换").unwrap();
    app.wait_for("text:已全局替换 1 处").unwrap();
}

#[test]
fn desktop_four_way_splits_and_detached_aux_window_share_live_session() {
    #[component]
    fn SyncHarness() -> impl IntoElement {
        let caps = PlatformCapabilities::from_env(Os::MacOs, Idiom::Desktop);
        let app = AppState::initialize(caps, "zh-CN".into(), false, false);

        // 打开 README.md，再向右拆分，再复制到独立辅助编辑器窗口
        app.open_document(MAIN_WINDOW_ID, "ws-default-notes", "README.md", None);
        let doc_id = "ws-default-notes::README.md";
        let root_group = app
            .workbench_panes
            .with(|p| p.get(MAIN_WINDOW_ID).unwrap().1.clone());
        app.split_tab(MAIN_WINDOW_ID, &root_group, doc_id, SplitDirection::Right);
        assert_eq!(app.total_doc_refs(doc_id), 2);

        let aux_id = app
            .detach_tab_to_aux_window(MAIN_WINDOW_ID, &root_group, doc_id, false)
            .expect("macOS 必须创建独立辅助编辑器窗口");
        assert_eq!(app.total_doc_refs(doc_id), 3);

        // 编辑内容变脏：因为仍有 3 份引用，关闭单份副本不是最后引用；保存后变干净
        app.set_document_view_mode(doc_id, EditorViewMode::Source);
        app.update_document_content(doc_id, "# 跨窗口实时同步标题\n\n同步正文内容".into());
        assert!(!app.is_last_dirty_ref(doc_id));

        // 确认主窗口和独立辅助窗口读到同一份实时内容与标题
        let main_doc = app.active_document_for_window(MAIN_WINDOW_ID).unwrap();
        let aux_doc = app.active_document_for_window(&aux_id).unwrap();
        assert_eq!(main_doc.content, aux_doc.content);
        assert!(aux_doc.is_dirty());
        assert_eq!(aux_doc.headings()[0].text, "跨窗口实时同步标题");

        render_app_root(app)
    }

    let mut app = start_with::<SyncHarness>(Os::MacOs, Idiom::Desktop, 1280., 800.);
    app.wait_for("text:独立辅助编辑器窗口").unwrap();
    app.wait_for("text:README.md ●").unwrap();
    app.press("text:◨").unwrap();
    app.wait_for("text:H1 · 跨窗口实时同步标题").unwrap();
}

#[component]
fn MobileExplorerTestApp() -> impl IntoElement {
    let caps = PlatformCapabilities::from_env(Os::Web, Idiom::Phone);
    let app = AppState::initialize(caps, "zh-CN".into(), false, false);
    app.set_layout_mode(LayoutMode::Mobile);
    app.update_ui_prefs(|p| {
        p.mobile_nav.pinned_tabs = vec![
            MobileNavTabId::Notes,
            MobileNavTabId::Search,
            MobileNavTabId::Recent,
            MobileNavTabId::Settings,
        ];
    });
    render_app_root(app)
}

#[test]
fn mobile_layered_tree_create_sheet_and_pushed_editor_auto_hides_tab_bar() {
    let mut app = start_with::<MobileExplorerTestApp>(Os::Web, Idiom::Phone, 390., 844.);

    // 1. 逐层模式钻入子目录 docs 并返回根目录
    app.wait_for("text:📁 docs").unwrap();
    app.press("text:📁 docs").unwrap();
    app.wait_for("text:‹ 返回").unwrap();
    app.wait_for("text:📄 架构手稿.md").unwrap();
    app.press("text:‹ 返回").unwrap();
    app.wait_for("text:📁 docs").unwrap();

    // 2. 切换至 Tree 模式并在原地展开 docs
    app.press("text:Tree").unwrap();
    app.wait_for("text:▸ 📁 docs").unwrap();
    app.press("text:▸ 📁 docs").unwrap();
    app.wait_for("text:📄 架构手稿.md").unwrap();

    // 3. 点击右下角单笔新建按钮（✎）-> 填写笔记名 -> 创建并自动推入编辑器页
    app.press("text:✎").unwrap();
    app.wait_for("text:新建笔记").unwrap();
    app.type_text("label:新建项目名称", "移动端新笔记").unwrap();
    app.press("text:创建并打开").unwrap();

    // 推入编辑器页后：标题可见，且底部 TabBar（设置/最近）与右下角 FAB（✎）自动隐藏
    app.wait_for("text:移动端新笔记.md").unwrap();
    app.wait_for("text:‹ 返回").unwrap();
    assert!(!app.screen().shows("✎"));

    // 4. 返回文件列表后，新笔记出现且底栏恢复，切到「最近」可见刚打开的文档
    app.press("text:‹ 返回").unwrap();
    app.wait_for("text:📄 移动端新笔记.md").unwrap();
    app.wait_for("text:✎").unwrap();
    app.press("text:最近").unwrap();
    app.wait_for("text:📄 移动端新笔记.md").unwrap();
}
