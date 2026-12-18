use super::gear_search::optimize_view;
use crate::{
    app::AppState,
    components::{self, card, section},
    engine,
};
use gpui::{Context, div, prelude::*, px};
use jpcg_gear::{Choice, Slot, Source, Tier};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GearMenu {
    Choice(Slot),
    Enchant(Slot),
    Wucai,
}

pub fn render(app: &AppState, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = app.theme();
    let Some(catalog) = &app.catalog else {
        return AppState::page_body(vec![
            card(theme)
                .child("当前职业没有可用配装目录。")
                .into_any_element(),
        ]);
    };
    let Some(loadout) = app.loadout() else {
        return AppState::page_body(vec![
            card(theme).child("配装尚未初始化。").into_any_element(),
        ]);
    };
    let mut body = vec![
        div()
            .flex()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(
                components::button("gear-reset", "恢复默认", theme, false, false).on_click(
                    cx.listener(|this, _, _, cx| {
                        let profession = this.profession().to_string();
                        match engine::prepare_loadout(&profession, None) {
                            Ok(loadout) => {
                                this.session.loadouts.insert(profession, loadout);
                                this.recompose(cx);
                            }
                            Err(e) => this.status = e,
                        }
                    }),
                ),
            )
            .child(
                div()
                    .relative()
                    .child(
                        components::button(
                            "gear-wucai",
                            catalog
                                .wucai
                                .iter()
                                .find(|w| Some(&w.id) == loadout.wucai.as_ref())
                                .map_or("无五彩石", |w| w.name.as_str()),
                            theme,
                            false,
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.gear_menu = if this.gear_menu == Some(GearMenu::Wucai) {
                                None
                            } else {
                                Some(GearMenu::Wucai)
                            };
                            cx.notify();
                        })),
                    )
                    .when(app.gear_menu == Some(GearMenu::Wucai), |this| {
                        this.child(wucai_menu(app, cx))
                    }),
            )
            .child(
                components::button("gear-export", "导出", theme, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.export_gear(cx))),
            )
            .child(
                components::button("gear-import", "导入", theme, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.import_gear(cx))),
            )
            .child(div().flex_1())
            .child(div().text_xs().text_color(theme.muted).child(format!(
                "锁定 {} / {}",
                app.locked_slots.len(),
                Slot::ALL.len()
            )))
            .when(!app.locked_slots.is_empty(), |el| {
                el.child(
                    components::button("unlock", "全部解锁", theme, false, false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.locked_slots.clear();
                            cx.notify();
                        }),
                    ),
                )
            })
            .into_any_element(),
    ];
    body.push(
        div()
            .flex()
            .gap_3()
            .items_start()
            .children(
                [("防具", &Slot::ALL[..6]), ("武器与饰品", &Slot::ALL[6..])].map(
                    |(title, slots)| {
                        card(theme)
                            .p_3()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .child(section(title, "", theme))
                            .children(
                                slots
                                    .iter()
                                    .map(|&slot| slot_card(app, catalog, loadout, slot, cx)),
                            )
                    },
                ),
            )
            .child(
                div()
                    .w(px(286.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(optimize_view(app, cx))
                    .when_some(app.composition.as_ref(), |el, composition| {
                        let gear = &composition.composed;
                        let mut bonuses = std::collections::BTreeMap::new();
                        for bonus in &gear.active_bonuses {
                            bonuses
                                .entry((&bonus.set, bonus.tier))
                                .or_insert_with(Vec::new)
                                .push(bonus.threshold.to_string());
                        }
                        el.child(
                            card(theme)
                                .p_3()
                                .text_sm()
                                .child(section("套装效果", "", theme))
                                .when(gear.active_bonuses.is_empty(), |el| {
                                    el.child(div().text_color(theme.muted).child("未激活"))
                                })
                                .children(bonuses.into_iter().map(|((set, tier), thresholds)| {
                                    let definition = catalog.sets.iter().find(|s| &s.id == set);
                                    let bonus = definition
                                        .filter(|s| {
                                            s.kind == jpcg_gear::SetKind::Armor
                                                && thresholds.iter().any(|v| v == "2")
                                        })
                                        .and_then(|s| s.tiers.iter().find(|t| t.tier == tier))
                                        .map(|t| &t.bonus2);
                                    let label = definition.map_or_else(
                                        || set.clone(),
                                        |s| {
                                            format!(
                                                "{}{}",
                                                source_name(s.source),
                                                if s.kind == jpcg_gear::SetKind::Armor {
                                                    "防具"
                                                } else {
                                                    "饰品"
                                                }
                                            )
                                        },
                                    );
                                    div()
                                        .py_1()
                                        .child(div().flex().justify_between().child(label).child(
                                            div().text_color(theme.accent).child(format!(
                                                "{} · {} 件",
                                                tier_name(tier),
                                                thresholds.join("、")
                                            )),
                                        ))
                                        .when_some(bonus, |el, stats| {
                                            el.children(
                                                [
                                                    ("会心等级", stats.huixin),
                                                    ("破防等级", stats.pofang),
                                                ]
                                                .into_iter()
                                                .filter(|(_, v)| *v > 0)
                                                .map(|(name, v)| {
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.muted)
                                                        .child(format!("{name} +{v}"))
                                                }),
                                            )
                                        })
                                }))
                                .when(!gear.cooldowns.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(theme.warning)
                                            .child("套装调息尚未计入排轴"),
                                    )
                                }),
                        )
                    }),
            )
            .into_any_element(),
    );
    AppState::page_body(body)
}

