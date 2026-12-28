use crate::{
    app::AppState,
    components::{self, card, section},
    engine,
};
use gpui::{Context, div, prelude::*, px};

#[derive(Default)]
pub struct ForumState {
    categories: Vec<String>,
    category: String,
    files: Vec<engine::ForumFileInfo>,
    local: Vec<String>,
    confirm_delete: Option<String>,
    generation: u64,
}

impl ForumState {
    // 分类刷新和文件加载共用一个序号，切回原分类也不能接收上一次的结果。
    fn invalidate(&mut self) -> u64 {
        self.generation = self.generation.wrapping_add(1);
        self.files.clear();
        self.local.clear();
        self.confirm_delete = None;
        self.generation
    }

    fn set_categories(&mut self, generation: u64, values: Vec<String>) -> bool {
        if self.generation != generation {
            return false;
        }
        self.categories = values
            .into_iter()
            .filter(|value| !value.is_empty())
            .collect();
        if !self.categories.contains(&self.category) {
            self.category = self.categories.first().cloned().unwrap_or_default();
        }
        true
    }

    fn request_delete(&mut self, generation: u64, name: &str) {
        if generation == self.generation && self.local.iter().any(|item| item == name) {
            self.confirm_delete = Some(name.to_owned());
        }
    }

    fn take_delete(&mut self, generation: u64, name: &str) -> Option<String> {
        if generation != self.generation || self.confirm_delete.as_deref() != Some(name) {
            return None;
        }
        self.confirm_delete.take()
    }

    fn download_category(&self, generation: u64, name: &str) -> Option<String> {
        (generation == self.generation && self.files.iter().any(|file| file.name == name))
            .then(|| self.category.clone())
    }

    fn apply_files(
        &mut self,
        generation: u64,
        result: Result<(Vec<engine::ForumFileInfo>, Vec<String>), String>,
    ) -> Option<String> {
        if generation != self.generation {
            return None;
        }
        Some(match result {
            Ok((files, local)) => {
                self.files = files;
                self.local = local;
                "文件列表已更新".into()
            }
            Err(error) => error,
        })
    }
}

