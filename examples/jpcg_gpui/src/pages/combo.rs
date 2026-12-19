use crate::{
    app::{AppState, action_name, event_name},
    components::{self, card, section},
    engine,
};
use gpui::{Bounds, Context, PathBuilder, canvas, div, point, prelude::*, px, quad, size};
use jpcg_api::{ComboFlagDTO, ComboStepDTO, TimelineActionDTO};

#[derive(Clone, Copy, PartialEq)]
pub enum Tab {
    Talents,
    Step,
    Presets,
}

pub fn render(
    app: &AppState,
    viewport: gpui::Size<gpui::Pixels>,
    cx: &mut Context<AppState>,
) -> impl IntoElement {
    let theme = app.theme();
    let height = (viewport.height - px(if app.dock_expanded { 274. } else { 208. })).max(px(470.));
    let action_height = px(76. + 37. * app.session.actions.len() as f32);
    let log_height = (height - action_height - px(12.)).clamp(height * 0.36, height * 0.60);
    let narrow = viewport.width < px(1260.);
    AppState::page_body(vec![
        div()
            .flex()
            .items_center()
            .gap_4()
            .text_sm()
            .text_color(theme.muted)
            .child(format!(
                "测量  {} → {} s",
                app.timeline.kill_start.unwrap_or_default(),
                app.timeline.kill_end.unwrap_or_default()
            ))
            .child(
                div()
                    .text_color(if app.timeline.skipped_actions > 0 {
                        theme.warning
                    } else {
                        theme.muted
                    })
                    .child(format!("跳过  {} 个动作", app.timeline.skipped_actions)),
            )
            .child(format!(
                "结束  {} · {}",
                app.form_name(&app.timeline.final_instrument),
                app.tune_name(&app.timeline.final_qifeng)
            ))
            .child(div().flex_1())
            .when(
                app.session.config.hostile.max_hp > 0 || app.session.config.hostile.target_hp > 0,
                |el| el.child(div().text_xs().child("50,000 路径 · seed 12345")),
            )
            .into_any_element(),
        div()
            .flex()
            .gap_4()
            .h(height)
            .flex_shrink_0()
            .child(
                card(theme)
                    .p_3()
                    .w(px(if narrow { 216. } else { 250. }))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .child(super::miji::pool(app, cx)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(action_list(app, narrow, cx))
                    .child(event_log(app, log_height)),
            )
            .child(
                div()
                    .w(px(if narrow { 270. } else { 300. }))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        card(theme)
                            .p_3()
                            .flex_1()
                            .min_h_0()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .child(
                                div().flex().gap_1().children(
                                    [
                                        (Tab::Talents, "奇穴"),
                                        (Tab::Step, "单步参数"),
                                        (Tab::Presets, "预设"),
                                    ]
                                    .map(|(tab, label)| {
                                        components::button(
                                            label,
                                            label,
                                            theme,
                                            app.combo_tab == tab,
                                            false,
                                        )
                                        .px_1()
                                        .flex_1()
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.combo_tab = tab;
                                                cx.notify();
                                            }),
                                        )
                                    }),
                                ),
                            )
                            .child(match app.combo_tab {
                                Tab::Talents => modifiers(app, cx),
                                Tab::Presets => presets(app, cx),
                                Tab::Step => step_fields(app, cx),
                            }),
                    )
                    .when(
                        app.timeline.kill_prob_curve.len() >= 2
                            && app.timeline.kill_prob_curve.iter().any(|(_, p)| *p > 0.),
                        |el| el.child(chart(app)),
                    ),
            )
            .into_any_element(),
    ])
}

