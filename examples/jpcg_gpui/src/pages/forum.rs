use crate::{
    app::AppState,
    components::{self, card, section},
    engine,
};
use gpui::{Context, div, prelude::*, px};
pub fn render(app: &AppState, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = app.theme();
    AppState::page_body(vec![
        card(theme)
            .flex()
            .items_center()
            .justify_between()
            .child(section(
                "数据中心",
                "远程技能 / 战斗配置与本地数据文件",
                theme,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        components::button("forum-refresh", "刷新", theme, true, false)
                            .on_click(cx.listener(|this, _, _, cx| this.refresh_forum(cx))),
                    )
                    .child(
                        components::button("issues", "反馈问题", theme, false, false).on_click(
                            cx.listener(|_, _, _, _| {
                                let _ = open::that(engine::ISSUES_URL);
                            }),
                        ),
                    ),
            )
            .into_any_element(),
        div()
            .flex()
            .gap_2()
            .children(app.forum_categories.iter().map(|category| {
                let category = category.clone();
                components::button(
                    format!("category-{category}"),
                    category.clone(),
                    theme,
                    app.forum_category == category,
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.forum_category = category.clone();
                    this.load_forum_files(cx);
                }))
            }))
            .into_any_element(),
        div()
            .flex()
            .gap_4()
            .items_start()
            .child(
                card(theme)
                    .flex_1()
                    .h(px(570.))
                    .flex()
                    .flex_col()
                    .child(section("远程文件", app.forum_category.clone(), theme))
                    .child(
                        div()
                            .id("remote-files")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .children(app.forum_files.iter().map(|file| {
                                let name = file.name.clone();
                                div()
                                    .flex()
                                    .items_center()
                                    .py_3()
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(div().text_sm().child(name.clone()))
                                            .child(div().text_xs().text_color(theme.muted).child(
                                                format!("{} 字节 · {}", file.size, file.modified),
                                            )),
                                    )
                                    .child(
                                        components::button(
                                            format!("download-{name}"),
                                            "下载",
                                            theme,
                                            false,
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.download_forum(name.clone(), cx)
                                            }),
                                        ),
                                    )
                            })),
                    ),
            )
            .child(
                card(theme)
                    .flex_1()
                    .h(px(570.))
                    .flex()
                    .flex_col()
                    .child(section("本地下载", "删除前会显示确认", theme))
                    .child(
                        div()
                            .id("local-files")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .children(app.forum_local.iter().map(|name| {
                                let name = name.clone();
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .py_3()
                                    .border_b_1()
                                    .border_color(theme.border)
                                    .child(div().text_sm().child(name.clone()))
                                    .child(
                                        components::button(
                                            format!("local-{name}"),
                                            "删除",
                                            theme,
                                            false,
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.confirm_delete = Some((
                                                    this.forum_category.clone(),
                                                    name.clone(),
                                                ));
                                                cx.notify();
                                            }),
                                        ),
                                    )
                            })),
                    ),
            )
            .into_any_element(),
        if let Some((_, filename)) = &app.confirm_delete {
            card(theme)
                .border_color(theme.danger)
                .flex()
                .items_center()
                .justify_between()
                .child(format!("确认删除本地文件 {filename}？"))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            components::button("cancel-delete", "取消", theme, false, false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.confirm_delete = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            components::button("confirm-delete", "确认删除", theme, true, false)
                                .on_click(cx.listener(|this, _, _, cx| this.delete_forum(cx))),
                        ),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        },
    ])
}
impl AppState {
    pub fn refresh_forum(&mut self, cx: &mut Context<Self>) {
        self.status = "正在连接数据中心…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { engine::forum_categories() })
                .await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(values) => {
                    this.forum_categories = values;
                    if this.forum_category.is_empty() {
                        this.forum_category =
                            this.forum_categories.first().cloned().unwrap_or_default();
                    }
                    this.status = "分类已更新".into();
                    this.load_forum_files(cx);
                }
                Err(e) => {
                    this.status = e;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn load_forum_files(&mut self, cx: &mut Context<Self>) {
        let category = self.forum_category.clone();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let remote = engine::forum_files(&category)?;
                    let local = engine::forum_downloaded(&category)?;
                    Ok::<_, String>((remote, local))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                match result {
                    Ok((remote, local)) => {
                        this.forum_files = remote;
                        this.forum_local = local;
                        this.status = "文件列表已更新".into();
                    }
                    Err(e) => this.status = e,
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn download_forum(&mut self, name: String, cx: &mut Context<Self>) {
        let category = self.forum_category.clone();
        self.status = "正在下载…".into();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { engine::forum_download(&category, &name) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.status = result.unwrap_or_else(|e| e);
                this.load_forum_files(cx);
            });
        })
        .detach();
    }
    fn delete_forum(&mut self, cx: &mut Context<Self>) {
        if let Some((category, name)) = self.confirm_delete.take() {
            self.status = engine::forum_delete(&category, &name).unwrap_or_else(|e| e);
            self.load_forum_files(cx);
        }
    }
}