pub fn render(app: &AppState, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = app.theme();
    let forum = &app.forum;
    let generation = forum.generation;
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
            .children(forum.categories.iter().map(|category| {
                let category = category.clone();
                components::button(
                    format!("category-{category}"),
                    category.clone(),
                    theme,
                    forum.category == category,
                    false,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.forum.category = category.clone();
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
                    .child(section("远程文件", forum.category.clone(), theme))
                    .child(
                        div()
                            .id("remote-files")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .children(forum.files.iter().map(|file| {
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
                                            format!("download-{generation}-{name}"),
                                            "下载",
                                            theme,
                                            false,
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.download_forum(generation, name.clone(), cx)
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
                            .children(forum.local.iter().map(|name| {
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
                                            format!("local-{generation}-{name}"),
                                            "删除",
                                            theme,
                                            false,
                                            false,
                                        )
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.forum.request_delete(generation, &name);
                                                cx.notify();
                                            }),
                                        ),
                                    )
                            })),
                    ),
            )
            .into_any_element(),
        if let Some(filename) = forum.confirm_delete.clone() {
            let cancel_name = filename.clone();
            card(theme)
                .border_color(theme.danger)
                .flex()
                .items_center()
                .justify_between()
                .child(format!("确认删除本地文件 {}/{filename}？", forum.category))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            components::button("cancel-delete", "取消", theme, false, false)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.forum.take_delete(generation, &cancel_name);
                                    cx.notify();
                                })),
                        )
                        .child(
                            components::button(
                                format!("confirm-delete-{generation}-{filename}"),
                                "确认删除",
                                theme,
                                true,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| this.delete_forum(generation, &filename, cx),
                            )),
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
        let generation = self.forum.invalidate();
        self.status = "正在连接数据中心…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { engine::forum_categories() })
                .await;
            let _ = this.update(cx, |this, cx| match result {
                Ok(values) => {
                    if this.forum.set_categories(generation, values) {
                        this.load_forum_files(cx);
                    }
                }
                Err(e) if this.forum.generation == generation => {
                    this.status = e;
                    cx.notify();
                }
                Err(_) => {}
            });
        })
        .detach();
    }

    fn load_forum_files(&mut self, cx: &mut Context<Self>) {
        let generation = self.forum.invalidate();
        let category = self.forum.category.clone();
        cx.notify();
        if category.is_empty() {
            self.status = "暂无可用分类".into();
            return;
        }
        self.status = "正在加载文件列表…".into();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    let remote = engine::forum_files(&category)?;
                    let local = engine::forum_downloaded(&category)?;
                    Ok::<_, String>((remote, local))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if let Some(status) = this.forum.apply_files(generation, result) {
                    this.status = status;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn download_forum(&mut self, generation: u64, name: String, cx: &mut Context<Self>) {
        let Some(category) = self.forum.download_category(generation, &name) else {
            return;
        };
        self.status = "正在下载…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move { engine::forum_download(&category, &name) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.forum.generation == generation {
                    this.update_forum_local(result, cx);
                }
            });
        })
        .detach();
    }

    fn delete_forum(&mut self, generation: u64, name: &str, cx: &mut Context<Self>) {
        if let Some(name) = self.forum.take_delete(generation, name) {
            let result = engine::forum_delete(&self.forum.category, &name);
            self.update_forum_local(result, cx);
        }
    }

    fn update_forum_local(&mut self, result: Result<String, String>, cx: &mut Context<Self>) {
        self.status = result.unwrap_or_else(|error| error);
        self.forum.confirm_delete = None;
        match engine::forum_downloaded(&self.forum.category) {
            Ok(files) => self.forum.local = files,
            Err(error) => {
                self.forum.local.clear();
                self.status = format!("{}，读取本地列表失败：{error}", self.status);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(name: &str) -> (Vec<engine::ForumFileInfo>, Vec<String>) {
        (
            vec![engine::ForumFileInfo {
                name: name.into(),
                ..Default::default()
            }],
            vec![name.into()],
        )
    }

    #[test]
    fn late_responses_cannot_replace_new_files_or_status_even_after_switching_back() {
        let mut forum = ForumState {
            category: "A".into(),
            ..Default::default()
        };
        let first = forum.invalidate();
        forum.category = "B".into();
        let second = forum.invalidate();
        forum.category = "A".into();
        let current = forum.invalidate();
        assert!(forum.apply_files(current, Ok(files("new.toml"))).is_some());
        assert!(forum.apply_files(first, Ok(files("old.toml"))).is_none());
        assert!(forum.apply_files(second, Err("超时".into())).is_none());
        assert_eq!(forum.files[0].name, "new.toml");
        assert_eq!(forum.local, ["new.toml"]);
    }

    #[test]
    fn switch_invalidates_actions_even_with_identical_filenames() {
        let mut forum = ForumState {
            category: "A".into(),
            ..Default::default()
        };
        let first = forum.invalidate();
        forum.apply_files(first, Ok(files("same.toml")));
        forum.request_delete(first, "same.toml");
        assert!(forum.confirm_delete.is_some());
        forum.category = "B".into();
        let second = forum.invalidate();
        assert!(forum.files.is_empty() && forum.local.is_empty() && forum.confirm_delete.is_none());
        forum.apply_files(second, Ok(files("same.toml")));
        assert_eq!(forum.download_category(first, "same.toml"), None);
        assert_eq!(
            forum.download_category(second, "same.toml").as_deref(),
            Some("B")
        );
        forum.request_delete(first, "same.toml");
        assert!(forum.confirm_delete.is_none());
        forum.request_delete(second, "same.toml");
        assert!(forum.take_delete(first, "same.toml").is_none());
        assert!(forum.take_delete(second, "other.toml").is_none());
        assert_eq!(
            forum.take_delete(second, "same.toml").as_deref(),
            Some("same.toml")
        );
        assert!(forum.take_delete(second, "same.toml").is_none());
    }

    #[test]
    fn repeated_refresh_ignores_stale_categories_and_clears_missing_selection() {
        let mut forum = ForumState::default();
        let first = forum.invalidate();
        let second = forum.invalidate();
        assert!(forum.set_categories(second, vec!["A".into()]));
        assert!(!forum.set_categories(first, vec!["old".into()]));
        assert_eq!(forum.category, "A");
        let third = forum.invalidate();
        assert!(forum.set_categories(third, vec!["B".into()]));
        assert_eq!(forum.category, "B");
        let fourth = forum.invalidate();
        assert!(forum.set_categories(fourth, vec![String::new()]));
        assert!(forum.category.is_empty());
    }
}