fn action_list(app: &AppState, narrow: bool, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let theme = app.theme();
    card(theme)
        .p_3()
        .min_h_0()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .mb_2()
                .child(
                    div()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(format!("动作 · {}", app.session.actions.len())),
                )
                .child(
                    div()
                        .flex()
                        .gap_1()
                        .children(app.bundle.combat.form.iter().map(|form| {
                            let id = form.id.clone();
                            components::button(
                                format!("form-{id}"),
                                form.name.clone(),
                                theme,
                                false,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.session
                                        .actions
                                        .push(TimelineActionDTO::SwitchForm { form: id.clone() });
                                    this.schedule_calculation(cx);
                                },
                            ))
                        }))
                        .child(
                            components::button("add-start", "开始标记", theme, false, false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.session.actions.push(TimelineActionDTO::Flag {
                                        flag: "start".into(),
                                    });
                                    this.schedule_calculation(cx);
                                })),
                        )
                        .child(
                            components::button("add-end", "结束标记", theme, false, false)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.session
                                        .actions
                                        .push(TimelineActionDTO::Flag { flag: "end".into() });
                                    this.schedule_calculation(cx);
                                })),
                        ),
                ),
        )
        .child(
            div()
                .id("actions")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .when(app.session.actions.is_empty(), |el| {
                    el.child(
                        div()
                            .p_4()
                            .text_sm()
                            .text_color(theme.muted)
                            .child("从技能池添加动作"),
                    )
                })
                .children(
                    app.session
                        .actions
                        .iter()
                        .enumerate()
                        .map(|(index, action)| {
                            let step = app.timeline.steps.get(index).filter(|_| !app.busy);
                            let legal = step.is_none_or(|s| s.legal);
                            let selected = app.selected_step == Some(index);
                            div()
                                .id(format!("action-{index}"))
                                .px_2()
                                .py_1()
                                .mb_1()
                                .rounded_md()
                                .border_1()
                                .border_color(if selected {
                                    theme.accent
                                } else if legal {
                                    theme.border
                                } else {
                                    theme.danger
                                })
                                .bg(if selected {
                                    theme.accent_soft
                                } else {
                                    theme.raised
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.select_action(index, cx);
                                }))
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            div()
                                                .w(px(25.))
                                                .text_xs()
                                                .text_color(theme.faint)
                                                .child(format!("{:02}", index + 1)),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_sm()
                                                .child(action_name(app, action)),
                                        )
                                        .when_some(
                                            step.filter(|s| s.legal && s.gcd_secs > 0. && !narrow),
                                            |el, s| {
                                                el.child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(theme.faint)
                                                        .child(format!("GCD {:.2}s", s.gcd_secs)),
                                                )
                                            },
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .max_w(px(146.))
                                                .truncate()
                                                .text_color(if legal {
                                                    theme.muted
                                                } else {
                                                    theme.danger
                                                })
                                                .child(step.map_or("等待计算".into(), |s| {
                                                    if !s.legal {
                                                        s.skipped_reason.clone()
                                                    } else {
                                                        s.time.map_or("—".into(), |t| {
                                                            format!("{t:.2}s")
                                                        })
                                                    }
                                                })),
                                        )
                                        .child(
                                            action_button(format!("up-{index}"), "↑", theme)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    if index > 0 {
                                                        this.selected_step = moved_selection(
                                                            this.selected_step,
                                                            index,
                                                            index - 1,
                                                        );
                                                        engine::reorder(
                                                            &mut this.session.actions,
                                                            index,
                                                            index - 1,
                                                        );
                                                        this.schedule_calculation(cx);
                                                    }
                                                })),
                                        )
                                        .child(
                                            action_button(format!("down-{index}"), "↓", theme)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    if index + 1 < this.session.actions.len() {
                                                        this.selected_step = moved_selection(
                                                            this.selected_step,
                                                            index,
                                                            index + 1,
                                                        );
                                                        engine::reorder(
                                                            &mut this.session.actions,
                                                            index,
                                                            index + 1,
                                                        );
                                                        this.schedule_calculation(cx);
                                                    }
                                                })),
                                        )
                                        .child(
                                            action_button(format!("delete-{index}"), "×", theme)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    cx.stop_propagation();
                                                    if index < this.session.actions.len() {
                                                        this.session.actions.remove(index);
                                                        this.selected_step = None;
                                                        this.schedule_calculation(cx);
                                                    }
                                                })),
                                        ),
                                )
                        }),
                ),
        )
        .into_any_element()
}

