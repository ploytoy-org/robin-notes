//! 跨端顶层响应式应用状态（`AppState`）：
//! 统一协调全局设置、UI 偏好、多窗口工作台注册表、工作区归属、文件树、全文搜索替换、
//! 共享文档会话、四向分屏标签组、分离辅助编辑器窗口与 `AdaptiveModal` 请求。

use crate::{
    i18n::{Locale, app_name, t},
    platform::{PlatformCapabilities, ResolvedLayout},
    state::{
        editor_state::{
            AuxEditorWindow, DocumentSession, EditorViewMode, PaneNode, SplitDirection,
        },
        explorer_state::{
            ClipboardMode, ExplorerEntry, ExplorerSortMode, FileClipboard, WorkspaceFileTree,
            entry_file_name,
        },
        layout::{ActivityBarLocation, PanelId, SidebarSlot, WorkbenchLayoutState},
        prefs::{
            GlobalBehaviorSettings, GlobalUiPrefs, LayoutMode, MobileExplorerMode, MobileNavTabId,
            apply_theme_prefs,
        },
        search_state::{SearchOptions, SearchOutcome, replace_in_text, run_workspace_search},
        workspace_state::{
            ScanResultSummary, StorageKind, WorkspaceGroupMode, WorkspaceOwnershipTable,
            WorkspaceSettingsDraft, WorkspaceSortMode, WorkspaceSummary, validate_workspace_name,
        },
    },
};
use nsh_components::core::prelude::*;
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};

/// 默认主工作台窗口 ID。
pub const MAIN_WINDOW_ID: &str = "main";

/// 设置页面稳定 ID。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsPageId {
    Global,
    Workspace,
    Appearance,
    Window,
    Language,
    MobileNav,
    About,
}

/// 统一由 `AdaptiveModal` 承载的业务弹窗/子窗口请求。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModalRequest {
    Settings {
        initial_page: SettingsPageId,
    },
    WorkspaceManager,
    CreateWorkspace,
    EditWorkspace {
        workspace_id: String,
    },
    WorkspaceDetails {
        workspace_id: String,
    },
    RebindWorkspace {
        workspace_id: String,
    },
    RelocateWorkspace {
        workspace_id: String,
    },
    CreateEntry {
        workspace_id: String,
        parent_dir: String,
        is_folder: bool,
    },
    RenameEntry {
        workspace_id: String,
        rel_path: String,
    },
    TransferEntries {
        workspace_id: String,
        paths: Vec<String>,
        copy: bool,
    },
    EntryDetails {
        workspace_id: String,
        rel_path: String,
    },
}

impl ModalRequest {
    /// 窗口单例 ID（用于原生子窗口去重与聚焦）。
    pub fn window_id(&self) -> &'static str {
        match self {
            Self::Settings { .. } => "modal-settings",
            Self::WorkspaceManager => "modal-workspaces",
            Self::CreateWorkspace => "modal-create-workspace",
            Self::EditWorkspace { .. } => "modal-edit-workspace",
            Self::WorkspaceDetails { .. } => "modal-workspace-details",
            Self::RebindWorkspace { .. } => "modal-rebind-workspace",
            Self::RelocateWorkspace { .. } => "modal-relocate-workspace",
            Self::CreateEntry {
                is_folder: true, ..
            } => "modal-create-folder",
            Self::CreateEntry {
                is_folder: false, ..
            } => "modal-create-note",
            Self::RenameEntry { .. } => "modal-rename-entry",
            Self::TransferEntries { .. } => "modal-transfer-entries",
            Self::EntryDetails { .. } => "modal-entry-details",
        }
    }

    pub fn title(&self, locale: Locale) -> &'static str {
        match self {
            Self::Settings { .. } => t(locale, "设置", "Settings"),
            Self::WorkspaceManager => t(locale, "工作区管理", "Workspaces"),
            Self::CreateWorkspace => t(locale, "创建工作区", "Create Workspace"),
            Self::EditWorkspace { .. } => t(locale, "编辑工作区", "Edit Workspace"),
            Self::WorkspaceDetails { .. } => t(locale, "工作区详情", "Workspace Details"),
            Self::RebindWorkspace { .. } => t(locale, "重新定位工作区", "Locate Workspace"),
            Self::RelocateWorkspace { .. } => t(locale, "更改存储位置", "Change Storage Location"),
            Self::CreateEntry {
                is_folder: true, ..
            } => t(locale, "新建文件夹", "New Folder"),
            Self::CreateEntry {
                is_folder: false, ..
            } => t(locale, "新建笔记", "New Note"),
            Self::RenameEntry { .. } => t(locale, "重命名", "Rename"),
            Self::TransferEntries { copy: true, .. } => t(locale, "复制到...", "Copy To..."),
            Self::TransferEntries { copy: false, .. } => t(locale, "移动到...", "Move To..."),
            Self::EntryDetails { .. } => t(locale, "项目详情", "Entry Details"),
        }
    }
}

/// 单个桌面工作台窗口状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkbenchWindowEntry {
    pub id: String,
    pub workspace_id: Option<String>,
    pub always_on_top: bool,
}

/// 工作区打开操作结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OpenWorkspaceOutcome {
    OpenedInWindow(String),
    FocusedExistingOwner(String),
}

