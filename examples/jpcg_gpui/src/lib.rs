pub mod app;
pub mod bridge;
pub mod components;
pub mod dock;
pub mod engine;
pub mod icons;
pub mod input;
pub mod pages;
pub mod profile;
pub mod theme;

use anyhow::Result;
use app::AppState;
use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};
use profile::AppProfile;

pub const CREDIT: &str = "powered by jpcg";

/// 启动一个 JPCG GPUI 桌面壳。产品差异（职业 ID、窗口名、会话文件）由 profile 提供。
pub fn run(profile: AppProfile) -> Result<()> {
    let workspace = engine::load_workspace(profile).map_err(anyhow::Error::msg)?;
    gpui_platform::application().run(move |cx: &mut App| {
        // macOS 关闭最后一个窗口后默认仍保留进程。统一处理自绘按钮和系统关窗。
        cx.set_quit_mode(gpui::QuitMode::LastWindowClosed);
        // 关窗时视图可能已释放，搜索任务由应用级退出回调清理。
        cx.on_app_quit(|_| {
            engine::release_search();
            async {}
        })
        .detach();
        cx.bind_keys([
            gpui::KeyBinding::new("tab", input::NextField, None),
            gpui::KeyBinding::new("shift-tab", input::PreviousField, None),
        ]);
        let bounds = Bounds::centered(None, size(px(1500.0), px(940.0)), cx);
        cx.open_window(
            WindowOptions {
                // 保留原生窗口缩放能力，标题栏和窗口按钮全部由 GPUI 绘制。
                titlebar: Some(gpui::TitlebarOptions {
                    title: Some(format!("{} · {CREDIT}", profile.app_name).into()),
                    appears_transparent: true,
                    traffic_light_position: None,
                }),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(1120.0), px(720.0))),
                ..Default::default()
            },
            move |window, cx| {
                #[cfg(target_os = "macos")]
                window.set_native_titlebar_visibility(false);
                cx.new(|cx| AppState::new(workspace, profile, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
