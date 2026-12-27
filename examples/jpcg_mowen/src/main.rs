mod app;
mod bridge;
mod components;
mod dock;
mod engine;
mod icons;
mod input;
mod pages;
mod runtime;
mod skills;
mod talents;
mod theme;

use anyhow::Result;
use app::AppState;
use gpui::{App, Bounds, WindowBounds, WindowOptions, prelude::*, px, size};

const APP_NAME: &str = "莫问PVP计算器";
const CREDIT: &str = "powered by jpcg";

fn main() -> Result<()> {
    let workspace = engine::load_workspace().map_err(anyhow::Error::msg)?;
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
                    title: Some(format!("{APP_NAME} · {CREDIT}").into()),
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
                cx.new(|cx| AppState::new(workspace, window, cx))
            },
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
