//! 跨端共享图片/媒体资源只读预览组件（桌面标签页与移动端推入预览页复用）。

use crate::{
    i18n::t,
    state::{AppState, format_timestamp_full_datetime},
};
use nsh_components::{core::prelude::*, theme::theme as app_theme, ui};

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
}

/// 渲染图片或非文本资源预览视图。
pub fn media_viewer(app: AppState, doc_id: String) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let session = app.documents.with(|docs| docs.get(&doc_id).cloned());
        let Some(session) = session else {
            return view()
                .flex_1()
                .items_center()
                .justify_center()
                .p_6()
                .child(text(t(
                    locale,
                    "未找到媒体资源",
                    "Media resource not found",
                )))
                .into_element();
        };

        let entry = app.file_trees.with(|trees| {
            trees
                .get(&session.workspace_id)
                .and_then(|t| t.entries.get(&session.rel_path).cloned())
        });
        let size_text = entry
            .as_ref()
            .map(|e| format_bytes(e.size_bytes))
            .unwrap_or_else(|| "—".to_string());
        let modified_text =
            format_timestamp_full_datetime(entry.and_then(|e| e.modified_at), locale);

        let ws_id = session.workspace_id.clone();
        let rel_path = session.rel_path.clone();

        view()
            .flex_1()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_4()
            .p_6()
            .bg(|| app_theme().card)
            .child(
                view()
                    .w(px(280.))
                    .h(px(180.))
                    .rounded(px(16.))
                    .bg(|| app_theme().muted)
                    .border_1()
                    .border_color(|| app_theme().border)
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .child(text("🖼").text_size(px(36.)))
                    .child(
                        text(session.title.clone())
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD),
                    ),
            )
            .child(
                view()
                    .flex_col()
                    .items_center()
                    .gap_1()
                    .child(
                        text(session.rel_path.clone())
                            .text_size(px(12.))
                            .text_color(|| app_theme().muted_foreground),
                    )
                    .child(
                        text(format!(
                            "{}: {size_text} · {}: {modified_text}",
                            t(locale, "大小", "Size"),
                            t(locale, "修改时间", "Modified")
                        ))
                        .text_size(px(12.))
                        .text_color(|| app_theme().muted_foreground),
                    ),
            )
            .when(app.capabilities.is_desktop_os, |v| {
                v.child(
                    ui::button()
                        .size(ui::Size::Sm)
                        .variant(ui::ButtonVariant::Secondary)
                        .on_press(move |_: &ui::PressEvent| {
                            #[cfg(all(
                                not(target_arch = "wasm32"),
                                not(target_os = "ios"),
                                not(target_os = "android")
                            ))]
                            {
                                if let Some(ws) = app
                                    .workspaces
                                    .with(|list| list.iter().find(|w| w.id == ws_id).cloned())
                                {
                                    let full =
                                        std::path::PathBuf::from(&ws.native_path).join(&rel_path);
                                    if full.exists() {
                                        robin_notes_utils::shell::show_in_folder(
                                            full.to_string_lossy().into_owned(),
                                        );
                                        return;
                                    }
                                }
                            }
                            let _ = (&ws_id, &rel_path);
                            app.status_banner.set(Some(
                                t(
                                    locale,
                                    "当前为内存演示工作区，无可定位的本地文件",
                                    "In-memory demo workspace has no local file to reveal",
                                )
                                .to_string(),
                            ));
                        })
                        .child(t(locale, "在文件管理器中显示", "Reveal in File Manager")),
                )
            })
            .into_element()
    })
}
