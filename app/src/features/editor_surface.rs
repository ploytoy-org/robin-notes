//! 干净的 `EditorSurface` 纯文本占位边界组件：
//! 外部壳层仅依赖共享 `doc_id` 与响应式 `AppState`（内容、脏态 `●`、保存、预览/源码模式、标题大纲与行列统计），
//! 后续替换为正式全 Rust Markdown 富文本编辑器内核时无需改动外围工作台或移动端壳层。

use crate::{
    i18n::t,
    state::{AppState, EditorViewMode},
};
use nsh_components::{core::prelude::*, theme::theme as app_theme, ui};

/// 渲染 Markdown 预览内容块（占位级轻量只读排版）。
fn render_markdown_preview(content: &str) -> AnyElement {
    let mut col = view().flex_col().gap_2();
    let mut in_code_fence = false;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim_start();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence {
            col = col.child(
                view()
                    .px_3()
                    .py_1()
                    .rounded(px(6.))
                    .bg(|| app_theme().muted)
                    .child(text(raw_line.to_string()).text_size(px(13.))),
            );
            continue;
        }
        if trimmed.is_empty() {
            col = col.child(view().h(px(6.)));
            continue;
        }
        if let Some(h1) = trimmed.strip_prefix("# ") {
            col = col.child(
                text(h1.to_string())
                    .text_size(px(22.))
                    .font_weight(FontWeight::BOLD),
            );
        } else if let Some(h2) = trimmed.strip_prefix("## ") {
            col = col.child(
                text(h2.to_string())
                    .text_size(px(18.))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        } else if let Some(h3) = trimmed.strip_prefix("### ") {
            col = col.child(
                text(h3.to_string())
                    .text_size(px(15.))
                    .font_weight(FontWeight::SEMIBOLD),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- [x] ")
            .or_else(|| trimmed.strip_prefix("- [X] "))
        {
            col = col.child(
                text(format!("☑ {item}"))
                    .text_size(px(14.))
                    .text_color(|| app_theme().foreground),
            );
        } else if let Some(item) = trimmed.strip_prefix("- [ ] ") {
            col = col.child(
                text(format!("☐ {item}"))
                    .text_size(px(14.))
                    .text_color(|| app_theme().foreground),
            );
        } else if let Some(item) = trimmed.strip_prefix("- ") {
            col = col.child(
                text(format!("• {item}"))
                    .text_size(px(14.))
                    .text_color(|| app_theme().foreground),
            );
        } else {
            col = col.child(
                text(raw_line.to_string())
                    .text_size(px(14.))
                    .text_color(|| app_theme().foreground),
            );
        }
    }

    col.into_element()
}

/// 跨端共享文档编辑表面（桌面分屏组、分离辅助窗口与移动端推入编辑页复用）。
pub fn editor_surface(
    app: AppState,
    doc_id: String,
    show_inline_toolbar: bool,
) -> impl IntoElement {
    let save_error = signal(None::<String>);
    let error_id = doc_id.clone();
    let doc_toolbar = doc_id.clone();
    let doc_body = doc_id.clone();

    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.))
        .bg(|| app_theme().card)
        .when(show_inline_toolbar, |v| {
            v.child(dynamic(move || {
                let locale = app.locale();
                let Some(session) = app.documents.with(|docs| docs.get(&doc_toolbar).cloned())
                else {
                    return view().hidden().into_element();
                };
                let dirty = session.is_dirty();
                let mode = session.view_mode;
                let doc_toggle = doc_toolbar.clone();
                let doc_save = doc_toolbar.clone();

                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .overflow_hidden()
                    .border_b_1()
                    .border_color(|| app_theme().border)
                    .bg(|| app_theme().sidebar)
                    .child(
                        view()
                            .flex_1()
                            .flex_row()
                            .items_center()
                            .gap_2()
                            .min_w(px(0.))
                            .overflow_hidden()
                            .child(
                                text(session.rel_path)
                                    .text_size(px(12.))
                                    .text_color(|| app_theme().muted_foreground)
                                    .truncate(),
                            )
                            .child(
                                text(if dirty {
                                    t(locale, "● 未保存", "● Unsaved")
                                } else {
                                    t(locale, "已保存", "Saved")
                                })
                                .text_size(px(12.))
                                .text_color(move || {
                                    if dirty {
                                        app_theme().primary
                                    } else {
                                        app_theme().muted_foreground
                                    }
                                }),
                            ),
                    )
                    .child(
                        view()
                            .flex_row()
                            .items_center()
                            .flex_shrink_0()
                            .gap_1()
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(ui::ButtonVariant::Secondary)
                                    .on_press(move |_: &ui::PressEvent| {
                                        let next = match mode {
                                            EditorViewMode::Preview => EditorViewMode::Source,
                                            EditorViewMode::Source => EditorViewMode::Preview,
                                        };
                                        app.set_document_view_mode(&doc_toggle, next);
                                    })
                                    .child(match mode {
                                        EditorViewMode::Preview => {
                                            t(locale, "编辑源码", "Edit Source")
                                        }
                                        EditorViewMode::Source => t(locale, "预览模式", "Preview"),
                                    }),
                            )
                            .child(
                                ui::button()
                                    .size(ui::Size::Sm)
                                    .variant(if dirty {
                                        ui::ButtonVariant::Default
                                    } else {
                                        ui::ButtonVariant::Ghost
                                    })
                                    .on_press(move |_: &ui::PressEvent| {
                                        match app.save_document(&doc_save) {
                                            Ok(()) => {
                                                save_error.set(None);
                                                app.status_banner.set(Some(
                                                    t(locale, "已保存文档", "Document saved")
                                                        .to_string(),
                                                ));
                                            }
                                            Err(err) => save_error.set(Some(err)),
                                        }
                                    })
                                    .child(t(locale, "保存", "Save")),
                            ),
                    )
                    .into_element()
            }))
        })
        .child(dynamic(move || {
            save_error
                .get()
                .or_else(|| {
                    app.save_errors
                        .with(|errors| errors.get(&error_id).cloned())
                })
                .map(|msg| {
                    view()
                        .px_4()
                        .py_2()
                        .child(
                            text(msg)
                                .text_size(px(12.))
                                .text_color(|| app_theme().destructive),
                        )
                        .into_element()
                })
                .unwrap_or_else(|| view().hidden().into_element())
        }))
        .child({
            // 仅在文档存在性或预览/源码模式变化时切换主体，避免每次按键重建 textarea 丢失输入焦点。
            let doc_mode = doc_body.clone();
            let mode_sig = computed(move || {
                app.documents
                    .with(|docs| docs.get(&doc_mode).map(|d| d.view_mode))
            });
            dynamic(move || {
                let locale = app.locale();
                let Some(mode) = mode_sig.get() else {
                    return view()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .p_6()
                        .child(
                            text(t(
                                locale,
                                "文档已关闭或不存在",
                                "Document closed or unavailable",
                            ))
                            .text_size(px(13.))
                            .text_color(|| app_theme().muted_foreground),
                        )
                        .into_element();
                };

                match mode {
                    EditorViewMode::Preview => {
                        let doc_preview = doc_body.clone();
                        dynamic(move || {
                            let locale = app.locale();
                            let Some(session) =
                                app.documents.with(|docs| docs.get(&doc_preview).cloned())
                            else {
                                return view().hidden().into_element();
                            };
                            let stats = session.stats();
                            let doc_quick_edit = doc_preview.clone();
                            scroll()
                                .flex_1()
                                .child(
                                    view()
                                        .flex_col()
                                        .gap_4()
                                        .p_5()
                                        .child(render_markdown_preview(&session.content))
                                        .child(
                                            view()
                                                .pt_3()
                                                .border_t_1()
                                                .border_color(|| app_theme().border)
                                                .flex_row()
                                                .items_center()
                                                .justify_between()
                                                .child(
                                                    text(format!(
                                                        "{} {}, {} {} · {} {}",
                                                        t(locale, "行", "Ln"),
                                                        stats.cursor_line,
                                                        t(locale, "列", "Col"),
                                                        stats.cursor_col,
                                                        stats.chars,
                                                        t(locale, "个字符", "chars")
                                                    ))
                                                    .text_size(px(12.))
                                                    .text_color(|| app_theme().muted_foreground),
                                                )
                                                .child(
                                                    ui::button()
                                                        .size(ui::Size::Sm)
                                                        .variant(ui::ButtonVariant::Ghost)
                                                        .on_press(move |_: &ui::PressEvent| {
                                                            app.set_document_view_mode(
                                                                &doc_quick_edit,
                                                                EditorViewMode::Source,
                                                            );
                                                        })
                                                        .child(t(
                                                            locale,
                                                            "切换至源码编辑",
                                                            "Switch to Source",
                                                        )),
                                                ),
                                        ),
                                )
                                .into_element()
                        })
                        .into_element()
                    }
                    EditorViewMode::Source => {
                        let doc_val = doc_body.clone();
                        let doc_edit = doc_body.clone();
                        let doc_blur = doc_body.clone();
                        let doc_stats = doc_body.clone();
                        view()
                            .flex_1()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .child(
                                ui::textarea()
                                    .flex_1()
                                    .accessibility_label(t(
                                        locale,
                                        "Markdown 源码编辑器",
                                        "Markdown Source Editor",
                                    ))
                                    .value(move || {
                                        app.documents.with(|docs| {
                                            docs.get(&doc_val)
                                                .map(|d| SharedString::from(d.content.clone()))
                                        })
                                    })
                                    .placeholder(t(
                                        locale,
                                        "在此输入 Markdown 正文...",
                                        "Write Markdown content here...",
                                    ))
                                    .on_change(move |val: &String| {
                                        app.update_document_content(&doc_edit, val.clone());
                                        app.schedule_auto_save(&doc_edit);
                                    })
                                    .on_blur(move || app.save_on_blur(&doc_blur)),
                            )
                            .child(dynamic(move || {
                                let locale = app.locale();
                                let stats = app
                                    .documents
                                    .with(|docs| docs.get(&doc_stats).map(|d| d.stats()))
                                    .unwrap_or_default();
                                text(format!(
                                    "{} {} / {} · {} {}",
                                    t(locale, "当前定位行", "Line"),
                                    stats.cursor_line,
                                    stats.lines,
                                    stats.chars,
                                    t(locale, "个字符", "chars")
                                ))
                                .text_size(px(12.))
                                .text_color(|| app_theme().muted_foreground)
                                .into_element()
                            }))
                            .into_element()
                    }
                }
            })
        })
}
