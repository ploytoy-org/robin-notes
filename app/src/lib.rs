//! Robin Notes 的 NSH Rust UI 入口。

mod app;

use nsh_components::theme;
use nsh_core::prelude::*;

/// 向 NSH 注册应用根组件并安装启动外观同步。
#[native_module("robin-notes")]
fn native(registry: &mut Registry) {
    theme::install_launch_appearance(theme::LaunchAppearanceOptions::default());
    registry.register::<app::App>();
}

pub use app::App;