fn slot_card(
    app: &AppState,
    catalog: &jpcg_gear::Catalog,
    loadout: &jpcg_gear::Loadout,
    slot: Slot,
    cx: &mut Context<AppState>,
) -> gpui::AnyElement {
    let theme = app.theme();
    let choice = loadout.choices.iter().find(|c| c.slot == slot);
    let source = choice.map_or(Source::Mingjian, |c| c.source);
    let tier = choice.map_or(Tier::Base, |c| c.tier);
    let variant = choice.map_or(0, |c| c.variant);
    let school = choice
        .and_then(|c| c.school.as_deref())
        .unwrap_or(&loadout.school);
    let current = catalog.templates.iter().find(|t| {
        t.school == school
            && t.choice.slot == slot
            && t.choice.source == source
            && t.choice.tier == tier
            && t.choice.variant == variant
    });
    let locked = app.locked_slots.contains(&slot);
    let enchant_id = loadout.enchants.get(&slot);
    let enchant = catalog
        .enchants
        .iter()
        .find(|e| e.slot == slot && Some(&e.id) == enchant_id);
    let info = current.map_or_else(
        || "未选择".into(),
        |t| {
            let mut text = format!(
                "{} · {} · {}",
                source_name(source),
                tier_name(tier),
                green_name(t.green)
            );
            if variant > 0 {
                text.push_str(&format!(" · 变体 {variant}"));
            }
            if school != loadout.school {
                text.push_str(" · 不计套装");
            }
            text
        },
    );
    div()
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .py_2()
        .border_t_1()
        .border_color(theme.border)
        .child(
            div()
                .w(px(52.))
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_1()
                .items_center()
                .child(
                    div()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(slot_name(slot)),
                )
                .child(
                    div()
                        .id(format!("gear-lock-{slot:?}"))
                        .px_1()
                        .py_1()
                        .rounded_md()
                        .cursor_pointer()
                        .text_xs()
                        .text_color(if locked { theme.gold } else { theme.muted })
                        .when(locked, |el| el.bg(theme.raised))
                        .hover(|s| s.bg(theme.accent_soft))
                        .child(crate::icons::icon(
                            if locked {
                                "M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7V10M12 14V17"
                            } else {
                                "M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7M12 14V17"
                            },
                            16.,
                            if locked { theme.gold } else { theme.muted },
                        ))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if !this.locked_slots.remove(&slot) {
                                this.locked_slots.insert(slot);
                            }
                            cx.notify();
                        })),
                ),
        )
        .child(
            div().flex_1().min_w_0().flex().flex_col().gap_1().children(
                [
                    (GearMenu::Choice(slot), info),
                    (
                        GearMenu::Enchant(slot),
                        enchant.map_or_else(|| "无附魔".into(), |e| e.name.clone()),
                    ),
                ]
                .into_iter()
                .map(|(menu, label)| {
                    let is_gear = matches!(menu, GearMenu::Choice(_));
                    let open = app.gear_menu == Some(menu);
                    div()
                        .relative()
                        .child(
                            div()
                                .id(format!("picker-{menu:?}"))
                                .flex()
                                .items_center()
                                .gap_1()
                                .h(px(29.))
                                .px_2()
                                .rounded_md()
                                .when(is_gear, |el| el.bg(theme.raised).text_sm())
                                .when(!is_gear, |el| el.text_xs().text_color(theme.muted))
                                .when(open, |el| el.bg(theme.accent_soft))
                                .cursor_pointer()
                                .hover(|s| s.bg(theme.accent_soft))
                                .child(div().flex_1().min_w_0().truncate().child(label))
                                .child(crate::icons::icon("M6 9L12 15L18 9", 14., theme.muted))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.gear_menu = if this.gear_menu == Some(menu) {
                                        None
                                    } else {
                                        Some(menu)
                                    };
                                    cx.notify();
                                })),
                        )
                        .when(open, |el| {
                            el.child(if is_gear {
                                choice_menu(app, slot, cx)
                            } else {
                                enchant_menu(app, slot, cx)
                            })
                        })
                }),
            ),
        )
        .into_any_element()
}