fn step_fields(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let t = app.theme();
    let Some((i, action @ TimelineActionDTO::Cast { .. })) = app
        .selected_step
        .and_then(|i| app.session.actions.get(i).map(|a| (i, a)))
    else {
        return div()
            .text_sm()
            .text_color(t.muted)
            .child("选择一个施放动作")
            .into_any_element();
    };
    let inside = match action {
        TimelineActionDTO::Cast { overrides, .. } => {
            overrides.as_ref().and_then(|o| o.target_in_field)
        }
        _ => None,
    };
    div()
        .id("step-fields")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(div().mb_2().text_sm().text_color(t.accent).child(format!(
            "{:02} · {}",
            i + 1,
            action_name(app, action)
        )))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .mb_2()
                .text_xs()
                .child("目标位置")
                .children(
                    [("自动", None), ("圈内", Some(true)), ("圈外", Some(false))]
                        .into_iter()
                        .map(|(label, value)| {
                            div()
                                .id(format!("field-{label}"))
                                .rounded_sm()
                                .px_2()
                                .py_1()
                                .cursor_pointer()
                                .text_color(if inside == value { t.accent } else { t.muted })
                                .bg(if inside == value {
                                    t.accent_soft
                                } else {
                                    gpui::transparent_black().into()
                                })
                                .child(label)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if let Some(TimelineActionDTO::Cast { overrides, .. }) =
                                        this.session.actions.get_mut(i)
                                    {
                                        overrides
                                            .get_or_insert_with(Default::default)
                                            .target_in_field = value;
                                        this.schedule_calculation(cx);
                                    }
                                }))
                        }),
                ),
        )
        .child(
            div().grid().grid_cols(2).gap_2().children(
                OVERRIDE_SPECS
                    .iter()
                    .map(|(key, _)| app.override_fields[*key].clone()),
            ),
        )
        .into_any_element()
}

fn event_log(app: &AppState, height: gpui::Pixels) -> gpui::AnyElement {
    use jpcg_api::TimelineEventKindDTO::*;
    let t = app.theme();
    let row = || div().flex().items_center().gap_2().text_xs().py_1();
    let value = || div().w(px(74.)).text_right();
    card(t)
        .p_3()
        .h(height)
        .flex_shrink_0()
        .flex()
        .flex_col()
        .child(
            row()
                .text_color(t.muted)
                .child(div().w(px(54.)).child("时间"))
                .child(div().w(px(58.)).child("类型"))
                .child(div().flex_1().child("结算事件"))
                .child(value().child("伤害"))
                .child(value().child("累计")),
        )
        .child(
            div()
                .id("events")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .when(app.timeline.events.is_empty(), |el| {
                    el.child(
                        div()
                            .py_3()
                            .text_sm()
                            .text_color(t.muted)
                            .child("暂无结算事件"),
                    )
                })
                .children(app.timeline.events.iter().map(|event| {
                    let (kind, damage) = match &event.kind {
                        Cast { damage, .. } => ("施放".into(), Some(*damage)),
                        AdditionalHit { damage, .. } => ("附伤".into(), Some(*damage)),
                        ChannelTick { damage, index, .. } => {
                            (format!("引导 {index}"), Some(*damage))
                        }
                        DotTick {
                            damage,
                            index,
                            advanced,
                            ..
                        } => (
                            format!("{} {index}", if *advanced { "提前" } else { "DOT" }),
                            Some(*damage),
                        ),
                        FormSwitch { .. } | QifengSwitch { .. } => ("切换".into(), None),
                        BuffGain { stacks, .. } => (format!("{stacks} 层"), None),
                    };
                    row()
                        .border_t_1()
                        .border_color(t.border)
                        .child(
                            div()
                                .w(px(54.))
                                .text_color(t.muted)
                                .child(format!("{:.3}s", event.time)),
                        )
                        .child(div().w(px(58.)).text_color(t.accent).child(kind))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(event_name(app, &event.kind)),
                        )
                        .child(
                            value()
                                .text_color(t.gold)
                                .child(damage.map_or_else(|| "—".into(), |v| v.to_string())),
                        )
                        .child(value().child(format!("{:.0}", event.cumulative)))
                })),
        )
        .into_any_element()
}