/// 进程级共享的响应式 `AppState`（通过 NSH Context 注入所有窗口与子组件）。
#[derive(Clone, Copy)]
pub struct AppState {
    pub capabilities: PlatformCapabilities,
    pub system_language: Signal<String>,
    pub is_dev: bool,
    pub disk_persistence: bool,
    pub ui_prefs: Signal<GlobalUiPrefs>,
    pub behavior: Signal<GlobalBehaviorSettings>,
    pub desktop_layout: Signal<WorkbenchLayoutState>,
    pub windows: Signal<Vec<WorkbenchWindowEntry>>,
    pub focused_window_id: Signal<String>,
    pub active_modal: Signal<Option<(String, ModalRequest)>>,
    pub workspaces: Signal<Vec<WorkspaceSummary>>,
    pub workspace_sort: Signal<WorkspaceSortMode>,
    pub workspace_group: Signal<WorkspaceGroupMode>,
    pub ownership: Signal<WorkspaceOwnershipTable>,
    pub workspace_settings: Signal<HashMap<String, WorkspaceSettingsDraft>>,
    pub mobile_active_tab: Signal<MobileNavTabId>,
    pub status_banner: Signal<Option<String>>,
    // 阶段 4+5：文件树、搜索替换、共享文档与多分屏/分离辅助窗口状态
    pub file_trees: Signal<HashMap<String, WorkspaceFileTree>>,
    pub explorer_sort: Signal<ExplorerSortMode>,
    pub explorer_group_by_date: Signal<bool>,
    pub clipboard: Signal<Option<FileClipboard>>,
    pub search_options: Signal<SearchOptions>,
    pub documents: Signal<HashMap<String, DocumentSession>>,
    save_owner: Owner,
    pending_saves: Stored<HashMap<String, Spawned<()>>>,
    pub(crate) save_errors: Signal<HashMap<String, String>>,
    pub workbench_panes: Signal<HashMap<String, (PaneNode, String)>>,
    pub aux_windows: Signal<Vec<AuxEditorWindow>>,
    pub mobile_folder_stack: Signal<Vec<String>>,
    pub mobile_active_doc_id: Signal<Option<String>>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn default_demo_workspaces(locale: Locale, caps: PlatformCapabilities) -> Vec<WorkspaceSummary> {
    let ts = now_ms();
    vec![
        WorkspaceSummary {
            id: "ws-default-notes".to_string(),
            display_name: t(locale, "我的笔记", "My Notes").to_string(),
            storage_kind: StorageKind::Managed,
            storage_provider: caps.managed_storage_label(locale.is_zh()).to_string(),
            native_path: "workspaces/my-notes".to_string(),
            created_at: Some(ts),
            last_opened_at: Some(ts),
            modified_at: Some(ts),
        },
        WorkspaceSummary {
            id: "ws-garden-archive".to_string(),
            display_name: t(locale, "知识库归档", "Knowledge Archive").to_string(),
            storage_kind: StorageKind::External,
            storage_provider: t(locale, "本地目录", "Local Folder").to_string(),
            native_path: "workspaces/archive".to_string(),
            created_at: Some(ts.saturating_sub(14 * 86_400_000)),
            last_opened_at: Some(ts.saturating_sub(3 * 86_400_000)),
            modified_at: Some(ts.saturating_sub(10 * 86_400_000)),
        },
    ]
}

impl AppState {
    /// 初始化进程级响应式 `AppState`，自动加载持久化偏好、工作区目录与默认文件树。
    pub fn initialize(
        capabilities: PlatformCapabilities,
        system_language: String,
        is_dev: bool,
        use_disk_persistence: bool,
    ) -> Self {
        let mut prefs = GlobalUiPrefs::default();
        let mut layout = WorkbenchLayoutState::default();
        let mut behavior = GlobalBehaviorSettings::default();

        #[cfg(not(target_arch = "wasm32"))]
        if use_disk_persistence {
            if let Ok(store) = robin_notes_core::store::common() {
                if let Some(v) = store.get("robin.ui.prefs")
                    && let Ok(parsed) = serde_json::from_value::<GlobalUiPrefs>(v)
                {
                    prefs = parsed;
                }
                if let Some(v) = store.get("robin.desktop.layout")
                    && let Ok(parsed) = serde_json::from_value::<WorkbenchLayoutState>(v)
                {
                    layout = parsed;
                }
            }
            let disk_settings = robin_notes_core::settings::Settings::new();
            behavior = GlobalBehaviorSettings {
                auto_check_update: disk_settings.auto_check_update,
                auto_open_last_workspace: disk_settings.auto_open_last_workspace,
                auto_save: disk_settings.auto_save,
                auto_save_interval: disk_settings.auto_save_interval,
                auto_save_focus_change: disk_settings.auto_save_focus_change,
                show_line_number: disk_settings.show_line_number,
                disable_line_wrap: disk_settings.disable_line_wrap,
                source_mode: disk_settings.source_mode,
                link_open_requires_ctrl: disk_settings.link_open_requires_ctrl,
            };
        }

        prefs.normalize();
        layout.normalize();
        apply_theme_prefs(&prefs);

        let locale = prefs.language.resolve(&system_language);

        #[cfg(not(target_arch = "wasm32"))]
        let disk_workspaces = if use_disk_persistence {
            crate::state::workspace_state::core_bridge::list_workspaces()
        } else {
            None
        };
        #[cfg(target_arch = "wasm32")]
        let disk_workspaces: Option<Vec<WorkspaceSummary>> = None;

        let initial_workspaces =
            disk_workspaces.unwrap_or_else(|| default_demo_workspaces(locale, capabilities));

        let mut ownership = WorkspaceOwnershipTable::default();
        let mut main_ws = None;
        if behavior.auto_open_last_workspace {
            #[cfg(not(target_arch = "wasm32"))]
            let preferred = if use_disk_persistence {
                crate::state::workspace_state::core_bridge::last_workspace_id()
            } else {
                None
            };
            #[cfg(target_arch = "wasm32")]
            let preferred: Option<String> = None;

            let target = preferred
                .filter(|id| initial_workspaces.iter().any(|w| &w.id == id))
                .or_else(|| initial_workspaces.first().map(|w| w.id.clone()));
            if let Some(ws_id) = target {
                #[cfg(not(target_arch = "wasm32"))]
                if use_disk_persistence {
                    let _ = crate::state::workspace_state::core_bridge::open_workspace(&ws_id);
                }
                let _ = ownership.claim(MAIN_WINDOW_ID, &ws_id);
                main_ws = Some(ws_id);
            }
        }

        let main_window = WorkbenchWindowEntry {
            id: MAIN_WINDOW_ID.to_string(),
            workspace_id: main_ws.clone(),
            always_on_top: false,
        };

        let mut panes = HashMap::new();
        let default_pane = PaneNode::default();
        let root_group = default_pane.first_group_id();
        panes.insert(MAIN_WINDOW_ID.to_string(), (default_pane, root_group));

        let mut trees = HashMap::new();
        if let Some(ws_id) = &main_ws {
            let ws_name = initial_workspaces
                .iter()
                .find(|w| &w.id == ws_id)
                .map(|w| w.display_name.as_str())
                .unwrap_or("我的笔记");
            #[cfg(not(target_arch = "wasm32"))]
            let loaded = if use_disk_persistence {
                crate::state::explorer_state::fs_bridge::load_workspace_tree(ws_id).ok()
            } else {
                None
            };
            #[cfg(target_arch = "wasm32")]
            let loaded: Option<WorkspaceFileTree> = None;
            trees.insert(
                ws_id.clone(),
                loaded.unwrap_or_else(|| WorkspaceFileTree::seed_demo(ws_name, locale)),
            );
        }

        let initial_workspace_sort = prefs.workspace_sort;
        let initial_workspace_group = prefs.workspace_group;
        let initial_explorer_sort = prefs.explorer_sort;
        let initial_explorer_group_by_date = prefs.explorer_group_by_date;

        Self {
            capabilities,
            system_language: signal(system_language),
            is_dev,
            disk_persistence: use_disk_persistence,
            ui_prefs: signal(prefs),
            behavior: signal(behavior),
            desktop_layout: signal(layout),
            windows: signal(vec![main_window]),
            focused_window_id: signal(MAIN_WINDOW_ID.to_string()),
            active_modal: signal(None),
            workspaces: signal(initial_workspaces),
            workspace_sort: signal(initial_workspace_sort),
            workspace_group: signal(initial_workspace_group),
            ownership: signal(ownership),
            workspace_settings: signal(HashMap::new()),
            mobile_active_tab: signal(MobileNavTabId::Notes),
            status_banner: signal(None),
            file_trees: signal(trees),
            explorer_sort: signal(initial_explorer_sort),
            explorer_group_by_date: signal(initial_explorer_group_by_date),
            clipboard: signal(None),
            search_options: signal(SearchOptions::default()),
            documents: signal(HashMap::new()),
            save_owner: Owner::current(),
            pending_saves: stored(HashMap::new()),
            save_errors: signal(HashMap::new()),
            workbench_panes: signal(panes),
            aux_windows: signal(Vec::new()),
            mobile_folder_stack: signal(Vec::new()),
            mobile_active_doc_id: signal(None),
        }
    }

    pub fn locale(self) -> Locale {
        let sys = self.system_language.get();
        self.ui_prefs.with(|p| p.language.resolve(&sys))
    }

    pub fn resolved_layout(self) -> ResolvedLayout {
        self.ui_prefs
            .with(|p| p.layout_mode.resolve(self.capabilities))
    }

    pub fn app_title(self) -> &'static str {
        app_name(self.locale(), self.is_dev)
    }