fn menu_shell(
    id: impl Into<gpui::ElementId>,
    app: &AppState,
    cx: &mut Context<AppState>,
    rows: Vec<gpui::AnyElement>,
) -> gpui::AnyElement {
    let theme = app.theme();
    gpui::deferred(
        gpui::anchored()
            .anchor(gpui::Anchor::BottomLeft)
            .snap_to_window_with_margin(gpui::px(8.))
            .child(
                div()
                    .w(gpui::px(360.))
                    .rounded_md()
                    .border_1()
                    .border_color(theme.border_strong)
                    .bg(theme.surface)
                    .p_1()
                    .shadow_lg()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.gear_menu = None;
                        cx.notify();
                    }))
                    .child(
                        div()
                            .id(id)
                            .max_h(gpui::px(280.))
                            .overflow_y_scroll()
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .children(rows),
                    ),
            ),
    )
    .priority(1)
    .into_any_element()
}

fn menu_row(
    id: impl Into<gpui::ElementId>,
    label: String,
    selected: bool,
    app: &AppState,
) -> gpui::Stateful<gpui::Div> {
    let theme = app.theme();
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded_sm()
        .cursor_pointer()
        .text_sm()
        .text_color(if selected { theme.accent } else { theme.text })
        .bg(if selected {
            theme.accent_soft
        } else {
            gpui::transparent_black().into()
        })
        .hover(|style| style.bg(theme.raised))
        .child(label)
}

fn available_choices(catalog: &jpcg_gear::Catalog, profession: &str, slot: Slot) -> Vec<Choice> {
    let mut options: Vec<Choice> = catalog
        .templates
        .iter()
        .filter(|template| {
            template.choice.slot == slot && (template.school == profession || template.cross_school)
        })
        .map(|template| {
            let mut choice = template.choice.clone();
            choice.school = (template.school != profession).then(|| template.school.clone());
            choice
        })
        .collect();
    options.sort();
    options.dedup();
    options
}

fn choice_menu(app: &AppState, slot: Slot, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let Some(catalog) = &app.catalog else {
        return div().into_any_element();
    };
    let current = app
        .loadout()
        .and_then(|loadout| loadout.choices.iter().find(|choice| choice.slot == slot))
        .cloned();
    let rows = available_choices(catalog, app.profession(), slot)
        .into_iter()
        .enumerate()
        .map(|(index, choice)| {
            let selected = current.as_ref() == Some(&choice);
            let label = format!(
                "{}{} · {} · {}",
                choice.school.as_ref().map_or("", |_| "不计套装 · "),
                source_name(choice.source),
                tier_name(choice.tier),
                if choice.variant > 0 {
                    format!("变体 {}", choice.variant)
                } else {
                    "标准".into()
                }
            );
            menu_row(
                format!("gear-choice-{slot:?}-{index}"),
                label,
                selected,
                app,
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                this.gear_menu = None;
                let profession = this.profession().to_string();
                if let Some(loadout) = this.session.loadouts.get_mut(&profession)
                    && let Some(current) = loadout
                        .choices
                        .iter_mut()
                        .find(|current| current.slot == slot)
                {
                    *current = choice.clone();
                }
                this.recompose(cx);
            }))
            .into_any_element()
        })
        .collect();
    menu_shell(format!("choice-menu-{slot:?}"), app, cx, rows)
}

