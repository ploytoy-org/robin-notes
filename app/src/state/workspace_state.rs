//! 工作区状态、排序与分组算法、桌面单窗口归属表以及 `robin-notes-core` 磁盘桥接。

use crate::i18n::{Locale, t};
use crate::state::date_utils::{
    DateGroupDirection, compare_optional_timestamps, format_timestamp_relative_at,
    group_items_by_date_at, timestamp_to_local_datetime,
};
use crate::state::explorer_state::compare_display_names;
use chrono::{DateTime, Local};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub use crate::state::date_utils::{format_timestamp_date, normalize_timestamp_ms};

/// 8 种工作区排序方式（完整对标旧版预览图）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkspaceSortMode {
    #[default]
    ModifiedDesc,
    ModifiedAsc,
    OpenedDesc,
    OpenedAsc,
    CreatedDesc,
    CreatedAsc,
    TitleAsc,
    TitleDesc,
}

impl WorkspaceSortMode {
    pub const ALL: [Self; 8] = [
        Self::ModifiedDesc,
        Self::ModifiedAsc,
        Self::OpenedDesc,
        Self::OpenedAsc,
        Self::CreatedDesc,
        Self::CreatedAsc,
        Self::TitleAsc,
        Self::TitleDesc,
    ];

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::ModifiedDesc => t(locale, "最近修改（默认）", "Last Modified (Default)"),
            Self::ModifiedAsc => t(locale, "最早修改", "Oldest Modified"),
            Self::OpenedDesc => t(locale, "最近打开", "Recently Opened"),
            Self::OpenedAsc => t(locale, "最早打开", "Oldest Opened"),
            Self::CreatedDesc => t(locale, "最近创建", "Recently Created"),
            Self::CreatedAsc => t(locale, "最早创建", "Oldest Created"),
            Self::TitleAsc => t(locale, "标题：A–Z", "Title: A–Z"),
            Self::TitleDesc => t(locale, "标题：Z–A", "Title: Z–A"),
        }
    }

    /// 返回当前排序方式对应的时间戳字段。
    pub fn workspace_timestamp(self, ws: &WorkspaceSummary) -> Option<u64> {
        match self {
            Self::ModifiedDesc | Self::ModifiedAsc => ws.modified_at,
            Self::OpenedDesc | Self::OpenedAsc => ws.last_opened_at,
            Self::CreatedDesc | Self::CreatedAsc => ws.created_at,
            Self::TitleAsc | Self::TitleDesc => {
                ws.modified_at.or(ws.last_opened_at).or(ws.created_at)
            }
        }
    }

    /// 返回按日期分组时的组间排序方向（标题排序时默认新日期在前）。
    pub fn date_group_direction(self) -> DateGroupDirection {
        match self {
            Self::ModifiedAsc | Self::OpenedAsc | Self::CreatedAsc => DateGroupDirection::Ascending,
            Self::ModifiedDesc
            | Self::OpenedDesc
            | Self::CreatedDesc
            | Self::TitleAsc
            | Self::TitleDesc => DateGroupDirection::Descending,
        }
    }

    /// 格式化工作区列表副标题的相对时间文案（未知时间按当前排序字段语义提示）。
    pub fn workspace_subtitle_at(
        self,
        ws: &WorkspaceSummary,
        now: DateTime<Local>,
        locale: Locale,
    ) -> String {
        let fallback = match self {
            Self::ModifiedDesc | Self::ModifiedAsc => {
                t(locale, "修改时间未知", "Unknown modified time")
            }
            Self::CreatedDesc | Self::CreatedAsc => {
                t(locale, "创建时间未知", "Unknown created time")
            }
            Self::OpenedDesc | Self::OpenedAsc => t(locale, "打开时间未知", "Unknown opened time"),
            Self::TitleAsc | Self::TitleDesc => t(locale, "时间未知", "Unknown time"),
        };
        format_timestamp_relative_at(self.workspace_timestamp(ws), now, locale)
            .unwrap_or_else(|| fallback.to_string())
    }

    /// 使用当前本地时间格式化工作区副标题相对时间。
    pub fn workspace_subtitle(self, ws: &WorkspaceSummary, locale: Locale) -> String {
        self.workspace_subtitle_at(ws, Local::now(), locale)
    }

    /// 是否为按标题排序。
    pub const fn is_title_sort(self) -> bool {
        matches!(self, Self::TitleAsc | Self::TitleDesc)
    }

    /// 标题排序时自动禁用分组（对齐 `lonanote_rn`），切回时间排序后恢复用户分组偏好。
    pub const fn effective_group_mode(self, requested: WorkspaceGroupMode) -> WorkspaceGroupMode {
        if self.is_title_sort() {
            WorkspaceGroupMode::None
        } else {
            requested
        }
    }
}