fn moved_selection(selected: Option<usize>, a: usize, b: usize) -> Option<usize> {
    selected.map(|i| {
        if i == a {
            b
        } else if i == b {
            a
        } else {
            i
        }
    })
}

fn action_button(
    id: String,
    label: &'static str,
    theme: crate::theme::Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(23.))
        .h(px(23.))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .text_color(theme.muted)
        .hover(|s| s.text_color(theme.accent).bg(theme.accent_soft))
        .child(label)
}

fn modifiers(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .id("modifiers")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .children(
                    app.bundle
                        .combat
                        .qixue
                        .iter()
                        .filter(|q| !q.shelved)
                        .map(|item| {
                            modifier_row(
                                app,
                                cx,
                                &item.id,
                                &format!(
                                    "{} · {}{}",
                                    item.group_label,
                                    item.name,
                                    item.requires_qixue
                                        .as_ref()
                                        .and_then(|dep| app
                                            .bundle
                                            .combat
                                            .qixue
                                            .iter()
                                            .find(|q| q.id == *dep))
                                        .map_or_else(String::new, |d| format!(" · 需{}", d.name))
                                ),
                            )
                        }),
                ),
        )
        .into_any_element()
}
// 在副本上同时校验前置和混选上限，失败时保留原方案。
fn toggle_qixue(data: &jpcg_api::CombatDataDTO, selected: &mut Vec<String>, id: &str) {
    let mut values = selected.clone();
    if let Some(i) = values.iter().position(|v| v == id) {
        values.remove(i);
    } else {
        let Some(item) = data.qixue.iter().find(|q| q.id == *id) else {
            return;
        };
        for key in item
            .requires_qixue
            .as_deref()
            .into_iter()
            .chain(std::iter::once(id))
        {
            let Some(q) = data.qixue.iter().find(|q| q.id == *key) else {
                continue;
            };
            if q.slot < data.meta.mixed_slot_from {
                values.retain(|v| {
                    !data
                        .qixue
                        .iter()
                        .any(|old| old.slot == q.slot && old.id == *v)
                });
            } else if data
                .qixue
                .iter()
                .filter(|old| old.slot >= data.meta.mixed_slot_from && values.contains(&old.id))
                .count()
                >= data.meta.mixed_qixue_cap as usize
            {
                return;
            }
            values.push(key.to_owned());
        }
    }
    for q in &data.qixue {
        if q.requires_qixue
            .as_ref()
            .is_some_and(|dep| !values.contains(dep))
        {
            values.retain(|v| *v != q.id);
        }
    }
    *selected = values;
}
fn modifier_row(
    app: &AppState,
    cx: &mut Context<AppState>,
    id: &str,
    label: &str,
) -> gpui::AnyElement {
    let theme = app.theme();
    let active = app.session.qixue.iter().any(|v| v == id);
    let id = id.to_string();
    div()
        .id(format!("qixue-{id}"))
        .px_2()
        .py_1()
        .rounded_sm()
        .cursor_pointer()
        .text_xs()
        .text_color(if active { theme.accent } else { theme.muted })
        .bg(if active {
            theme.accent_soft
        } else {
            gpui::transparent_black().into()
        })
        .on_click(cx.listener(move |this, _, _, cx| {
            toggle_qixue(&this.bundle.combat, &mut this.session.qixue, &id);
            this.schedule_calculation(cx);
        }))
        .child(label.to_string())
        .into_any_element()
}
fn presets(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let theme = app.theme();
    div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .child(
            div()
                .flex()
                .items_end()
                .gap_2()
                .child(div().flex_1().min_w_0().child(app.preset_field.clone()))
                .child(
                    components::button("save-preset", "保存当前", theme, true, false)
                        .on_click(cx.listener(|this, _, _, cx| this.save_preset(cx))),
                ),
        )
        .child(
            div()
                .id("presets")
                .mt_2()
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .children(app.presets.iter().map(|name| {
                    let name = name.clone();
                    div()
                        .id(format!("preset-{name}"))
                        .flex()
                        .justify_between()
                        .py_2()
                        .text_sm()
                        .child(
                            div()
                                .id(format!("preset-load-{name}"))
                                .cursor_pointer()
                                .on_click(cx.listener({
                                    let name = name.clone();
                                    move |this, _, _, cx| this.load_preset(&name, cx)
                                }))
                                .child(name.clone()),
                        )
                        .child(
                            div()
                                .id(format!("preset-delete-{name}"))
                                .cursor_pointer()
                                .text_color(theme.danger)
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    let _ = jpcg_combo::host::delete_combo_preset(name.clone());
                                    this.presets = jpcg_combo::host::list_combo_presets();
                                    cx.notify();
                                }))
                                .child("删除"),
                        )
                })),
        )
        .into_any_element()
}
fn chart(app: &AppState) -> gpui::AnyElement {
    let theme = app.theme();
    let points = app.timeline.kill_prob_curve.clone();
    card(theme)
        .p_3()
        .h(px(152.))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .child(section(
            "累计击杀概率",
            "固定样本用于同配置比较，不等于真实概率最优",
            theme,
        ))
        .child(
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let left = bounds.left() + px(8.);
                    let top = bounds.top() + px(4.);
                    let width = bounds.size.width - px(16.);
                    let height = bounds.size.height - px(12.);
                    for row in 1..4 {
                        window.paint_quad(quad(
                            Bounds::new(
                                point(left, top + height * row as f32 / 4.),
                                size(width, px(1.)),
                            ),
                            px(0.),
                            theme.border,
                            px(0.),
                            gpui::transparent_black(),
                            Default::default(),
                        ));
                    }
                    if points.len() < 2 {
                        return;
                    }
                    let max = points.last().map_or(1, |p| p.0).max(1);
                    let mut builder = PathBuilder::stroke(px(2.));
                    for (i, (step, prob)) in points.iter().enumerate() {
                        let p = point(
                            left + width * *step as f32 / max as f32,
                            top + height * (1. - prob.clamp(0., 1.) as f32),
                        );
                        if i == 0 {
                            builder.move_to(p)
                        } else {
                            builder.line_to(p)
                        }
                    }
                    if let Ok(path) = builder.build() {
                        window.paint_path(path, theme.accent);
                    }
                },
            )
            .flex_1()
            .w_full(),
        )
        .into_any_element()
}
pub const OVERRIDE_SPECS: &[(&str, &str)] = &[
    ("base_damage_override", "基础伤害覆盖"),
    ("atk_xishu_override", "攻击系数覆盖"),
    ("jianshang_bili_override", "减伤比例覆盖"),
    ("wushihuajin_override", "无视化劲覆盖"),
    ("extra_atk_pct", "额外攻击 %"),
    ("gain_override", "增益覆盖"),
    ("extra_crit_pct", "额外会心 %"),
    ("extra_crit_dmg_pct", "额外会效 %"),
];

