//! 跨端 100% 共享的响应式业务状态层。

pub mod app_state;
pub mod date_utils;
pub mod editor_state;
pub mod explorer_state;
pub mod layout;
pub mod prefs;
pub mod search_state;
pub mod workspace_state;

pub use app_state::{
    AppState, MAIN_WINDOW_ID, ModalRequest, OpenWorkspaceOutcome, SettingsPageId,
    WorkbenchWindowEntry, use_app_state,
};
pub use date_utils::{
    DateGroupDirection, DateGroupSection, compare_optional_timestamps, format_timestamp_date,
    format_timestamp_full_datetime, format_timestamp_relative, format_timestamp_relative_at,
    group_items_by_date, group_items_by_date_at, normalize_timestamp_ms,
    timestamp_to_local_datetime,
};
pub use editor_state::{
    AuxEditorWindow, DocumentSession, DocumentStats, EditorGroup, EditorViewMode, OutlineHeading,
    PaneNode, SplitAxis, SplitDirection, extract_markdown_headings,
};
pub use explorer_state::{
    ClipboardMode, EntryKind, ExplorerEntry, ExplorerSortMode, FileClipboard, VisibleTreeRow,
    WorkspaceFileTree, compare_display_names, display_entry_name, entry_file_name,
    is_same_or_descendant, join_rel_path, parent_rel_path, validate_entry_name,
};
pub use layout::{ActivityBarLocation, PanelId, SidebarSide, SidebarSlot, WorkbenchLayoutState};
pub use prefs::{
    AppearanceMode, DEFAULT_ACCENT_HEX, GlobalBehaviorSettings, GlobalUiPrefs, LayoutMode,
    MobileExplorerMode, MobileNavPrefs, MobileNavTabId, ThemeAccent, apply_theme_prefs,
};
pub use search_state::{
    SearchFileGroup, SearchLineMatch, SearchOptions, SearchOutcome, replace_in_text,
    run_workspace_search,
};
pub use workspace_state::{
    ScanResultSummary, StorageKind, WorkspaceGroupMode, WorkspaceOwnershipTable,
    WorkspaceSectionGroup, WorkspaceSettingsDraft, WorkspaceSortMode, WorkspaceSummary,
    group_workspaces, group_workspaces_at, sort_workspaces, validate_workspace_name,
};
