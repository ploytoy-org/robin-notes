//! Robin Notes 跨平台根界面入口。

use crate::{
    features::adaptive_modal::adaptive_modal_host,
    platform::{PlatformCapabilities, ResolvedLayout},
    shells::{desktop as desktop_shell, mobile as mobile_shell},
    state::{AppState, MAIN_WINDOW_ID},
};
use nsh_components::{
    core::{
        desktop::{
            TitleBarControls, TitleBarOptions, TitleBarStyle, WindowAttributes, WindowKind,
            WindowLevel,
        },
        element::desktop,
        prelude::*,
    },
    ui,
};
#[cfg(not(target_arch = "wasm32"))]
use robin_notes_core::config::{app_path, system_locale};

#[cfg(not(target_arch = "wasm32"))]
fn init_host_environment() -> bool {
    system_locale::init_system_locale(locale().as_str());
    let data = data_dir();
    if let Some(dir) = data.clone() {
        let mut paths = app_path::resolve_default_paths(dir);
        if let Some(cache_dir) = nsh_core::cache_dir() {
            paths.cache_dir = cache_dir.to_string_lossy().into_owned();
        }
        app_path::init_paths(paths);
    }
    crate::state::workspace_state::core_bridge::init_if_available(data)
}

fn build_workbench_window_attrs(always_on_top: bool) -> WindowAttributes {
    let mut tb_opts = TitleBarOptions::default();
    tb_opts.style = TitleBarStyle::Hidden;
    tb_opts.controls = TitleBarControls::System;
    tb_opts.height = Some(px(38.));
    let mut attrs = WindowAttributes::default();
    attrs.title_bar = Some(tb_opts);
    attrs.level = Some(if always_on_top {
        WindowLevel::Floating
    } else {
        WindowLevel::Normal
    });
    attrs
}

fn render_shell_for_window(app: AppState, window_id: String) -> impl IntoElement {
    // 仅当实际布局变化时重建外壳，保留其他偏好更新期间的导航栈。
    let layout = computed(move || app.resolved_layout());
    dynamic(move || match layout.get() {
        ResolvedLayout::Desktop => {
            desktop_shell::desktop_workbench(app, window_id.clone()).into_element()
        }
        ResolvedLayout::Mobile => mobile_shell::mobile_shell(app, window_id.clone()).into_element(),
    })
}