impl AppState {
    pub fn select_action(&mut self, index: usize, cx: &mut Context<Self>) {
        self.selected_step = Some(index);
        if matches!(
            self.session.actions.get(index),
            Some(TimelineActionDTO::Cast { .. })
        ) {
            self.combo_tab = Tab::Step;
        }
        let overrides = match self.session.actions.get(index) {
            Some(TimelineActionDTO::Cast { overrides, .. }) => {
                overrides.clone().unwrap_or_default()
            }
            _ => Default::default(),
        };
        for (key, _) in OVERRIDE_SPECS {
            let value = match *key {
                "base_damage_override" => overrides.base_damage_override,
                "atk_xishu_override" => overrides.atk_xishu_override,
                "jianshang_bili_override" => overrides.jianshang_bili_override,
                "wushihuajin_override" => overrides.wushihuajin_override,
                "extra_atk_pct" => overrides.extra_atk_pct,
                "gain_override" => overrides.gain_override,
                "extra_crit_pct" => overrides.extra_crit_pct,
                _ => overrides.extra_crit_dmg_pct,
            };
            self.override_fields[*key].update(cx, |field, cx| {
                field.set_text(value.map_or(String::new(), |v| v.to_string()), cx)
            });
        }
        cx.notify();
    }
    pub fn apply_override(
        &mut self,
        entity: gpui::Entity<crate::input::TextField>,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.selected_step else {
            return;
        };
        let Some((key, _)) = self
            .override_fields
            .iter()
            .find(|(_, value)| **value == entity)
        else {
            return;
        };
        let text = entity.read(cx).text();
        let value = if text.trim().is_empty() {
            None
        } else {
            text.parse::<f32>().ok()
        };
        let Some(TimelineActionDTO::Cast { overrides, .. }) = self.session.actions.get_mut(index)
        else {
            return;
        };
        let overrides = overrides.get_or_insert_with(Default::default);
        match key.as_str() {
            "base_damage_override" => overrides.base_damage_override = value,
            "atk_xishu_override" => overrides.atk_xishu_override = value,
            "jianshang_bili_override" => overrides.jianshang_bili_override = value,
            "wushihuajin_override" => overrides.wushihuajin_override = value,
            "extra_atk_pct" => overrides.extra_atk_pct = value,
            "gain_override" => overrides.gain_override = value,
            "extra_crit_pct" => overrides.extra_crit_pct = value,
            _ => overrides.extra_crit_dmg_pct = value,
        }
        self.schedule_calculation(cx);
    }
    fn save_preset(&mut self, cx: &mut Context<Self>) {
        let (steps, flags) = actions_to_preset(&self.bundle.skills, &self.session.actions);
        let name = self.preset_name.clone();
        match jpcg_combo::host::save_combo_preset_with_flags(name, steps, flags) {
            Ok(()) => {
                self.presets = jpcg_combo::host::list_combo_presets();
                self.status = "排轴预设已保存".into();
            }
            Err(e) => self.status = e,
        }
        cx.notify();
    }
    fn load_preset(&mut self, name: &str, cx: &mut Context<Self>) {
        match jpcg_combo::host::load_combo_preset(name.to_string()) {
            Ok(preset) => {
                self.selected_step = None;
                self.session.actions = preset_to_actions(preset.steps, preset.flags);
                self.preset_name = name.into();
                self.schedule_calculation(cx);
            }
            Err(e) => {
                self.status = e;
                cx.notify();
            }
        }
    }
}
pub fn actions_to_preset(
    skills: &[jpcg_api::SkillPoolItemDTO],
    actions: &[TimelineActionDTO],
) -> (Vec<ComboStepDTO>, Vec<ComboFlagDTO>) {
    let mut steps = Vec::new();
    let mut flags = Vec::new();
    for action in actions {
        match action {
            TimelineActionDTO::Cast {
                skill_id,
                sub_id,
                skill_name,
                overrides,
            } => {
                if let Some(skill) = skills.iter().find(|s| {
                    s.skill_id == *skill_id
                        && s.sub_id == *sub_id
                        && skill_name.as_ref().is_none_or(|n| n == &s.skill_name)
                }) {
                    steps.push(ComboStepDTO {
                        skill: skill.clone(),
                        overrides: overrides.clone(),
                    });
                }
            }
            TimelineActionDTO::Flag { flag } => flags.push(ComboFlagDTO {
                position: steps.len(),
                start: flag == "start",
            }),
            _ => {}
        }
    }
    (steps, flags)
}
pub fn preset_to_actions(
    steps: Vec<ComboStepDTO>,
    flags: Vec<ComboFlagDTO>,
) -> Vec<TimelineActionDTO> {
    let mut actions = Vec::new();
    for index in 0..=steps.len() {
        for flag in flags.iter().filter(|f| f.position == index) {
            actions.push(TimelineActionDTO::Flag {
                flag: if flag.start {
                    "start".into()
                } else {
                    "end".into()
                },
            });
        }
        if let Some(step) = steps.get(index) {
            actions.push(TimelineActionDTO::Cast {
                skill_id: step.skill.skill_id,
                sub_id: step.skill.sub_id,
                skill_name: Some(step.skill.skill_name.clone()),
                overrides: step.overrides.clone(),
            });
        }
    }
    actions
}