/// 3 种工作区分组方式（完整对标旧版预览图）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkspaceGroupMode {
    #[default]
    ByDate,
    ByStorage,
    None,
}

impl WorkspaceGroupMode {
    pub const ALL: [Self; 3] = [Self::ByDate, Self::ByStorage, Self::None];

    pub fn label(self, locale: Locale) -> &'static str {
        match self {
            Self::ByDate => t(locale, "按日期分组（默认）", "Group by Date (Default)"),
            Self::ByStorage => t(locale, "按存储位置分组", "Group by Storage Location"),
            Self::None => t(locale, "不分组", "No Grouping"),
        }
    }
}

/// 工作区存储类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StorageKind {
    Managed,
    External,
}

/// 跨端统一的工作区展示摘要模型。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSummary {
    pub id: String,
    pub display_name: String,
    pub storage_kind: StorageKind,
    pub storage_provider: String,
    pub native_path: String,
    pub created_at: Option<u64>,
    pub last_opened_at: Option<u64>,
    pub modified_at: Option<u64>,
}

/// 跨端统一的工作区设置草稿（对应 `.robin/settings.json`）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceSettingsDraft {
    pub follow_gitignore: bool,
    pub custom_ignore: String,
    pub upload_image_path: String,
    pub upload_attachment_path: String,
    pub history_snapshot_count: usize,
    pub history_snapshot_interval_minutes: u32,
}

impl Default for WorkspaceSettingsDraft {
    fn default() -> Self {
        Self {
            follow_gitignore: true,
            custom_ignore: "# robin\n.robin\n\n# git\n.git/\n".to_string(),
            upload_image_path: "assets/images".to_string(),
            upload_attachment_path: "assets/attachments".to_string(),
            history_snapshot_count: 5,
            history_snapshot_interval_minutes: 5,
        }
    }
}

/// 分组后的工作区展示区块。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSectionGroup {
    pub key: String,
    pub title: String,
    pub items: Vec<WorkspaceSummary>,
}

/// 工作区单窗口独占归属表：
/// 同一 `workspace_id` 同一时刻只允许由一个工作台窗口持有。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorkspaceOwnershipTable {
    window_to_workspace: HashMap<String, String>,
    workspace_to_window: HashMap<String, String>,
}

impl WorkspaceOwnershipTable {
    /// 查询某个工作区当前归属的窗口 ID。
    pub fn owner_of(&self, workspace_id: &str) -> Option<&str> {
        self.workspace_to_window
            .get(workspace_id)
            .map(String::as_str)
    }

    /// 查询某个窗口当前绑定的工作区 ID。
    pub fn workspace_of(&self, window_id: &str) -> Option<&str> {
        self.window_to_workspace.get(window_id).map(String::as_str)
    }

    /// 尝试将 `workspace_id` 绑定至 `window_id`；若已被其他窗口持有，返回 `Err(owner_window_id)`。
    pub fn claim(&mut self, window_id: &str, workspace_id: &str) -> Result<(), String> {
        if let Some(existing_owner) = self.workspace_to_window.get(workspace_id)
            && existing_owner != window_id
        {
            return Err(existing_owner.clone());
        }
        if let Some(old_ws) = self.window_to_workspace.remove(window_id) {
            self.workspace_to_window.remove(&old_ws);
        }
        self.window_to_workspace
            .insert(window_id.to_string(), workspace_id.to_string());
        self.workspace_to_window
            .insert(workspace_id.to_string(), window_id.to_string());
        Ok(())
    }

    /// 释放某个窗口持有的工作区归属。
    pub fn release_window(&mut self, window_id: &str) -> Option<String> {
        let ws_id = self.window_to_workspace.remove(window_id)?;
        self.workspace_to_window.remove(&ws_id);
        Some(ws_id)
    }