/// 可注入测试状态的根渲染入口（同时用于生产 `App` 与跨端 `Headless` 自动化集成测试）。
pub fn render_app_root(app: AppState) -> impl IntoElement {
    provide_context(app);

    // macOS 自动同步屏幕顶部系统原生 NSMenu（按当前焦点窗口动态更新）。
    effect(move || {
        desktop_shell::menu_model::sync_native_application_menu(app);
    });

    if app.capabilities.supports_multi_window {
        // NSH 桌面 Window Model v2：主工作台窗口静态挂载在根部，避免新增副窗口或切换置顶时重建主窗口；
        // 副工作台窗口、分离辅助编辑窗与 AdaptiveModal 子窗口各自独立声明。
        let main_open = computed(move || {
            app.windows
                .with(|wins| wins.iter().any(|w| w.id == MAIN_WINDOW_ID))
        });

        view()
            .flex_1()
            .child(
                desktop::window()
                    .id(MAIN_WINDOW_ID)
                    .kind(WindowKind::Normal)
                    .title(move || app.window_title(MAIN_WINDOW_ID))
                    .attributes(move || {
                        let pinned = app.windows.with(|wins| {
                            wins.iter()
                                .find(|w| w.id == MAIN_WINDOW_ID)
                                .is_some_and(|w| w.always_on_top)
                        });
                        build_workbench_window_attrs(pinned)
                    })
                    .open(move || main_open.get())
                    .on_open_change(move |change| {
                        if !change.open {
                            app.close_workbench_window(MAIN_WINDOW_ID);
                        }
                    })
                    .content(move || {
                        ui::native_dialog_host(move || {
                            view()
                                .flex_1()
                                .child(render_shell_for_window(app, MAIN_WINDOW_ID.to_string()))
                                .child(ui::toaster())
                        })
                    }),
            )
            .child(dynamic(move || {
                let extra_ids: Vec<String> = app.windows.with(|wins| {
                    wins.iter()
                        .filter(|w| w.id != MAIN_WINDOW_ID)
                        .map(|w| w.id.clone())
                        .collect()
                });
                view()
                    .children(extra_ids.into_iter().map(move |win_id| {
                        let win_id_title = win_id.clone();
                        let win_id_attrs = win_id.clone();
                        let win_id_content = win_id.clone();
                        let win_id_close = win_id.clone();

                        desktop::window()
                            .id(win_id)
                            .kind(WindowKind::Normal)
                            .title(move || app.window_title(&win_id_title))
                            .default_size(Size::new(px(1100.), px(760.)))
                            .attributes(move || {
                                let pinned = app.windows.with(|wins| {
                                    wins.iter()
                                        .find(|w| w.id == win_id_attrs)
                                        .is_some_and(|w| w.always_on_top)
                                });
                                build_workbench_window_attrs(pinned)
                            })
                            .open(true)
                            .on_open_change(move |change| {
                                if !change.open {
                                    app.close_workbench_window(&win_id_close);
                                }
                            })
                            .content(move || {
                                let win_for_shell = win_id_content.clone();
                                ui::native_dialog_host(move || {
                                    view()
                                        .flex_1()
                                        .child(render_shell_for_window(app, win_for_shell.clone()))
                                })
                            })
                    }))
                    .into_element()
            }))
            .child(dynamic(move || {
                let aux_ids: Vec<String> = app
                    .aux_windows
                    .with(|wins| wins.iter().map(|w| w.id.clone()).collect());
                view()
                    .children(aux_ids.into_iter().map(move |aux_id| {
                        let aux_id_title = aux_id.clone();
                        let aux_id_attrs = aux_id.clone();
                        let aux_id_content = aux_id.clone();
                        let aux_id_close = aux_id.clone();

                        desktop::window()
                            .id(aux_id)
                            .kind(WindowKind::Normal)
                            .title(move || {
                                app.active_document_for_window(&aux_id_title)
                                    .map(|d| format!("{} — {}", d.title, app.app_title()))
                                    .unwrap_or_else(|| app.app_title().to_string())
                            })
                            .default_size(Size::new(px(820.), px(640.)))
                            .attributes(move || {
                                let pinned = app.aux_windows.with(|wins| {
                                    wins.iter()
                                        .find(|w| w.id == aux_id_attrs)
                                        .is_some_and(|w| w.always_on_top)
                                });
                                build_workbench_window_attrs(pinned)
                            })
                            .open(true)
                            .on_open_change(move |change| {
                                if !change.open {
                                    app.close_aux_window(&aux_id_close);
                                }
                            })
                            .content(move || {
                                let id_for_view = aux_id_content.clone();
                                ui::native_dialog_host(move || {
                                    view().flex_1().child(
                                        desktop_shell::aux_editor_window::aux_editor_window_view(
                                            app,
                                            id_for_view.clone(),
                                        ),
                                    )
                                })
                            })
                    }))
                    .into_element()
            }))
            .child(adaptive_modal_host(app))
            .into_element()
    } else {
        // 移动端（iPhone / iPad / Android）与 Web：单表面直接渲染，iPad 桌面模式自动挂载内置 Dialog 宿主
        view()
            .flex_1()
            .child(render_shell_for_window(app, MAIN_WINDOW_ID.to_string()))
            .child(adaptive_modal_host(app))
            .child(ui::toaster())
            .child(ui::native_toaster())
            .into_element()
    }
}

/// 应用根组件。
#[component]
pub fn App() -> impl IntoElement {
    #[cfg(all(debug_assertions, any(target_os = "ios", target_os = "android")))]
    log::info!("Robin Notes Rust UI 已启动");

    #[cfg(not(target_arch = "wasm32"))]
    let disk_ready = init_host_environment();
    #[cfg(target_arch = "wasm32")]
    let disk_ready = false;

    let dev = app_info().map_or(cfg!(debug_assertions), |info| info.development);
    let sys_lang = locale_settings().languages.first().as_str().to_string();
    let app = AppState::initialize(PlatformCapabilities::current(), sys_lang, dev, disk_ready);

    render_app_root(app)
}