#[cfg(test)]
mod tests {
    #[test]
    fn switching_core_removes_dependents_and_full_mixed_slot_is_atomic() {
        let mut data = jpcg_api::CombatDataDTO::default();
        data.meta.mixed_slot_from = 7;
        data.meta.mixed_qixue_cap = 1;
        for (id, slot, dep) in [
            ("ruyue", 1, None),
            ("juexian", 1, None),
            ("jingzhi", 5, Some("ruyue")),
            ("qiushuang", 7, Some("juexian")),
            ("shixiang", 7, None),
        ] {
            data.qixue.push(jpcg_api::QixueDefDTO {
                id: id.into(),
                slot,
                requires_qixue: dep.map(str::to_owned),
                ..Default::default()
            });
        }
        let mut q = Vec::new();
        toggle_qixue(&data, &mut q, "jingzhi");
        assert_eq!(q, ["ruyue", "jingzhi"]);
        toggle_qixue(&data, &mut q, "shixiang");
        toggle_qixue(&data, &mut q, "qiushuang");
        assert_eq!(q, ["ruyue", "jingzhi", "shixiang"]);
        toggle_qixue(&data, &mut q, "shixiang");
        toggle_qixue(&data, &mut q, "qiushuang");
        assert_eq!(q, ["juexian", "qiushuang"]);
    }
    #[test]
    fn selected_cast_follows_adjacent_moves() {
        assert_eq!(super::moved_selection(Some(1), 1, 2), Some(2));
        assert_eq!(super::moved_selection(Some(2), 1, 2), Some(1));
        assert_eq!(super::moved_selection(None, 1, 2), None);
    }
    use super::*;
    use jpcg_api::SkillPoolItemDTO;