fn enchant_menu(app: &AppState, slot: Slot, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let Some(catalog) = &app.catalog else {
        return div().into_any_element();
    };
    let current = app
        .loadout()
        .and_then(|loadout| loadout.enchants.get(&slot));
    let mut rows = vec![
        menu_row(
            format!("gear-enchant-{slot:?}-none"),
            "无附魔".into(),
            current.is_none(),
            app,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.gear_menu = None;
            let profession = this.profession().to_string();
            if let Some(loadout) = this.session.loadouts.get_mut(&profession) {
                loadout.enchants.remove(&slot);
            }
            this.recompose(cx);
        }))
        .into_any_element(),
    ];
    rows.extend(
        catalog
            .enchants
            .iter()
            .filter(|enchant| enchant.slot == slot)
            .map(|enchant| {
                let id = enchant.id.clone();
                menu_row(
                    format!("gear-enchant-{slot:?}-{id}"),
                    enchant.name.clone(),
                    current == Some(&enchant.id),
                    app,
                )
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.gear_menu = None;
                    let profession = this.profession().to_string();
                    if let Some(loadout) = this.session.loadouts.get_mut(&profession) {
                        loadout.enchants.insert(slot, id.clone());
                    }
                    this.recompose(cx);
                }))
                .into_any_element()
            }),
    );
    menu_shell(format!("enchant-menu-{slot:?}"), app, cx, rows)
}

fn wucai_menu(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let Some(catalog) = &app.catalog else {
        return div().into_any_element();
    };
    let current = app.loadout().and_then(|loadout| loadout.wucai.as_ref());
    let mut rows = vec![
        menu_row(
            "gear-wucai-none",
            "不使用五彩石".into(),
            current.is_none(),
            app,
        )
        .on_click(cx.listener(|this, _, _, cx| {
            this.gear_menu = None;
            let profession = this.profession().to_string();
            if let Some(loadout) = this.session.loadouts.get_mut(&profession) {
                loadout.wucai = None;
            }
            this.recompose(cx);
        }))
        .into_any_element(),
    ];
    rows.extend(catalog.wucai.iter().map(|wucai| {
        let id = wucai.id.clone();
        menu_row(
            format!("gear-wucai-{id}"),
            wucai.name.clone(),
            current == Some(&wucai.id),
            app,
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            this.gear_menu = None;
            let profession = this.profession().to_string();
            if let Some(loadout) = this.session.loadouts.get_mut(&profession) {
                loadout.wucai = Some(id.clone());
            }
            this.recompose(cx);
        }))
        .into_any_element()
    }));
    menu_shell("wucai-menu", app, cx, rows)
}

fn parse_stat_bounds(
    values: &std::collections::BTreeMap<&str, String>,
) -> Result<std::collections::BTreeMap<String, jpcg_gear::Bounds>, String> {
    let mut stats = std::collections::BTreeMap::new();
    for stat in ["huixin", "pofang", "jiasu"] {
        let parse = |suffix: &str| -> Result<Option<u32>, String> {
            let key = format!("{stat}_{suffix}");
            let text = values.get(key.as_str()).map_or("", String::as_str).trim();
            if text.is_empty() {
                Ok(None)
            } else {
                text.parse::<u32>()
                    .map(Some)
                    .map_err(|_| format!("{key} 必须是非负整数"))
            }
        };
        let bounds = jpcg_gear::Bounds {
            min: parse("min")?,
            max: parse("max")?,
        };
        if bounds
            .min
            .zip(bounds.max)
            .is_some_and(|(min, max)| min > max)
        {
            return Err(format!("{stat} 下限不能大于上限"));
        }
        if bounds.min.is_some() || bounds.max.is_some() {
            stats.insert(stat.to_string(), bounds);
        }
    }
    Ok(stats)
}

fn locked_choices(
    loadout: &jpcg_gear::Loadout,
    slots: &std::collections::BTreeSet<Slot>,
) -> Vec<Choice> {
    loadout
        .choices
        .iter()
        .filter(|choice| slots.contains(&choice.slot))
        .cloned()
        .collect()
}