    /// 权限校验：未打开工作区可由任意窗口编辑，已打开工作区仅归属窗口可编辑（改名/迁移/重定位/删除）。
    pub fn can_edit_workspace(&self, window_id: &str, workspace_id: &str) -> bool {
        match self.owner_of(workspace_id) {
            None => true,
            Some(owner) => owner == window_id,
        }
    }
}

/// 校验工作区名称是否合法，返回去除首尾空白后的名称。
pub fn validate_workspace_name(raw: &str, locale: Locale) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(t(
            locale,
            "工作区名称不能为空",
            "Workspace name cannot be empty",
        )
        .to_string());
    }
    if trimmed.chars().count() > 80 {
        return Err(t(
            locale,
            "工作区名称不能超过 80 个字符",
            "Workspace name must be 80 characters or fewer",
        )
        .to_string());
    }
    const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];
    if trimmed
        .chars()
        .any(|ch| ch.is_control() || FORBIDDEN.contains(&ch))
    {
        return Err(t(
            locale,
            "工作区名称包含非法路径字符",
            "Workspace name contains invalid path characters",
        )
        .to_string());
    }
    Ok(trimmed.to_string())
}

/// 按排序方式对工作区列表执行稳定排序（时间排序时未知时间始终置底）。
pub fn sort_workspaces(items: &mut [WorkspaceSummary], sort: WorkspaceSortMode) {
    items.sort_by(|a, b| {
        let ord = match sort {
            WorkspaceSortMode::ModifiedDesc => {
                compare_optional_timestamps(a.modified_at, b.modified_at, true)
            }
            WorkspaceSortMode::ModifiedAsc => {
                compare_optional_timestamps(a.modified_at, b.modified_at, false)
            }
            WorkspaceSortMode::OpenedDesc => {
                compare_optional_timestamps(a.last_opened_at, b.last_opened_at, true)
            }
            WorkspaceSortMode::OpenedAsc => {
                compare_optional_timestamps(a.last_opened_at, b.last_opened_at, false)
            }
            WorkspaceSortMode::CreatedDesc => {
                compare_optional_timestamps(a.created_at, b.created_at, true)
            }
            WorkspaceSortMode::CreatedAsc => {
                compare_optional_timestamps(a.created_at, b.created_at, false)
            }
            WorkspaceSortMode::TitleAsc => {
                compare_display_names(&a.display_name, &b.display_name, false)
            }
            WorkspaceSortMode::TitleDesc => {
                compare_display_names(&a.display_name, &b.display_name, true)
            }
        };
        ord.then_with(|| compare_display_names(&a.display_name, &b.display_name, false))
            .then_with(|| a.id.cmp(&b.id))
    });
}

/// 按给定本地基准时间对工作区列表执行排序与分组。
pub fn group_workspaces_at(
    items: &[WorkspaceSummary],
    sort: WorkspaceSortMode,
    group: WorkspaceGroupMode,
    now: DateTime<Local>,
    locale: Locale,
) -> Vec<WorkspaceSectionGroup> {
    let mut sorted = items.to_vec();
    sort_workspaces(&mut sorted, sort);
    if sorted.is_empty() {
        return Vec::new();
    }

    match group {
        WorkspaceGroupMode::None => vec![WorkspaceSectionGroup {
            key: "all".to_string(),
            title: t(locale, "全部工作区", "All Workspaces").to_string(),
            items: sorted,
        }],
        WorkspaceGroupMode::ByStorage => {
            let mut managed = Vec::new();
            let mut external = Vec::new();
            for item in sorted {
                match item.storage_kind {
                    StorageKind::Managed => managed.push(item),
                    StorageKind::External => external.push(item),
                }
            }
            let mut out = Vec::new();
            if !managed.is_empty() {
                out.push(WorkspaceSectionGroup {
                    key: "managed".to_string(),
                    title: t(locale, "应用托管存储", "Managed Storage").to_string(),
                    items: managed,
                });
            }
            if !external.is_empty() {
                out.push(WorkspaceSectionGroup {
                    key: "external".to_string(),
                    title: t(locale, "本地外部目录", "External Folders").to_string(),
                    items: external,
                });
            }
            out
        }
        WorkspaceGroupMode::ByDate => group_items_by_date_at(
            sorted,
            |item| sort.workspace_timestamp(item),
            sort.date_group_direction(),
            now,
            locale,
        )
        .into_iter()
        .map(|section| WorkspaceSectionGroup {
            key: section.id,
            title: section.title,
            items: section.items,
        })
        .collect(),
    }
}