    #[test]
    fn preset_round_trip_preserves_cast_order_flags_and_overrides() {
        let first = SkillPoolItemDTO {
            skill_id: 10,
            skill_name: "宫".into(),
            ..Default::default()
        };
        let second = SkillPoolItemDTO {
            skill_id: 20,
            skill_name: "商".into(),
            ..Default::default()
        };
        let actions = vec![
            TimelineActionDTO::Flag {
                flag: "start".into(),
            },
            TimelineActionDTO::Cast {
                skill_id: 10,
                sub_id: 0,
                skill_name: Some("宫".into()),
                overrides: Some(jpcg_api::StepOverrideDTO {
                    target_in_field: Some(false),
                    extra_crit_pct: Some(3.0),
                    ..Default::default()
                }),
            },
            TimelineActionDTO::Flag { flag: "end".into() },
            TimelineActionDTO::Cast {
                skill_id: 20,
                sub_id: 0,
                skill_name: Some("商".into()),
                overrides: None,
            },
        ];
        let (steps, flags) = actions_to_preset(&[first, second], &actions);
        assert_eq!(steps.len(), 2);
        assert_eq!(
            flags.iter().map(|flag| flag.position).collect::<Vec<_>>(),
            [0, 1]
        );
        let restored = preset_to_actions(steps, flags);
        assert_eq!(restored.len(), 4);
        assert!(
            matches!(&restored[1], TimelineActionDTO::Cast { overrides: Some(value), .. } if value.target_in_field==Some(false) && value.extra_crit_pct == Some(3.0))
        );
    }
}