impl AppState {
    fn export_gear(&mut self, cx: &mut Context<Self>) {
        if let Some(loadout) = self.loadout() {
            match engine::export_loadout(loadout) {
                Ok(text) => {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("loadout.toml")
                        .save_file()
                    {
                        self.status = std::fs::write(path, text)
                            .map_or_else(|e| e.to_string(), |_| "配装导出成功".into());
                    }
                }
                Err(e) => self.status = e,
            }
            cx.notify();
        }
    }
    fn import_gear(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("TOML", &["toml"])
            .pick_file()
        {
            let result = std::fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|text| engine::import_loadout(&text));
            match result {
                Ok(composition) => {
                    let loadout = composition.composed.loadout.clone();
                    let valid = self.catalog.as_ref().is_some_and(|catalog| {
                        loadout.school == self.profession()
                            && loadout.revision == catalog.version.revision
                            && loadout.value_set == catalog.version.value_set
                    });
                    if !valid {
                        self.status = "配装的职业、模板版本或数值集与当前目录不一致".into();
                        cx.notify();
                        return;
                    }
                    self.session
                        .loadouts
                        .insert(loadout.school.clone(), loadout);
                    self.composition = Some(composition);
                    self.schedule_calculation(cx);
                }
                Err(e) => self.status = e,
            }
            cx.notify();
        }
    }
    pub(super) fn start_optimize(&mut self, cx: &mut Context<Self>) {
        if self.composition.is_none()
            || self.optimize_progress.is_some()
            || self.session.actions.is_empty()
        {
            return;
        }
        let Some(loadout) = self.loadout().cloned() else {
            return;
        };
        let values = self
            .optimize_fields
            .iter()
            .map(|(key, field)| (*key, field.read(cx).text().to_string()))
            .collect::<std::collections::BTreeMap<_, _>>();
        let stats = match parse_stat_bounds(&values) {
            Ok(stats) => stats,
            Err(error) => {
                self.status = error;
                cx.notify();
                return;
            }
        };
        let mut constraints = jpcg_gear::Constraints {
            stats,
            locked: locked_choices(&loadout, &self.locked_slots),
            ..Default::default()
        };
        if self.arena4 {
            let set = self.catalog.as_ref().and_then(|catalog| {
                catalog
                    .sets
                    .iter()
                    .find(|set| {
                        set.source == Source::Mingjian && set.kind == jpcg_gear::SetKind::Armor
                    })
                    .map(|set| set.id.clone())
            });
            match set {
                Some(set) => {
                    constraints.required_sets.insert(set, 4);
                }
                None => {
                    self.status = "当前目录没有竞技场防具套装，请关闭四件套约束".into();
                    cx.notify();
                    return;
                }
            }
        }
        let config = self.session.config.clone();
        let metric = self.optimize_metric;
        let (compute, backend) = self.compute.backend(metric);
        let progress = std::sync::Arc::new(jpcg_gear::OptimizeProgress::new());
        let worker = progress.clone();
        let polling = progress.clone();
        let request = jpcg_gear::OptimizeRequest {
            loadout,
            config: engine::calculate_request(&config),
            objective: jpcg_gear::Objective::Timeline {
                request: engine::timeline_request(
                    &config,
                    &self.bundle,
                    &self.session.actions,
                    &self.session.miji,
                    &self.session.qixue,
                    jpcg_combo::DEFAULT_SAMPLES,
                ),
                metric,
            },
            constraints,
            max_combinations: 200_000,
            compute,
        };
        self.gear_menu = None;
        self.search_timing = Default::default();
        self.optimize_progress = Some(progress);
        self.optimize_result = None;
        self.status = "联合搜索运行中…".into();
        cx.notify();
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let active = this.update(cx, |this, cx| {
                    let current = this
                        .optimize_progress
                        .as_ref()
                        .is_some_and(|p| std::sync::Arc::ptr_eq(p, &polling));
                    if current {
                        this.search_timing
                            .sample(polling.visited.load(std::sync::atomic::Ordering::Relaxed));
                        cx.notify();
                    }
                    current
                });
                if !matches!(active, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.spawn(async move |this, cx| {
            let result = cx
                .background_spawn(async move {
                    std::panic::catch_unwind(|| engine::optimize(request, worker))
                        .unwrap_or_else(|_| Err("穷举任务异常退出".into()))
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let cancelled = this
                    .optimize_progress
                    .take()
                    .is_some_and(|p| p.cancel.load(std::sync::atomic::Ordering::Relaxed));
                match result {
                    Ok(mut result) => {
                        // 停止可能发生在工作线程返回后、主线程应用结果前。
                        if cancelled {
                            result.stop_reason = "cancelled".into();
                            result.complete = false;
                        }
                        let apply = result.complete
                            && result.stop_reason == "exhausted"
                            && result.best.is_some();
                        if apply && let Some(best) = &result.best {
                            this.session.loadouts.insert(
                                best.composed.loadout.school.clone(),
                                best.composed.loadout.clone(),
                            );
                        }
                        this.optimize_result = Some((metric, backend, result));
                        this.status.clear();
                        if apply {
                            this.recompose(cx);
                        }
                    }
                    Err(e) => this.status = format!("{backend} 穷举失败：{e}"),
                }
                cx.notify();
            });
        })
        .detach();
    }
}