/// 对工作区列表执行排序与分组。
pub fn group_workspaces(
    items: &[WorkspaceSummary],
    sort: WorkspaceSortMode,
    group: WorkspaceGroupMode,
    now_ms: u64,
    locale: Locale,
) -> Vec<WorkspaceSectionGroup> {
    let now = timestamp_to_local_datetime(Some(now_ms)).unwrap_or_else(Local::now);
    group_workspaces_at(items, sort, group, now, locale)
}

/// 扫描结果摘要。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanResultSummary {
    pub scanned_count: u32,
    pub registered_count: u32,
    pub already_registered_count: u32,
    pub conflict_count: u32,
}

/// 本地真实 `robin-notes-core::WorkspaceManager` 磁盘桥接（非 `wasm32` 目标可用）。
#[cfg(not(target_arch = "wasm32"))]
pub mod core_bridge {
    use super::*;
    use robin_notes_core::workspace::{
        LocalFsResolver, StorageProviderId, StorageResourceRef, WorkspaceId, WorkspaceListItem,
        WorkspaceManager, WorkspaceRelativePath, WorkspaceSettings, WorkspaceStorageBindingRequest,
        WorkspaceStorageKindView, WorkspaceStorageLocation, WorkspaceStorageTarget,
        install_workspace_manager, workspace_manager,
    };
    use std::path::PathBuf;
    use std::sync::{Arc, OnceLock};

    pub const MANAGED_PROVIDER_ID: &str = "local_managed";
    pub const EXTERNAL_PROVIDER_ID: &str = "local_external";

    static TOKIO_RT: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    static CORE_READY: OnceLock<bool> = OnceLock::new();

