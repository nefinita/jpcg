use crate::{
    app::AppState,
    components::{self, card, section},
};
use gpui::{Context, Image, ImageFormat, div, img, prelude::*, px};
use std::sync::{Arc, LazyLock};

static STUDIO_LOGO: LazyLock<Arc<Image>> = LazyLock::new(|| {
    Arc::new(Image::from_bytes(
        ImageFormat::Png,
        include_bytes!("../../assets/nefinita.png").to_vec(),
    ))
});

pub fn render(app: &AppState, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = app.theme();
    let brand = crate::theme::Palette::dark();
    AppState::page_body(vec![
        card(theme)
            .child(section("外观与更新通道", "设置会随 GPUI 会话保存", theme))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_sm().mr_2().child("主题"))
                    .children(
                        [
                            ("theme-auto", "跟随系统", None),
                            ("theme-light", "浅色", Some(false)),
                            ("theme-dark", "深色", Some(true)),
                        ]
                        .into_iter()
                        .map(|(id, label, mode)| {
                            components::button(id, label, theme, app.session.dark == mode, false)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.select_theme(mode, window, cx)
                                }))
                        }),
                    )
                    .child(div().flex_1())
                    .child(
                        components::button(
                            "settings-channel",
                            if app.session.beta {
                                "当前：Beta 通道"
                            } else {
                                "当前：稳定通道"
                            },
                            theme,
                            false,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.session.beta = !this.session.beta;
                            cx.notify();
                        })),
                    ),
            )
            .into_any_element(),
        card(theme)
            .child(section(
                "应用与数据更新",
                "检查只读取服务器；执行更新必须由你明确点击",
                theme,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        components::button("check-update", "检查更新", theme, true, false)
                            .on_click(cx.listener(|this, _, _, cx| this.check_update(cx))),
                    )
                    .child(
                        components::button(
                            "data-update",
                            "下载数据更新",
                            theme,
                            false,
                            !app.update_result
                                .as_ref()
                                .is_some_and(|r| r.has_data_update),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.update_data(cx))),
                    )
                    .child(
                        components::button(
                            "app-update",
                            "更新应用并重启",
                            theme,
                            false,
                            !app.update_result.as_ref().is_some_and(|r| r.has_app_update),
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.update_app(cx))),
                    ),
            )
            .child(div().mt_4().text_sm().text_color(theme.muted).child(
                if !app.update_progress.is_empty() {
                    app.update_progress.clone()
                } else if let Some(result) = &app.update_result {
                    format!(
                        "应用 {} → {} · 数据 {} → {}",
                        result.current_app_version.as_deref().unwrap_or("—"),
                        result.latest_app_version.as_deref().unwrap_or("—"),
                        result.current_data_version.as_deref().unwrap_or("—"),
                        result.latest_data_version.as_deref().unwrap_or("—")
                    )
                } else {
                    "尚未检查更新".into()
                },
            ))
            .into_any_element(),
        div()
            .flex()
            .items_center()
            .justify_between()
            .rounded_lg()
            .px_4()
            .py_3()
            .bg(brand.surface)
            .child(img(Arc::clone(&STUDIO_LOGO)).w(px(240.)).h(px(50.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap_1()
                    .text_sm()
                    .text_color(brand.text)
                    .child(include_str!("../../../../packaging/gpui/COPYRIGHT").trim())
                    .child(
                        div()
                            .text_xs()
                            .text_color(brand.muted)
                            .child(format!("v{} · GPL-3.0", env!("CARGO_PKG_VERSION"))),
                    ),
            )
            .into_any_element(),
    ])
}
struct Events(std::sync::mpsc::Sender<jpcg_update::UpdateProgressEvent>);
impl jpcg_core::host::update::HostEvents for Events {
    fn on_progress(&self, event: &jpcg_update::UpdateProgressEvent) {
        let _ = self.0.send(event.clone());
    }
    fn request_exit(&self) {
        std::process::exit(0);
    }
    fn updater_path(&self) -> Option<std::path::PathBuf> {
        std::env::var_os("JPCG_UPDATER_PATH").map(Into::into)
    }
}
impl AppState {
    fn check_update(&mut self, cx: &mut Context<Self>) {
        let beta = self.session.beta;
        self.status = "正在检查更新…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    jpcg_core::host::update::check_update(
                        beta,
                        false,
                        Some(env!("CARGO_PKG_VERSION")),
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok(result) => {
                        this.status = "更新检查完成".into();
                        this.update_result = Some(result);
                    }
                    Err(e) => this.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn update_data(&mut self, cx: &mut Context<Self>) {
        let Some(result) = self.update_result.clone() else {
            return;
        };
        let beta = self.session.beta;
        self.run_update(cx, move |events| {
            jpcg_core::host::update::perform_update(
                &events,
                beta,
                result.has_data_update,
                result.latest_data_version,
                result.data_files_to_update,
            )
        });
    }
    fn update_app(&mut self, cx: &mut Context<Self>) {
        let beta = self.session.beta;
        self.run_update(cx, move |events| {
            jpcg_core::host::update::perform_app_update(
                &events,
                beta,
                Some(env!("CARGO_PKG_VERSION")),
            )
        });
    }
    fn run_update(
        &mut self,
        cx: &mut Context<Self>,
        operation: impl FnOnce(Events) -> Result<String, String> + Send + 'static,
    ) {
        let (tx, rx) = std::sync::mpsc::channel::<jpcg_update::UpdateProgressEvent>();
        self.update_progress = "更新已开始，请勿关闭应用…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let progress = cx.background_spawn(async move {
                let mut events = Vec::new();
                while let Ok(event) = rx.recv() {
                    let done = event.stage == "done";
                    events.push(event);
                    if done {
                        break;
                    }
                }
                events
            });
            let result = cx
                .background_spawn(async move { operation(Events(tx)) })
                .await;
            let events = progress.await;
            let _ = this.update(cx, |this, cx| {
                this.update_progress = events.last().map_or_else(
                    || result.clone().unwrap_or_else(|e| e.clone()),
                    |e| format!("{} · {:.0}%", e.message, e.progress * 100.),
                );
                if let Err(e) = result {
                    this.status = e;
                }
                cx.notify();
            });
        })
        .detach();
    }
}