pub fn slot_name(slot: Slot) -> &'static str {
    match slot {
        Slot::Tou => "帽子",
        Slot::Yi => "上衣",
        Slot::Yao => "腰带",
        Slot::Shou => "护手",
        Slot::Ku => "下装",
        Slot::Xie => "鞋子",
        Slot::Wuqi => "武器",
        Slot::Anqi => "暗器",
        Slot::Xianglian => "项链",
        Slot::Yaozhui => "腰坠",
        Slot::Jie1 => "戒指一",
        Slot::Jie2 => "戒指二",
    }
}
fn source_name(source: Source) -> &'static str {
    match source {
        Source::Mingjian => "名剑",
        Source::Weiwang => "威望",
        Source::Baowu => "宝物",
    }
}
fn tier_name(tier: Tier) -> &'static str {
    match tier {
        Tier::Base => "基础",
        Tier::Upgraded => "进阶",
    }
}
fn green_name(green: jpcg_gear::Green) -> &'static str {
    match green {
        jpcg_gear::Green::Pofang => "破防",
        jpcg_gear::Green::Huixin => "会心",
        jpcg_gear::Green::Jiasu => "加速",
        jpcg_gear::Green::Yujin => "御劲",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optimize_stat_bounds_support_all_three_damage_axes() {
        let values = std::collections::BTreeMap::from([
            ("huixin_min", "1000".into()),
            ("huixin_max", "2000".into()),
            ("pofang_min", "3000".into()),
            ("jiasu_max", "928".into()),
        ]);
        let stats = parse_stat_bounds(&values).ok();
        assert!(stats.as_ref().is_some_and(|s| s.len() == 3));
        assert_eq!(
            stats
                .as_ref()
                .and_then(|s| s.get("huixin"))
                .and_then(|b| b.min),
            Some(1000)
        );
        assert_eq!(
            stats
                .as_ref()
                .and_then(|s| s.get("pofang"))
                .and_then(|b| b.min),
            Some(3000)
        );
        assert_eq!(
            stats
                .as_ref()
                .and_then(|s| s.get("jiasu"))
                .and_then(|b| b.max),
            Some(928)
        );
        let invalid = std::collections::BTreeMap::from([
            ("huixin_min", "2000".into()),
            ("huixin_max", "1000".into()),
        ]);
        assert!(parse_stat_bounds(&invalid).is_err());
    }

    #[test]
    fn equipment_locks_keep_the_exact_selected_choices() {
        let choices = vec![
            Choice {
                slot: Slot::Tou,
                source: Source::Mingjian,
                tier: Tier::Base,
                variant: 0,
                school: None,
            },
            Choice {
                slot: Slot::Yi,
                source: Source::Weiwang,
                tier: Tier::Upgraded,
                variant: 1,
                school: Some("foreign".into()),
            },
        ];
        let loadout = jpcg_gear::Loadout {
            school: "mowen".into(),
            revision: "test".into(),
            value_set: "test".into(),
            base: Default::default(),
            attribute_rules: None,
            choices: choices.clone(),
            wucai: None,
            enchants: Default::default(),
        };
        let locked = locked_choices(&loadout, &std::collections::BTreeSet::from([Slot::Yi]));
        assert_eq!(locked, vec![choices[1].clone()]);
    }
}