    fn runtime() -> &'static tokio::runtime::Runtime {
        TOKIO_RT.get_or_init(|| {
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .expect("创建 Robin Notes 异步运行时失败")
        })
    }

    /// 尝试初始化真实磁盘 `WorkspaceManager`（当宿主未设置有效 `data_dir` 时返回 `false` 退化为内存模式）。
    pub fn init_if_available(data_dir: Option<PathBuf>) -> bool {
        *CORE_READY.get_or_init(|| {
            let Some(data_dir) = data_dir else {
                return false;
            };
            let managed_root = data_dir.join("workspaces");
            let _ = std::fs::create_dir_all(&managed_root);
            let resolver = LocalFsResolver::new()
                .with_managed_provider(
                    StorageProviderId::parse(MANAGED_PROVIDER_ID).expect("valid provider"),
                    managed_root,
                )
                .with_external_provider(
                    StorageProviderId::parse(EXTERNAL_PROVIDER_ID).expect("valid provider"),
                );

            let res = runtime().block_on(async {
                let manager = WorkspaceManager::load(&data_dir, Arc::new(resolver)).await?;
                let _ = manager
                    .create_initial_workspace_if_needed(
                        StorageProviderId::parse(MANAGED_PROVIDER_ID).expect("valid provider"),
                    )
                    .await;
                Ok::<WorkspaceManager, robin_notes_core::workspace::WorkspaceError>(manager)
            });

            match res {
                Ok(manager) => {
                    let _ = install_workspace_manager(manager);
                    true
                }
                Err(err) => {
                    log::error!("初始化 WorkspaceManager 失败，将回退内存模式: {err}");
                    false
                }
            }
        })
    }

    pub fn is_ready() -> bool {
        CORE_READY.get().copied().unwrap_or(false)
    }

    fn map_item(item: WorkspaceListItem) -> WorkspaceSummary {
        let native_path = match &item.storage.directory_name {
            Some(dir) => format!("workspaces/{}", dir.as_str()),
            None => item.storage.provider_id.as_str().to_string(),
        };
        WorkspaceSummary {
            id: item.id.to_string(),
            display_name: item.display_name,
            storage_kind: match item.storage_kind {
                WorkspaceStorageKindView::Managed => StorageKind::Managed,
                WorkspaceStorageKindView::External => StorageKind::External,
            },
            storage_provider: item.storage.provider_id.as_str().to_string(),
            native_path,
            created_at: item.created_at,
            last_opened_at: item.last_opened_at,
            modified_at: item.modified_at,
        }
    }

    pub fn list_workspaces() -> Option<Vec<WorkspaceSummary>> {
        if !is_ready() {
            return None;
        }
        let items = runtime().block_on(workspace_manager().list_workspaces());
        Some(items.into_iter().map(map_item).collect())
    }

    pub fn last_workspace_id() -> Option<String> {
        if !is_ready() {
            return None;
        }
        runtime()
            .block_on(workspace_manager().get_last_workspace_id())
            .map(|id| id.to_string())
    }

    pub fn create_managed_workspace(display_name: &str) -> Result<WorkspaceSummary, String> {
        let provider = StorageProviderId::parse(MANAGED_PROVIDER_ID).map_err(|e| e.to_string())?;
        let name = display_name.to_string();
        runtime().block_on(async move {
            let created = workspace_manager()
                .create_managed_workspace(provider, name)
                .await
                .map_err(|e| e.to_string())?;
            let list = workspace_manager().list_workspaces().await;
            list.into_iter()
                .find(|w| w.id == created.id)
                .map(map_item)
                .ok_or_else(|| "创建后未找到工作区记录".to_string())
        })
    }

    pub fn create_external_workspace(
        display_name: &str,
        folder_path: &str,
    ) -> Result<WorkspaceSummary, String> {
        let provider = StorageProviderId::parse(EXTERNAL_PROVIDER_ID).map_err(|e| e.to_string())?;
        let name = display_name.to_string();
        let req = WorkspaceStorageBindingRequest {
            provider_id: provider,
            provider_schema_version: 1,
            location: WorkspaceStorageLocation::External {
                resource_ref: StorageResourceRef::parse(folder_path).map_err(|e| e.to_string())?,
            },
        };
        runtime().block_on(async move {
            let created = workspace_manager()
                .create_external_workspace(req, name)
                .await
                .map_err(|e| e.to_string())?;
            let list = workspace_manager().list_workspaces().await;
            list.into_iter()
                .find(|w| w.id == created.id)
                .map(map_item)
                .ok_or_else(|| "创建后未找到工作区记录".to_string())
        })
    }

    pub fn open_workspace(id: &str) -> Result<(), String> {
        if !is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        runtime().block_on(async move {
            workspace_manager()
                .open_workspace(&ws_id)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }

    pub fn close_workspace(id: &str) -> Result<(), String> {
        if !is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        runtime().block_on(async move {
            workspace_manager()
                .close_workspace(&ws_id)
                .await
                .map_err(|e| e.to_string())
        })
    }

    pub fn update_display_name(id: &str, new_name: &str) -> Result<(), String> {
        if !is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        let name = new_name.to_string();
        runtime().block_on(async move {
            workspace_manager()
                .update_display_name(&ws_id, name)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }

    pub fn remove_workspace(id: &str, delete_files: bool) -> Result<(), String> {
        if !is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        runtime().block_on(async move {
            workspace_manager()
                .remove_workspace(&ws_id, delete_files)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }

    pub fn rebind_external(id: &str, path: &str) -> Result<(), String> {
        if !is_ready() {
            return Err("工作区服务尚未就绪".into());
        }
        let id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        let binding = WorkspaceStorageBindingRequest {
            provider_id: StorageProviderId::parse(EXTERNAL_PROVIDER_ID)
                .map_err(|e| e.to_string())?,
            provider_schema_version: 1,
            location: WorkspaceStorageLocation::External {
                resource_ref: StorageResourceRef::parse(path).map_err(|e| e.to_string())?,
            },
        };
        runtime().block_on(async move {
            workspace_manager()
                .rebind_workspace(&id, binding)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }

    pub fn relocate_to_external(id: &str, target_path: &str) -> Result<(), String> {
        if !is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        let provider = StorageProviderId::parse(EXTERNAL_PROVIDER_ID).map_err(|e| e.to_string())?;
        let target = WorkspaceStorageTarget::External {
            binding: WorkspaceStorageBindingRequest {
                provider_id: provider,
                provider_schema_version: 1,
                location: WorkspaceStorageLocation::External {
                    resource_ref: StorageResourceRef::parse(target_path)
                        .map_err(|e| e.to_string())?,
                },
            },
        };
        runtime().block_on(async move {
            workspace_manager()
                .relocate_workspace(&ws_id, target)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }

    pub fn scan_managed() -> Result<ScanResultSummary, String> {
        if !is_ready() {
            return Ok(ScanResultSummary::default());
        }
        runtime().block_on(async move {
            let res = workspace_manager()
                .scan_managed_workspaces()
                .await
                .map_err(|e| e.to_string())?;
            Ok(ScanResultSummary {
                scanned_count: res.scanned_count,
                registered_count: res.registered_count,
                already_registered_count: res.already_registered_count,
                conflict_count: res.id_conflicts.len() as u32,
            })
        })
    }

    pub fn load_workspace_settings(id: &str) -> Result<WorkspaceSettingsDraft, String> {
        if !is_ready() {
            return Ok(WorkspaceSettingsDraft::default());
        }
        let ws_id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        runtime().block_on(async move {
            let s = workspace_manager()
                .get_settings(&ws_id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(WorkspaceSettingsDraft {
                follow_gitignore: s.follow_gitignore,
                custom_ignore: s.custom_ignore,
                upload_image_path: s.upload_image_path.as_str().to_string(),
                upload_attachment_path: s.upload_attachment_path.as_str().to_string(),
                history_snapshot_count: s.history_snapshot_count,
                history_snapshot_interval_minutes: s.history_snapshot_interval_minutes,
            })
        })
    }

    pub fn save_workspace_settings(id: &str, draft: &WorkspaceSettingsDraft) -> Result<(), String> {
        if !is_ready() {
            return Ok(());
        }
        let ws_id = WorkspaceId::parse(id).map_err(|e| e.to_string())?;
        let upload_image_path = WorkspaceRelativePath::parse(&draft.upload_image_path)
            .map_err(|e| format!("图片目录非法: {e}"))?;
        let upload_attachment_path = WorkspaceRelativePath::parse(&draft.upload_attachment_path)
            .map_err(|e| format!("附件目录非法: {e}"))?;
        let settings = WorkspaceSettings {
            schema_version: 1,
            follow_gitignore: draft.follow_gitignore,
            custom_ignore: draft.custom_ignore.clone(),
            upload_image_path,
            upload_attachment_path,
            history_snapshot_count: draft.history_snapshot_count,
            history_snapshot_interval_minutes: draft.history_snapshot_interval_minutes,
            sync: None,
        };
        runtime().block_on(async move {
            workspace_manager()
                .set_settings(&ws_id, settings)
                .await
                .map(|_| ())
                .map_err(|e| e.to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn sample(id: &str, name: &str, modified: Option<u64>, kind: StorageKind) -> WorkspaceSummary {
        WorkspaceSummary {
            id: id.into(),
            display_name: name.into(),
            storage_kind: kind,
            storage_provider: "local".into(),
            native_path: format!("/tmp/{id}"),
            created_at: modified,
            last_opened_at: modified,
            modified_at: modified,
        }
    }

    #[test]
    fn ownership_enforces_single_writer_and_edit_permission() {
        let mut table = WorkspaceOwnershipTable::default();
        assert!(table.can_edit_workspace("main", "ws-1"));

        // 窗口 main 持有 ws-1
        assert!(table.claim("main", "ws-1").is_ok());
        assert_eq!(table.owner_of("ws-1"), Some("main"));
        assert!(table.can_edit_workspace("main", "ws-1"));
        assert!(!table.can_edit_workspace("win-2", "ws-1"));

        // 窗口 win-2 尝试抢占 ws-1 必须被拒绝并指明聚焦 main
        assert_eq!(table.claim("win-2", "ws-1"), Err("main".to_string()));
        assert_eq!(table.workspace_of("win-2"), None);

        // 窗口 main 切换到 ws-2 后自动释放 ws-1
        assert!(table.claim("main", "ws-2").is_ok());
        assert_eq!(table.owner_of("ws-1"), None);
        assert!(table.can_edit_workspace("win-2", "ws-1"));
        assert!(table.claim("win-2", "ws-1").is_ok());

        // 关闭窗口释放归属
        assert_eq!(table.release_window("win-2"), Some("ws-1".to_string()));
        assert_eq!(table.owner_of("ws-1"), None);
    }

    #[test]
    fn validates_workspace_names_and_handles_all_sort_and_group_modes() {
        assert!(validate_workspace_name("   ", Locale::Zh).is_err());
        assert!(validate_workspace_name("bad/name", Locale::En).is_err());
        assert_eq!(
            validate_workspace_name("  我的笔记  ", Locale::Zh).unwrap(),
            "我的笔记"
        );

        let now = 1_798_400_000_000_u64;
        let items = vec![
            sample(
                "a",
                "Beta",
                Some(now - 2 * 86_400_000),
                StorageKind::Managed,
            ),
            sample("b", "Alpha", None, StorageKind::External),
            sample(
                "c",
                "Gamma",
                Some(now - 15 * 86_400_000),
                StorageKind::Managed,
            ),
        ];

        for sort in WorkspaceSortMode::ALL {
            for group in WorkspaceGroupMode::ALL {
                let sections = group_workspaces(&items, sort, group, now, Locale::Zh);
                let total: usize = sections.iter().map(|s| s.items.len()).sum();
                assert_eq!(total, 3);
            }
        }

        let by_title = group_workspaces(
            &items,
            WorkspaceSortMode::TitleAsc,
            WorkspaceGroupMode::None,
            now,
            Locale::Zh,
        );
        assert_eq!(by_title[0].items[0].display_name, "Alpha");
        assert_eq!(by_title[0].items[2].display_name, "Gamma");

        // 空列表不 panic
        assert!(
            group_workspaces(
                &[],
                WorkspaceSortMode::ModifiedDesc,
                WorkspaceGroupMode::ByDate,
                now,
                Locale::Zh
            )
            .is_empty()
        );
    }

    #[test]
    fn groups_workspaces_with_ios_notes_buckets_and_sort_direction() {
        let now_dt = Local
            .with_ymd_and_hms(2027, 4, 15, 19, 38, 0)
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
        let items = vec![
            sample("unknown", "Unknown", None, StorageKind::Managed),
            sample(
                "today",
                "Today",
                ts_ms(2027, 4, 15, 8, 5),
                StorageKind::Managed,
            ),
            sample(
                "yesterday",
                "Yesterday",
                ts_ms(2027, 4, 14, 23, 50),
                StorageKind::Managed,
            ),
            sample(
                "past7",
                "Past7",
                ts_ms(2027, 4, 11, 10, 0),
                StorageKind::Managed,
            ),
            sample(
                "past30",
                "Past30",
                ts_ms(2027, 3, 25, 10, 0),
                StorageKind::Managed,
            ),
            sample(
                "month",
                "Feb",
                ts_ms(2027, 2, 10, 10, 0),
                StorageKind::Managed,
            ),
            sample(
                "year",
                "LastYear",
                ts_ms(2026, 12, 13, 10, 0),
                StorageKind::Managed,
            ),
        ];

        // 降序：今天 -> 昨天 -> 过去 7 天 -> 过去 30 天 -> 2月 -> 2026年 -> 日期未知
        let desc = group_workspaces(
            &items,
            WorkspaceSortMode::ModifiedDesc,
            WorkspaceGroupMode::ByDate,
            now_dt.timestamp_millis() as u64,
            Locale::Zh,
        );
        let desc_titles: Vec<&str> = desc.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            desc_titles,
            vec![
                "今天",
                "昨天",
                "过去 7 天",
                "过去 30 天",
                "2月",
                "2026年",
                "日期未知"
            ]
        );

        // 升序：最旧分组在前，日期未知仍位于末尾
        let asc = group_workspaces(
            &items,
            WorkspaceSortMode::ModifiedAsc,
            WorkspaceGroupMode::ByDate,
            now_dt.timestamp_millis() as u64,
            Locale::Zh,
        );
        let asc_titles: Vec<&str> = asc.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(
            asc_titles,
            vec![
                "2026年",
                "2月",
                "过去 30 天",
                "过去 7 天",
                "昨天",
                "今天",
                "日期未知"
            ]
        );

        // 升序排序时未知时间也应置底
        let mut sorted_asc = items.clone();
        sort_workspaces(&mut sorted_asc, WorkspaceSortMode::ModifiedAsc);
        assert_eq!(sorted_asc.last().unwrap().id, "unknown");
    }
}