    pub fn persist_ui_prefs(self) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence {
            let prefs_val = serde_json::to_value(self.ui_prefs.get_untracked());
            let layout_val = serde_json::to_value(self.desktop_layout.get_untracked());
            if let (Ok(pv), Ok(lv)) = (prefs_val, layout_val) {
                let mut patch = HashMap::new();
                patch.insert("robin.ui.prefs".to_string(), pv);
                patch.insert("robin.desktop.layout".to_string(), lv);
                if let Err(err) = robin_notes_core::store::common_patch_and_save(patch, vec![]) {
                    log::warn!("保存 UI 偏好失败: {err}");
                }
            }
        }
    }

    pub fn update_ui_prefs(self, f: impl FnOnce(&mut GlobalUiPrefs)) {
        self.ui_prefs.update(|p| {
            f(p);
            p.normalize();
            apply_theme_prefs(p);
        });
        let active = self.mobile_active_tab.get_untracked();
        if !self.ui_prefs.with(|p| p.mobile_nav.is_pinned(active)) {
            self.mobile_active_tab.set(MobileNavTabId::Notes);
        }
        self.persist_ui_prefs();
    }

    pub fn update_behavior(self, f: impl FnOnce(&mut GlobalBehaviorSettings)) {
        self.behavior.update(f);
        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence {
            let b = self.behavior.get_untracked();
            let disk = robin_notes_core::settings::Settings {
                first_setup: false,
                auto_check_update: b.auto_check_update,
                auto_open_last_workspace: b.auto_open_last_workspace,
                auto_save: b.auto_save,
                auto_save_interval: b.auto_save_interval,
                auto_save_focus_change: b.auto_save_focus_change,
                show_line_number: b.show_line_number,
                disable_line_wrap: b.disable_line_wrap,
                source_mode: b.source_mode,
                link_open_requires_ctrl: b.link_open_requires_ctrl,
                editor_font: None,
            };
            if let Err(err) = disk.save() {
                log::warn!("保存全局设置失败: {err}");
            }
        }
    }

    pub fn update_desktop_layout(self, f: impl FnOnce(&mut WorkbenchLayoutState)) {
        self.desktop_layout.update(|l| {
            f(l);
            l.normalize();
        });
        self.persist_ui_prefs();
    }

    pub fn set_layout_mode(self, mode: LayoutMode) {
        self.update_ui_prefs(|p| p.layout_mode = mode);
    }

    pub fn set_activity_bar_location(self, loc: ActivityBarLocation) {
        self.update_desktop_layout(|l| {
            l.activity_bar = loc;
            l.primary_visible = true;
        });
    }

    pub fn swap_primary_sidebar_side(self) {
        self.update_desktop_layout(WorkbenchLayoutState::swap_primary_side);
    }

    pub fn toggle_primary_sidebar(self) {
        self.update_desktop_layout(|l| l.primary_visible = !l.primary_visible);
    }

    pub fn toggle_secondary_sidebar(self) {
        self.update_desktop_layout(|l| l.secondary_visible = !l.secondary_visible);
    }

    pub fn move_panel_to_slot(self, panel: PanelId, slot: SidebarSlot) {
        self.update_desktop_layout(|l| l.move_panel_to(panel, slot));
    }

    pub fn set_mobile_explorer_mode(self, mode: MobileExplorerMode) {
        // 切换逐层/Tree 模式时重置目录栈，避免展示失效子路径。
        self.mobile_folder_stack.set(Vec::new());
        self.update_ui_prefs(|p| p.mobile_explorer_mode = mode);
    }

    pub fn set_explorer_sort(self, mode: ExplorerSortMode) {
        self.explorer_sort.set(mode);
        self.ui_prefs.update(|p| p.explorer_sort = mode);
        self.persist_ui_prefs();
    }

    pub fn set_explorer_group_by_date(self, enabled: bool) {
        self.explorer_group_by_date.set(enabled);
        self.ui_prefs.update(|p| p.explorer_group_by_date = enabled);
        self.persist_ui_prefs();
    }

    pub fn set_workspace_sort(self, mode: WorkspaceSortMode) {
        self.workspace_sort.set(mode);
        self.ui_prefs.update(|p| p.workspace_sort = mode);
        self.persist_ui_prefs();
    }

    pub fn set_workspace_group(self, mode: WorkspaceGroupMode) {
        self.workspace_group.set(mode);
        self.ui_prefs.update(|p| p.workspace_group = mode);
        self.persist_ui_prefs();
    }

    pub fn open_modal(self, owner_window_id: impl Into<String>, req: ModalRequest) {
        self.active_modal.set(Some((owner_window_id.into(), req)));
    }

    pub fn close_modal(self) {
        self.active_modal.set(None);
    }

    pub fn toggle_window_always_on_top(self, window_id: &str) {
        if !self.capabilities.supports_always_on_top {
            return;
        }
        self.windows.update(|wins| {
            if let Some(win) = wins.iter_mut().find(|w| w.id == window_id) {
                win.always_on_top = !win.always_on_top;
            }
        });
        self.aux_windows.update(|aux| {
            if let Some(win) = aux.iter_mut().find(|w| w.id == window_id) {
                win.always_on_top = !win.always_on_top;
            }
        });
    }

    pub fn workspace_for_window(self, window_id: &str) -> Option<WorkspaceSummary> {
        let ws_id = self.windows.with(|wins| {
            wins.iter()
                .find(|w| w.id == window_id)
                .and_then(|w| w.workspace_id.clone())
        })?;
        self.workspaces
            .with(|list| list.iter().find(|w| w.id == ws_id).cloned())
    }

    pub fn window_title(self, window_id: &str) -> String {
        let app = self.app_title();
        match self.workspace_for_window(window_id) {
            Some(ws) => format!("{} — {app}", ws.display_name),
            None => app.to_string(),
        }
    }

    /// 确保目标工作区的文件树已加载（优先磁盘，无磁盘时加载演示树）。
    pub fn ensure_file_tree(self, workspace_id: &str) {
        if self.file_trees.with(|m| m.contains_key(workspace_id)) {
            return;
        }
        let ws_name = self
            .workspaces
            .with(|list| {
                list.iter()
                    .find(|w| w.id == workspace_id)
                    .map(|w| w.display_name.clone())
            })
            .unwrap_or_else(|| "Workspace".to_string());
        let locale = self.locale();
        #[cfg(not(target_arch = "wasm32"))]
        let loaded = if self.disk_persistence {
            crate::state::explorer_state::fs_bridge::load_workspace_tree(workspace_id).ok()
        } else {
            None
        };
        #[cfg(target_arch = "wasm32")]
        let loaded: Option<WorkspaceFileTree> = None;

        let tree = loaded.unwrap_or_else(|| WorkspaceFileTree::seed_demo(&ws_name, locale));
        self.file_trees.update(|map| {
            map.insert(workspace_id.to_string(), tree);
        });
    }

    pub fn refresh_file_tree(self, workspace_id: &str) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence
            && let Ok(tree) =
                crate::state::explorer_state::fs_bridge::load_workspace_tree(workspace_id)
        {
            self.file_trees.update(|map| {
                map.insert(workspace_id.to_string(), tree);
            });
            return;
        }
        self.ensure_file_tree(workspace_id);
    }

    /// 重新加载工作区列表（下拉刷新或外部变更后调用）。
    pub fn refresh_workspaces(self) {
        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence
            && let Some(list) = crate::state::workspace_state::core_bridge::list_workspaces()
        {
            self.workspaces.set(list);
        }
    }

    pub fn open_workspace_in_window(
        self,
        window_id: &str,
        workspace_id: &str,
    ) -> Result<OpenWorkspaceOutcome, String> {
        let mut existing_owner = None;
        self.ownership.update(|table| {
            if let Err(owner) = table.claim(window_id, workspace_id) {
                existing_owner = Some(owner);
            }
        });
        if let Some(owner) = existing_owner {
            self.focused_window_id.set(owner.clone());
            self.status_banner.set(Some(
                t(
                    self.locale(),
                    "该工作区已在其他窗口打开，已聚焦对应窗口",
                    "Workspace is already open in another window; focused existing window",
                )
                .to_string(),
            ));
            return Ok(OpenWorkspaceOutcome::FocusedExistingOwner(owner));
        }

        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready() {
            crate::state::workspace_state::core_bridge::open_workspace(workspace_id)?;
        }

        self.ensure_file_tree(workspace_id);

        let ts = now_ms();
        self.workspaces.update(|list| {
            if let Some(ws) = list.iter_mut().find(|w| w.id == workspace_id) {
                ws.last_opened_at = Some(ts);
            }
        });
        self.windows.update(|wins| {
            if let Some(win) = wins.iter_mut().find(|w| w.id == window_id) {
                win.workspace_id = Some(workspace_id.to_string());
            }
        });
        if window_id == MAIN_WINDOW_ID {
            self.mobile_folder_stack.set(Vec::new());
            self.mobile_active_doc_id.set(None);
        }
        self.focused_window_id.set(window_id.to_string());
        Ok(OpenWorkspaceOutcome::OpenedInWindow(window_id.to_string()))
    }

    pub fn open_new_workbench_window(self) -> Option<String> {
        if !self.capabilities.supports_multi_window {
            return None;
        }
        let new_id = format!("workbench-{}", uuid::Uuid::new_v4().simple());
        self.windows.update(|wins| {
            wins.push(WorkbenchWindowEntry {
                id: new_id.clone(),
                workspace_id: None,
                always_on_top: false,
            });
        });
        self.workbench_panes.update(|panes| {
            let tree = PaneNode::default();
            let g = tree.first_group_id();
            panes.insert(new_id.clone(), (tree, g));
        });
        self.focused_window_id.set(new_id.clone());
        Some(new_id)
    }

    pub fn open_workspace_in_new_window(
        self,
        workspace_id: &str,
    ) -> Result<OpenWorkspaceOutcome, String> {
        if let Some(owner) = self
            .ownership
            .with(|table| table.owner_of(workspace_id).map(str::to_string))
        {
            self.focused_window_id.set(owner.clone());
            self.status_banner.set(Some(
                t(
                    self.locale(),
                    "该工作区已在窗口中打开，已聚焦既有窗口",
                    "Workspace already open; focused existing window",
                )
                .to_string(),
            ));
            return Ok(OpenWorkspaceOutcome::FocusedExistingOwner(owner));
        }

        if !self.capabilities.supports_multi_window {
            return self.open_workspace_in_window(MAIN_WINDOW_ID, workspace_id);
        }

        let new_id = self
            .open_new_workbench_window()
            .ok_or_else(|| "当前平台不支持新开窗口".to_string())?;
        match self.open_workspace_in_window(&new_id, workspace_id) {
            Ok(outcome) => Ok(outcome),
            Err(err) => {
                self.close_workbench_window(&new_id);
                Err(err)
            }
        }
    }

    pub fn close_workbench_window(self, window_id: &str) {
        let mut released = None;
        self.ownership.update(|table| {
            released = table.release_window(window_id);
        });
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(ws_id) = released
            && crate::state::workspace_state::core_bridge::is_ready()
        {
            let _ = crate::state::workspace_state::core_bridge::close_workspace(&ws_id);
        }
        self.windows.update(|wins| {
            if wins.len() > 1 {
                wins.retain(|w| w.id != window_id);
            } else if let Some(first) = wins.first_mut() {
                first.workspace_id = None;
            }
        });
        self.workbench_panes.update(|panes| {
            if window_id != MAIN_WINDOW_ID {
                panes.remove(window_id);
            }
        });
    }

    pub fn can_edit_workspace(self, window_id: &str, workspace_id: &str) -> bool {
        self.ownership
            .with(|table| table.can_edit_workspace(window_id, workspace_id))
    }

    pub fn create_workspace(
        self,
        raw_name: &str,
        storage_kind: StorageKind,
        external_path: Option<&str>,
    ) -> Result<WorkspaceSummary, String> {
        let locale = self.locale();
        let name = validate_workspace_name(raw_name, locale)?;

        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready() {
            let created = match storage_kind {
                StorageKind::Managed => {
                    crate::state::workspace_state::core_bridge::create_managed_workspace(&name)?
                }
                StorageKind::External => {
                    let path = external_path
                        .map(str::trim)
                        .filter(|p| !p.is_empty())
                        .ok_or_else(|| {
                            t(
                                locale,
                                "请填写外部存储目录路径",
                                "Please enter a folder path",
                            )
                            .to_string()
                        })?;
                    crate::state::workspace_state::core_bridge::create_external_workspace(
                        &name, path,
                    )?
                }
            };
            if let Some(list) = crate::state::workspace_state::core_bridge::list_workspaces() {
                self.workspaces.set(list);
            }
            return Ok(created);
        }

        let ts = now_ms();
        let path_str = match storage_kind {
            StorageKind::Managed => format!("workspaces/{name}"),
            StorageKind::External => external_path
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .ok_or_else(|| {
                    t(
                        locale,
                        "请填写外部存储目录路径",
                        "Please enter a folder path",
                    )
                    .to_string()
                })?
                .to_string(),
        };
        let summary = WorkspaceSummary {
            id: format!("ws-{}", uuid::Uuid::new_v4().simple()),
            display_name: name,
            storage_kind,
            storage_provider: match storage_kind {
                StorageKind::Managed => self
                    .capabilities
                    .managed_storage_label(locale.is_zh())
                    .to_string(),
                StorageKind::External => t(locale, "本地目录", "Local Folder").to_string(),
            },
            native_path: path_str,
            created_at: Some(ts),
            last_opened_at: None,
            modified_at: Some(ts),
        };
        self.workspaces.update(|list| list.push(summary.clone()));
        Ok(summary)
    }

    pub fn rename_workspace(
        self,
        window_id: &str,
        workspace_id: &str,
        raw_name: &str,
    ) -> Result<(), String> {
        let locale = self.locale();
        if !self.can_edit_workspace(window_id, workspace_id) {
            return Err(t(
                locale,
                "该工作区已在其他窗口打开，无法在当前窗口修改",
                "Workspace is open in another window and cannot be edited here",
            )
            .to_string());
        }
        let name = validate_workspace_name(raw_name, locale)?;

        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready() {
            crate::state::workspace_state::core_bridge::update_display_name(workspace_id, &name)?;
        }

        let ts = now_ms();
        self.workspaces.update(|list| {
            if let Some(ws) = list.iter_mut().find(|w| w.id == workspace_id) {
                ws.display_name = name;
                ws.modified_at = Some(ts);
            }
        });
        Ok(())
    }

    pub fn relocate_workspace(
        self,
        window_id: &str,
        workspace_id: &str,
        new_path: &str,
    ) -> Result<(), String> {
        let locale = self.locale();
        if !self.can_edit_workspace(window_id, workspace_id) {
            return Err(t(
                locale,
                "该工作区已在其他窗口打开，无法更改存储位置",
                "Workspace is open in another window and cannot be relocated",
            )
            .to_string());
        }
        let path = new_path.trim();
        if path.is_empty() {
            return Err(t(locale, "目标路径不能为空", "Target path cannot be empty").to_string());
        }

        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready() {
            crate::state::workspace_state::core_bridge::relocate_to_external(workspace_id, path)?;
        }

        self.workspaces.update(|list| {
            if let Some(ws) = list.iter_mut().find(|w| w.id == workspace_id) {
                ws.storage_kind = StorageKind::External;
                ws.native_path = path.to_string();
                ws.modified_at = Some(now_ms());
            }
        });
        Ok(())
    }

    pub fn remove_workspace(
        self,
        window_id: &str,
        workspace_id: &str,
        delete_files: bool,
    ) -> Result<(), String> {
        let locale = self.locale();
        if !self.can_edit_workspace(window_id, workspace_id) {
            return Err(t(
                locale,
                "该工作区已在其他窗口打开，无法删除",
                "Workspace is open in another window and cannot be removed",
            )
            .to_string());
        }

        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready() {
            crate::state::workspace_state::core_bridge::remove_workspace(
                workspace_id,
                delete_files,
            )?;
        }

        self.ownership.update(|table| {
            if table.owner_of(workspace_id) == Some(window_id) {
                table.release_window(window_id);
            }
        });
        self.windows.update(|wins| {
            for win in wins.iter_mut() {
                if win.workspace_id.as_deref() == Some(workspace_id) {
                    win.workspace_id = None;
                }
            }
        });
        self.workspaces
            .update(|list| list.retain(|w| w.id != workspace_id));
        self.file_trees.update(|m| {
            m.remove(workspace_id);
        });
        Ok(())
    }

    pub fn scan_managed_workspaces(self) -> Result<ScanResultSummary, String> {
        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready() {
            let res = crate::state::workspace_state::core_bridge::scan_managed()?;
            if let Some(list) = crate::state::workspace_state::core_bridge::list_workspaces() {
                self.workspaces.set(list);
            }
            return Ok(res);
        }
        Ok(ScanResultSummary {
            scanned_count: self.workspaces.with(Vec::len) as u32,
            registered_count: 0,
            already_registered_count: self.workspaces.with(Vec::len) as u32,
            conflict_count: 0,
        })
    }

    pub fn get_workspace_settings(self, workspace_id: &str) -> WorkspaceSettingsDraft {
        if let Some(cached) = self
            .workspace_settings
            .with(|map| map.get(workspace_id).cloned())
        {
            return cached;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready()
            && let Ok(loaded) =
                crate::state::workspace_state::core_bridge::load_workspace_settings(workspace_id)
        {
            self.workspace_settings.update(|map| {
                map.insert(workspace_id.to_string(), loaded.clone());
            });
            return loaded;
        }
        WorkspaceSettingsDraft::default()
    }

    pub fn save_workspace_settings(
        self,
        workspace_id: &str,
        draft: WorkspaceSettingsDraft,
    ) -> Result<(), String> {
        #[cfg(not(target_arch = "wasm32"))]
        if crate::state::workspace_state::core_bridge::is_ready() {
            crate::state::workspace_state::core_bridge::save_workspace_settings(
                workspace_id,
                &draft,
            )?;
        }
        self.workspace_settings.update(|map| {
            map.insert(workspace_id.to_string(), draft);
        });
        Ok(())
    }

    // ==================== 阶段 4+5：文件树、搜索替换与文档分屏操作 ====================

    /// 在指定工作区目录中创建笔记文件并可选直接打开。
    pub fn create_note_entry(
        self,
        window_id: &str,
        workspace_id: &str,
        parent_dir: &str,
        raw_name: &str,
        open_immediately: bool,
    ) -> Result<ExplorerEntry, String> {
        self.ensure_file_tree(workspace_id);
        let locale = self.locale();
        let trimmed = raw_name.trim();
        let final_name = if trimmed.is_empty() {
            String::new()
        } else if trimmed.contains('.') {
            trimmed.to_string()
        } else {
            format!("{trimmed}.md")
        };
        let initial_body = format!(
            "# {}\n\n",
            final_name.trim_end_matches(".md").trim_end_matches(".MD")
        );

        let mut created = Err(String::new());
        self.file_trees.update(|map| {
            if let Some(tree) = map.get_mut(workspace_id) {
                created = tree.create_file(parent_dir, &final_name, initial_body.clone(), locale);
            }
        });
        let entry = created?;

        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence {
            let _ = crate::state::explorer_state::fs_bridge::write_text_file(
                workspace_id,
                &entry.path,
                &initial_body,
            );
        }

        if open_immediately {
            self.open_document(window_id, workspace_id, &entry.path, None);
        }
        Ok(entry)
    }

    /// 在指定工作区目录中创建文件夹。
    pub fn create_folder_entry(
        self,
        workspace_id: &str,
        parent_dir: &str,
        raw_name: &str,
    ) -> Result<ExplorerEntry, String> {
        self.ensure_file_tree(workspace_id);
        let locale = self.locale();
        let mut created = Err(String::new());
        self.file_trees.update(|map| {
            if let Some(tree) = map.get_mut(workspace_id) {
                created = tree.create_folder(parent_dir, raw_name, locale);
            }
        });
        let entry = created?;
        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence {
            let _ = crate::state::explorer_state::fs_bridge::create_dir(workspace_id, &entry.path);
        }
        Ok(entry)
    }

    /// 重命名文件或文件夹并同步更新所有已打开文档会话的标题与路径。
    pub fn rename_file_entry(
        self,
        workspace_id: &str,
        old_path: &str,
        raw_new_name: &str,
    ) -> Result<String, String> {
        self.ensure_file_tree(workspace_id);
        let locale = self.locale();
        let mut res = Err(String::new());
        self.file_trees.update(|map| {
            if let Some(tree) = map.get_mut(workspace_id) {
                res = tree.rename_entry(old_path, raw_new_name, locale);
            }
        });
        let new_path = res?;

        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence {
            let _ = crate::state::explorer_state::fs_bridge::rename_path(
                workspace_id,
                old_path,
                &new_path,
            );
        }

        let old_doc_id = DocumentSession::doc_id(workspace_id, old_path);
        let new_doc_id = DocumentSession::doc_id(workspace_id, &new_path);
        self.documents.update(|docs| {
            if let Some(mut session) = docs.remove(&old_doc_id) {
                session.id = new_doc_id.clone();
                session.rel_path = new_path.clone();
                session.title = entry_file_name(&new_path);
                docs.insert(new_doc_id.clone(), session);
            }
        });
        self.replace_doc_id_in_all_panes(&old_doc_id, &new_doc_id);
        Ok(new_path)
    }

    /// 创建文件或目录副本。
    pub fn duplicate_file_entry(self, workspace_id: &str, path: &str) -> Result<String, String> {
        self.ensure_file_tree(workspace_id);
        let locale = self.locale();
        let mut res = Err(String::new());
        self.file_trees.update(|map| {
            if let Some(tree) = map.get_mut(workspace_id) {
                res = tree.duplicate_entry(path, locale);
            }
        });
        let dup_path = res?;
        #[cfg(not(target_arch = "wasm32"))]
        if self.disk_persistence
            && let Some(content) = self.file_trees.with(|m| {
                m.get(workspace_id)
                    .and_then(|t| t.entries.get(&dup_path))
                    .and_then(|e| e.content.clone())
            })
        {
            let _ = crate::state::explorer_state::fs_bridge::write_text_file(
                workspace_id,
                &dup_path,
                &content,
            );
        }
        Ok(dup_path)
    }

    /// 移动或复制一个或多个条目至目标文件夹（含禁止移入自身/子目录校验）。
    pub fn transfer_file_entries(
        self,
        workspace_id: &str,
        sources: &[String],
        target_dir: &str,
        copy: bool,
    ) -> Result<Vec<(String, String)>, String> {
        self.ensure_file_tree(workspace_id);
        let locale = self.locale();
        let mut res = Err(String::new());
        self.file_trees.update(|map| {
            if let Some(tree) = map.get_mut(workspace_id) {
                res = tree.transfer_entries(sources, target_dir, copy, locale);
            }
        });
        let moved = res?;
        if !copy {
            for (old_p, new_p) in &moved {
                #[cfg(not(target_arch = "wasm32"))]
                if self.disk_persistence {
                    let _ = crate::state::explorer_state::fs_bridge::rename_path(
                        workspace_id,
                        old_p,
                        new_p,
                    );
                }
                let old_id = DocumentSession::doc_id(workspace_id, old_p);
                let new_id = DocumentSession::doc_id(workspace_id, new_p);
                self.documents.update(|docs| {
                    if let Some(mut s) = docs.remove(&old_id) {
                        s.id = new_id.clone();
                        s.rel_path = new_p.clone();
                        s.title = entry_file_name(new_p);
                        docs.insert(new_id.clone(), s);
                    }
                });
                self.replace_doc_id_in_all_panes(&old_id, &new_id);
            }
        }
        Ok(moved)
    }

    /// 删除文件或目录，并同步清理所有打开中的对应标签页。
    pub fn remove_file_entries(self, workspace_id: &str, paths: &[String]) {
        let mut removed = Vec::new();
        self.file_trees.update(|map| {
            if let Some(tree) = map.get_mut(workspace_id) {
                removed = tree.remove_entries(paths);
            }
        });
        for p in &removed {
            #[cfg(not(target_arch = "wasm32"))]
            if self.disk_persistence {
                let _ = crate::state::explorer_state::fs_bridge::remove_path(workspace_id, p, true);
            }
            let doc_id = DocumentSession::doc_id(workspace_id, p);
            self.purge_doc_everywhere(&doc_id);
        }
    }

    pub fn set_clipboard(self, workspace_id: &str, paths: Vec<String>, mode: ClipboardMode) {
        self.clipboard.set(Some(FileClipboard {
            workspace_id: workspace_id.to_string(),
            paths,
            mode,
        }));
    }

    pub fn paste_clipboard_into(
        self,
        workspace_id: &str,
        target_dir: &str,
    ) -> Result<usize, String> {
        let Some(clip) = self.clipboard.get_untracked() else {
            return Ok(0);
        };
        if clip.workspace_id != workspace_id {
            return Err(t(
                self.locale(),
                "暂仅支持在同一工作区内粘贴",
                "Paste is currently supported within the same workspace",
            )
            .to_string());
        }
        let copy = clip.mode == ClipboardMode::Copy;
        let moved = self.transfer_file_entries(workspace_id, &clip.paths, target_dir, copy)?;
        if !copy {
            self.clipboard.set(None);
        }
        Ok(moved.len())
    }

    /// 在资源管理器树中定位并展开目标文件的祖先文件夹。
    pub fn reveal_in_explorer(self, workspace_id: &str, rel_path: &str) {
        self.file_trees.update(|map| {
            if let Some(tree) = map.get_mut(workspace_id) {
                tree.reveal_ancestors(rel_path);
            }
        });
        self.update_desktop_layout(|l| l.activate_panel(PanelId::Explorer));
    }

    /// 打开文档：桌面端挂载至当前窗口的活跃分屏标签组，移动端推入编辑器页（自动隐藏底栏）。
    pub fn open_document(
        self,
        window_id: &str,
        workspace_id: &str,
        rel_path: &str,
        target_line: Option<usize>,
    ) {
        self.ensure_file_tree(workspace_id);
        let entry = self.file_trees.with(|m| {
            m.get(workspace_id)
                .and_then(|t| t.entries.get(rel_path).cloned())
        });
        let Some(entry) = entry else {
            return;
        };
        if entry.kind.is_dir() {
            return;
        }

        let doc_id = DocumentSession::doc_id(workspace_id, &entry.path);
        let ts = now_ms();
        self.documents.update(|docs| {
            let session = docs.entry(doc_id.clone()).or_insert_with(|| {
                DocumentSession::new(
                    workspace_id,
                    &entry.path,
                    entry.kind,
                    entry.content.clone().unwrap_or_default(),
                )
            });
            session.last_opened_at = ts;
            if let Some(line) = target_line {
                session.cursor_line = line.max(1);
                session.cursor_col = 1;
            }
        });

        // 同步到桌面工作台分屏标签组
        self.workbench_panes.update(|panes| {
            let (tree, active_group) = panes.entry(window_id.to_string()).or_insert_with(|| {
                let t = PaneNode::default();
                let g = t.first_group_id();
                (t, g)
            });
            if let Some(group) = tree.find_group_mut(active_group) {
                group.open_tab(doc_id.clone());
            } else {
                let first = tree.first_group_id();
                if let Some(group) = tree.find_group_mut(&first) {
                    group.open_tab(doc_id.clone());
                }
                *active_group = first;
            }
        });

        // 移动端自动推入全屏编辑器/图片预览页
        if self.resolved_layout() == ResolvedLayout::Mobile {
            self.mobile_active_doc_id.set(Some(doc_id));
        }
    }

    pub fn update_document_content(self, doc_id: &str, content: String) {
        let lines = content.lines().count().max(1);
        self.documents.update(|docs| {
            if let Some(session) = docs.get_mut(doc_id) {
                session.content = content;
                session.cursor_line = session.cursor_line.clamp(1, lines);
            }
        });
    }

    // 任务随应用状态存活，页面重建或离开编辑器不会丢失最后一次输入。
    pub(crate) fn schedule_auto_save(self, doc_id: &str) {
        self.cancel_auto_save(doc_id);
        let prefs = self.behavior.get_untracked();
        if !prefs.auto_save {
            return;
        }
        let Ok(delay) = std::time::Duration::try_from_secs_f64(prefs.auto_save_interval) else {
            return;
        };
        let id = doc_id.to_owned();
        let timer = self.save_owner.run(|| {
            set_timeout(delay, move || {
                self.pending_saves.with(|jobs| jobs.remove(&id));
                if self.behavior.with_untracked(|b| b.auto_save) {
                    self.save_dirty_document(&id);
                }
            })
        });
        self.pending_saves
            .with(|jobs| jobs.insert(doc_id.to_owned(), timer));
    }

    fn cancel_auto_save(self, doc_id: &str) {
        if let Some(timer) = self.pending_saves.with(|jobs| jobs.remove(doc_id)) {
            timer.cancel();
        }
    }

    pub(crate) fn save_on_blur(self, doc_id: &str) {
        if self.behavior.with_untracked(|b| b.auto_save_focus_change) {
            self.save_dirty_document(doc_id);
        }
    }

    fn save_dirty_document(self, doc_id: &str) {
        if self.documents.with_untracked(|docs| {
            docs.get(doc_id)
                .is_some_and(|d| d.kind == crate::state::EntryKind::Markdown && d.is_dirty())
        }) && let Err(err) = self.save_document(doc_id)
        {
            self.save_errors.update(|errors| {
                errors.insert(doc_id.to_owned(), err);
            });
        }
    }

    pub fn save_document(self, doc_id: &str) -> Result<(), String> {
        let saved_info = self.documents.with_untracked(|docs| {
            docs.get(doc_id).map(|session| {
                (
                    session.workspace_id.clone(),
                    session.rel_path.clone(),
                    session.content.clone(),
                )
            })
        });
        if let Some((ws_id, rel_path, content)) = saved_info {
            #[cfg(not(target_arch = "wasm32"))]
            if self.disk_persistence {
                crate::state::explorer_state::fs_bridge::write_text_file(
                    &ws_id, &rel_path, &content,
                )?;
            }
            self.cancel_auto_save(doc_id);
            self.save_errors.update(|errors| {
                errors.remove(doc_id);
            });
            // 磁盘写入成功后再更新基线，失败时保留未保存标记，允许重试。
            self.documents.update(|docs| {
                if let Some(session) = docs.get_mut(doc_id) {
                    session.saved_content.clone_from(&content);
                }
            });
            self.file_trees.update(|map| {
                if let Some(tree) = map.get_mut(&ws_id) {
                    tree.update_file_content(&rel_path, content);
                }
            });
        }
        Ok(())
    }

    pub fn set_document_view_mode(self, doc_id: &str, mode: EditorViewMode) {
        self.documents.update(|docs| {
            if let Some(session) = docs.get_mut(doc_id) {
                session.view_mode = mode;
            }
        });
    }

    pub fn jump_document_line(self, doc_id: &str, line: usize) {
        self.documents.update(|docs| {
            if let Some(session) = docs.get_mut(doc_id) {
                session.cursor_line = line.max(1);
                session.cursor_col = 1;
            }
        });
    }

    /// 统计某文档在所有工作台窗口与分离辅助窗口中的总引用数。
    pub fn total_doc_refs(self, doc_id: &str) -> usize {
        let wb_refs: usize = self
            .workbench_panes
            .with(|panes| panes.values().map(|(t, _)| t.count_doc_refs(doc_id)).sum());
        let aux_refs: usize = self.aux_windows.with(|wins| {
            wins.iter()
                .map(|w| w.pane_tree.count_doc_refs(doc_id))
                .sum()
        });
        wb_refs + aux_refs
    }

    /// 判断关闭一次对 `doc_id` 的引用时，它是否为该未保存文档的最后一份引用。
    pub fn is_last_dirty_ref(self, doc_id: &str) -> bool {
        let dirty = self
            .documents
            .with(|docs| docs.get(doc_id).is_some_and(DocumentSession::is_dirty));
        dirty && self.total_doc_refs(doc_id) <= 1
    }

    /// 四向拆分编辑器组（主工作台或分离辅助窗口均可调用）。
    pub fn split_tab(
        self,
        window_id: &str,
        group_id: &str,
        doc_id: &str,
        direction: SplitDirection,
    ) {
        let new_group_id = format!("g-{}", uuid::Uuid::new_v4().simple());
        let mut handled = false;
        self.workbench_panes.update(|panes| {
            if let Some((tree, active_group)) = panes.get_mut(window_id)
                && tree.split_group(
                    group_id,
                    direction,
                    doc_id.to_string(),
                    new_group_id.clone(),
                )
            {
                *active_group = new_group_id.clone();
                handled = true;
            }
        });
        if !handled {
            self.aux_windows.update(|wins| {
                if let Some(win) = wins.iter_mut().find(|w| w.id == window_id)
                    && win.pane_tree.split_group(
                        group_id,
                        direction,
                        doc_id.to_string(),
                        new_group_id.clone(),
                    )
                {
                    win.active_group_id = new_group_id.clone();
                }
            });
        }
    }

    /// 关闭指定窗口与标签组中的标签页（若辅助窗口最后一个标签被关，则自动关闭该辅助窗口）。
    pub fn close_tab(self, window_id: &str, group_id: &str, doc_id: &str) {
        let mut handled = false;
        self.workbench_panes.update(|panes| {
            if let Some((tree, active_group)) = panes.get_mut(window_id)
                && let Some(g) = tree.find_group_mut(group_id)
            {
                g.close_tab(doc_id);
                tree.normalize();
                if tree.find_group(active_group).is_none() {
                    *active_group = tree.first_group_id();
                }
                handled = true;
            }
        });
        if !handled {
            self.aux_windows.update(|wins| {
                if let Some(win) = wins.iter_mut().find(|w| w.id == window_id)
                    && let Some(g) = win.pane_tree.find_group_mut(group_id)
                {
                    g.close_tab(doc_id);
                    win.pane_tree.normalize();
                    if win.pane_tree.find_group(&win.active_group_id).is_none() {
                        win.active_group_id = win.pane_tree.first_group_id();
                    }
                }
                wins.retain(|w| w.pane_tree.total_tabs() > 0);
            });
        }
    }

    pub fn activate_tab(self, window_id: &str, group_id: &str, doc_id: &str) {
        self.workbench_panes.update(|panes| {
            if let Some((tree, active_group)) = panes.get_mut(window_id)
                && let Some(g) = tree.find_group_mut(group_id)
            {
                g.active_tab = Some(doc_id.to_string());
                *active_group = group_id.to_string();
            }
        });
        self.aux_windows.update(|wins| {
            if let Some(win) = wins.iter_mut().find(|w| w.id == window_id)
                && let Some(g) = win.pane_tree.find_group_mut(group_id)
            {
                g.active_tab = Some(doc_id.to_string());
                win.active_group_id = group_id.to_string();
            }
        });
    }

    pub fn move_tab_to_other_group(
        self,
        window_id: &str,
        from_group: &str,
        doc_id: &str,
        to_group: &str,
    ) {
        self.workbench_panes.update(|panes| {
            if let Some((tree, active_group)) = panes.get_mut(window_id)
                && tree.move_tab(from_group, doc_id, to_group)
            {
                *active_group = to_group.to_string();
            }
        });
    }

    pub fn close_other_tabs(self, window_id: &str, group_id: &str, keep_doc_id: &str) {
        self.workbench_panes.update(|panes| {
            if let Some((tree, _)) = panes.get_mut(window_id)
                && let Some(g) = tree.find_group_mut(group_id)
            {
                g.tabs.retain(|t| t == keep_doc_id);
                g.active_tab = Some(keep_doc_id.to_string());
            }
        });
    }

    pub fn close_right_tabs(self, window_id: &str, group_id: &str, anchor_doc_id: &str) {
        self.workbench_panes.update(|panes| {
            if let Some((tree, _)) = panes.get_mut(window_id)
                && let Some(g) = tree.find_group_mut(group_id)
                && let Some(pos) = g.tabs.iter().position(|t| t == anchor_doc_id)
            {
                g.tabs.truncate(pos + 1);
                if g.active_tab.as_ref().is_none_or(|a| !g.tabs.contains(a)) {
                    g.active_tab = Some(anchor_doc_id.to_string());
                }
            }
        });
    }

    pub fn close_saved_tabs(self, window_id: &str, group_id: &str) {
        let dirty_ids: Vec<String> = self.documents.with(|docs| {
            docs.iter()
                .filter(|(_, d)| d.is_dirty())
                .map(|(k, _)| k.clone())
                .collect()
        });
        self.workbench_panes.update(|panes| {
            if let Some((tree, active_group)) = panes.get_mut(window_id)
                && let Some(g) = tree.find_group_mut(group_id)
            {
                g.tabs.retain(|t| dirty_ids.contains(t));
                if g.active_tab.as_ref().is_none_or(|a| !g.tabs.contains(a)) {
                    g.active_tab = g.tabs.first().cloned();
                }
                tree.normalize();
                if tree.find_group(active_group).is_none() {
                    *active_group = tree.first_group_id();
                }
            }
        });
    }

    pub fn close_all_tabs(self, window_id: &str, group_id: &str) {
        self.workbench_panes.update(|panes| {
            if let Some((tree, active_group)) = panes.get_mut(window_id)
                && let Some(g) = tree.find_group_mut(group_id)
            {
                g.tabs.clear();
                g.active_tab = None;
                tree.normalize();
                if tree.find_group(active_group).is_none() {
                    *active_group = tree.first_group_id();
                }
            }
        });
    }

    /// 将标签「移动到新窗口 / 复制到新窗口」：
    /// 桌面 OS 创建独立分离辅助编辑器原生窗口，共享同一内存 `DocumentSession`；
    /// iPad 等非多窗口平台自动降级为向右分屏打开。
    pub fn detach_tab_to_aux_window(
        self,
        source_window_id: &str,
        group_id: &str,
        doc_id: &str,
        move_tab: bool,
    ) -> Option<String> {
        if !self.capabilities.supports_multi_window {
            self.split_tab(source_window_id, group_id, doc_id, SplitDirection::Right);
            return None;
        }
        let aux_id = format!("aux-editor-{}", uuid::Uuid::new_v4().simple());
        self.aux_windows.update(|wins| {
            wins.push(AuxEditorWindow::new(aux_id.clone(), doc_id.to_string()));
        });
        if move_tab {
            self.close_tab(source_window_id, group_id, doc_id);
        }
        self.focused_window_id.set(aux_id.clone());
        Some(aux_id)
    }

    pub fn close_aux_window(self, aux_id: &str) {
        self.aux_windows
            .update(|wins| wins.retain(|w| w.id != aux_id));
    }

    /// 查询窗口当前激活的文档会话（供状态栏、大纲面板与顶部标题使用）。
    pub fn active_document_for_window(self, window_id: &str) -> Option<DocumentSession> {
        let active_doc_id = self.workbench_panes.with(|panes| {
            panes.get(window_id).and_then(|(tree, active_g)| {
                tree.find_group(active_g).and_then(|g| g.active_tab.clone())
            })
        });
        let doc_id = active_doc_id.or_else(|| {
            self.aux_windows.with(|wins| {
                wins.iter()
                    .find(|w| w.id == window_id)
                    .and_then(|w| w.pane_tree.find_group(&w.active_group_id))
                    .and_then(|g| g.active_tab.clone())
            })
        })?;
        self.documents.with(|docs| docs.get(&doc_id).cloned())
    }

    /// 列出最近打开的文档列表（按时间倒序，供移动端「最近」Tab 使用）。
    pub fn recent_documents(self) -> Vec<DocumentSession> {
        let mut list: Vec<DocumentSession> =
            self.documents.with(|docs| docs.values().cloned().collect());
        list.sort_by_key(|a| std::cmp::Reverse(a.last_opened_at));
        list
    }

    /// 执行工作区全文搜索（实时叠加已打开文档的内存最新内容）。
    pub fn search_workspace(self, workspace_id: &str) -> SearchOutcome {
        self.ensure_file_tree(workspace_id);
        let opts = self.search_options.get();
        let locale = self.locale();
        let live_docs = self.documents.get();
        self.file_trees.with(|map| {
            let Some(tree) = map.get(workspace_id) else {
                return SearchOutcome::default();
            };
            run_workspace_search(tree, &opts, locale, |rel_path| {
                let doc_id = DocumentSession::doc_id(workspace_id, rel_path);
                live_docs.get(&doc_id).map(|d| d.content.clone())
            })
        })
    }

    /// 在指定文件或整个工作区执行批量替换（同步落盘并更新打开中的 `DocumentSession`）。
    pub fn replace_in_workspace(
        self,
        workspace_id: &str,
        target_path: Option<&str>,
    ) -> Result<usize, String> {
        self.ensure_file_tree(workspace_id);
        let opts = self.search_options.get_untracked();
        let locale = self.locale();
        let outcome = self.search_workspace(workspace_id);
        if let Some(err) = outcome.error {
            return Err(err);
        }

        let mut total_replaced = 0_usize;
        for group in outcome.groups {
            if let Some(filter) = target_path
                && group.path != filter
            {
                continue;
            }
            let doc_id = DocumentSession::doc_id(workspace_id, &group.path);
            let current_text = self
                .documents
                .with(|docs| docs.get(&doc_id).map(|d| d.content.clone()))
                .or_else(|| {
                    self.file_trees.with(|m| {
                        m.get(workspace_id)
                            .and_then(|t| t.entries.get(&group.path))
                            .and_then(|e| e.content.clone())
                    })
                });
            let Some(src) = current_text else {
                continue;
            };
            let (replaced, count) = replace_in_text(&src, &opts, locale)?;
            if count == 0 {
                continue;
            }
            total_replaced += count;

            #[cfg(not(target_arch = "wasm32"))]
            if self.disk_persistence {
                crate::state::explorer_state::fs_bridge::write_text_file(
                    workspace_id,
                    &group.path,
                    &replaced,
                )?;
            }
            self.file_trees.update(|map| {
                if let Some(tree) = map.get_mut(workspace_id) {
                    tree.update_file_content(&group.path, replaced.clone());
                }
            });
            self.documents.update(|docs| {
                if let Some(session) = docs.get_mut(&doc_id) {
                    session.content = replaced.clone();
                    session.saved_content = replaced;
                }
            });
        }
        Ok(total_replaced)
    }

    fn replace_doc_id_in_all_panes(self, old_id: &str, new_id: &str) {
        fn rewrite(node: &mut PaneNode, old_id: &str, new_id: &str) {
            match node {
                PaneNode::Group(g) => {
                    for tab in &mut g.tabs {
                        if tab == old_id {
                            *tab = new_id.to_string();
                        }
                    }
                    if g.active_tab.as_deref() == Some(old_id) {
                        g.active_tab = Some(new_id.to_string());
                    }
                }
                PaneNode::Split { first, second, .. } => {
                    rewrite(first, old_id, new_id);
                    rewrite(second, old_id, new_id);
                }
            }
        }
        self.workbench_panes.update(|panes| {
            for (tree, _) in panes.values_mut() {
                rewrite(tree, old_id, new_id);
            }
        });
        self.aux_windows.update(|wins| {
            for win in wins.iter_mut() {
                rewrite(&mut win.pane_tree, old_id, new_id);
            }
        });
        if self.mobile_active_doc_id.get_untracked().as_deref() == Some(old_id) {
            self.mobile_active_doc_id.set(Some(new_id.to_string()));
        }
    }

    fn purge_doc_everywhere(self, doc_id: &str) {
        self.cancel_auto_save(doc_id);
        self.save_errors.update(|errors| {
            errors.remove(doc_id);
        });
        self.documents.update(|docs| {
            docs.remove(doc_id);
        });
        self.workbench_panes.update(|panes| {
            for (tree, active_g) in panes.values_mut() {
                tree.purge_doc(doc_id);
                if tree.find_group(active_g).is_none() {
                    *active_g = tree.first_group_id();
                }
            }
        });
        self.aux_windows.update(|wins| {
            for win in wins.iter_mut() {
                win.pane_tree.purge_doc(doc_id);
            }
            wins.retain(|w| w.pane_tree.total_tabs() > 0);
        });
        if self.mobile_active_doc_id.get_untracked().as_deref() == Some(doc_id) {
            self.mobile_active_doc_id.set(None);
        }
    }
}

/// 从当前 NSH 响应式上下文获取 `AppState`。
pub fn use_app_state() -> AppState {
    use_context::<AppState>().expect("AppState 必须已在根组件中提供")
}
