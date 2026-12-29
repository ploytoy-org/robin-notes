//! 工作区状态、排序与分组算法、桌面单窗口归属表以及 `robin-notes-core` 磁盘桥接。

use crate::i18n::{Locale, t};
use chrono::{Datelike, Local, TimeZone};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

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

/// 兼容秒级与毫秒级 Unix 时间戳，统一转换为毫秒。
pub fn normalize_timestamp_ms(ts: u64) -> u64 {
    if ts < 10_000_000_000 {
        ts.saturating_mul(1000)
    } else {
        ts
    }
}

/// 格式化 Unix 时间戳（自动兼容秒/毫秒）为 `YYYY/MM/DD`。
pub fn format_timestamp_date(ts_raw: Option<u64>, locale: Locale) -> String {
    let Some(raw) = ts_raw else {
        return t(locale, "未知日期", "Unknown date").to_string();
    };
    let secs = (normalize_timestamp_ms(raw) / 1000) as i64;
    match Local.timestamp_opt(secs, 0).single() {
        Some(dt) => format!("{:04}/{:02}/{:02}", dt.year(), dt.month(), dt.day()),
        None => t(locale, "未知日期", "Unknown date").to_string(),
    }
}

/// 按排序方式对工作区列表执行稳定排序。
pub fn sort_workspaces(items: &mut [WorkspaceSummary], sort: WorkspaceSortMode) {
    items.sort_by(|a, b| {
        let ord = match sort {
            WorkspaceSortMode::ModifiedDesc => b.modified_at.cmp(&a.modified_at),
            WorkspaceSortMode::ModifiedAsc => a.modified_at.cmp(&b.modified_at),
            WorkspaceSortMode::OpenedDesc => b.last_opened_at.cmp(&a.last_opened_at),
            WorkspaceSortMode::OpenedAsc => a.last_opened_at.cmp(&b.last_opened_at),
            WorkspaceSortMode::CreatedDesc => b.created_at.cmp(&a.created_at),
            WorkspaceSortMode::CreatedAsc => a.created_at.cmp(&b.created_at),
            WorkspaceSortMode::TitleAsc => a
                .display_name
                .to_lowercase()
                .cmp(&b.display_name.to_lowercase()),
            WorkspaceSortMode::TitleDesc => b
                .display_name
                .to_lowercase()
                .cmp(&a.display_name.to_lowercase()),
        };
        ord.then_with(|| a.display_name.cmp(&b.display_name))
            .then_with(|| a.id.cmp(&b.id))
    });
}

fn date_bucket(ts_raw: Option<u64>, now_ms: u64, locale: Locale) -> (String, String) {
    let Some(raw) = ts_raw else {
        return (
            "z-unknown".to_string(),
            t(locale, "更早", "Earlier").to_string(),
        );
    };
    let ts = normalize_timestamp_ms(raw);
    let day_ms = 86_400_000_u64;
    if now_ms >= ts && now_ms - ts < 7 * day_ms {
        return (
            "0-7d".to_string(),
            t(locale, "过去 7 天", "Previous 7 Days").to_string(),
        );
    }
    if now_ms >= ts && now_ms - ts < 30 * day_ms {
        return (
            "1-30d".to_string(),
            t(locale, "过去 30 天", "Previous 30 Days").to_string(),
        );
    }
    if let Some(dt) = Local.timestamp_opt((ts / 1000) as i64, 0).single() {
        let key = format!("2-{:04}-{:02}", 9999 - dt.year(), 99 - dt.month());
        let label = if locale.is_zh() {
            format!("{} 年 {} 月", dt.year(), dt.month())
        } else {
            format!("{:04}-{:02}", dt.year(), dt.month())
        };
        return (key, label);
    }
    (
        "z-unknown".to_string(),
        t(locale, "更早", "Earlier").to_string(),
    )
}

/// 对工作区列表执行排序与分组。
pub fn group_workspaces(
    items: &[WorkspaceSummary],
    sort: WorkspaceSortMode,
    group: WorkspaceGroupMode,
    now_ms: u64,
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
        WorkspaceGroupMode::ByDate => {
            let mut buckets: BTreeMap<String, (String, Vec<WorkspaceSummary>)> = BTreeMap::new();
            for item in sorted {
                let ts = match sort {
                    WorkspaceSortMode::OpenedDesc | WorkspaceSortMode::OpenedAsc => {
                        item.last_opened_at.or(item.modified_at)
                    }
                    WorkspaceSortMode::CreatedDesc | WorkspaceSortMode::CreatedAsc => {
                        item.created_at.or(item.modified_at)
                    }
                    _ => item.modified_at.or(item.last_opened_at).or(item.created_at),
                };
                let (key, title) = date_bucket(ts, now_ms, locale);
                buckets
                    .entry(key)
                    .or_insert_with(|| (title, Vec::new()))
                    .1
                    .push(item);
            }
            buckets
                .into_iter()
                .map(|(key, (title, items))| WorkspaceSectionGroup { key, title, items })
                .collect()
        }
    }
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
}
