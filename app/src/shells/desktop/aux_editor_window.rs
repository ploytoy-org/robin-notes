//! 桌面端分离独立辅助编辑器原生窗口壳：
//! 无主/辅侧边栏，仅保留一体化自定义顶栏（文档标题 + 置顶图钉）、分屏标签编辑区与底部统计栏，
//! 与主工作台直接共享进程内同一份 `DocumentSession`，实现零延迟跨窗口实时同步。

use crate::{i18n::t, shells::desktop::editor_area::render_pane_node, state::AppState};
use nsh_components::{core::prelude::*, theme::theme as app_theme, ui};

pub fn aux_editor_window_view(app: AppState, aux_id: String) -> impl IntoElement {
    dynamic(move || {
        let locale = app.locale();
        let aux = app
            .aux_windows
            .with(|wins| wins.iter().find(|w| w.id == aux_id).cloned());
        let Some(aux) = aux else {
            return view().hidden().into_element();
        };

        let active_doc = app.active_document_for_window(&aux_id);
        let title_str = match &active_doc {
            Some(d) if d.is_dirty() => format!("{} ● — {}", d.title, app.app_title()),
            Some(d) => format!("{} — {}", d.title, app.app_title()),
            None => app.app_title().to_string(),
        };
        let is_pinned = aux.always_on_top;
        let aux_pin = aux_id.clone();

        let title_bar = ui::title_bar()
            .height(px(38.))
            .center(
                text(title_str)
                    .text_size(px(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate(),
            )
            .trailing(view().flex_row().items_center().gap_1().when(
                app.capabilities.supports_always_on_top,
                |v| {
                    v.child(
                        ui::button()
                            .size(ui::Size::Sm)
                            .variant(if is_pinned {
                                ui::ButtonVariant::Default
                            } else {
                                ui::ButtonVariant::Ghost
                            })
                            .on_press(move |_: &ui::PressEvent| {
                                app.toggle_window_always_on_top(&aux_pin);
                            })
                            .child("📌"),
                    )
                },
            ));

        let status_right = match &active_doc {
            Some(d) => {
                let st = d.stats();
                format!(
                    "{} · {} {}, {} {} · {} {}",
                    if d.is_dirty() {
                        t(locale, "● 未保存", "● Unsaved")
                    } else {
                        t(locale, "已保存", "Saved")
                    },
                    t(locale, "行", "Ln"),
                    st.cursor_line,
                    t(locale, "列", "Col"),
                    st.cursor_col,
                    st.chars,
                    t(locale, "个字符", "chars")
                )
            }
            None => t(locale, "就绪", "Ready").to_string(),
        };

        view()
            .flex_1()
            .flex_col()
            .bg(|| app_theme().background)
            .text_color(|| app_theme().foreground)
            .child(title_bar)
            .child(render_pane_node(
                app,
                aux_id.clone(),
                aux.pane_tree,
                aux.active_group_id,
                true,
            ))
            .child(
                view()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .px_3()
                    .py_1()
                    .bg(|| app_theme().sidebar)
                    .border_t_1()
                    .border_color(|| app_theme().border)
                    .child(
                        text(t(locale, "独立辅助编辑器窗口", "Detached Editor Window"))
                            .text_size(px(12.))
                            .text_color(|| app_theme().muted_foreground),
                    )
                    .child(
                        text(status_right)
                            .text_size(px(12.))
                            .text_color(|| app_theme().muted_foreground),
                    ),
            )
            .into_element()
    })
}
