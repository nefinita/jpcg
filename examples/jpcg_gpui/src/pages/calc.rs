use crate::{
    app::{AppState, Field, PlayerField},
    components::{self, card},
};
use gpui::{Context, div, prelude::*, px};

pub fn render(app: &AppState, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = app.theme();
    AppState::page_body(vec![
        div()
            .flex()
            .gap_2()
            .child(
                components::button("save", "保存", theme, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.save_config(cx))),
            )
            .child(
                components::button("load", "加载", theme, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.load_config(cx))),
            )
            .child(
                components::button("import", "导入", theme, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.import_config(cx))),
            )
            .child(
                components::button("export", "导出", theme, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.export_config(cx))),
            )
            .child(
                components::button("reset", "清空", theme, false, false)
                    .on_click(cx.listener(|this, _, _, cx| this.reset_config(cx))),
            )
            .into_any_element(),
        div()
            .flex()
            // 左栏决定最小高度，右侧表格在同一行内独立滚动。
            .flex_grow(1.)
            .flex_shrink_0()
            .gap_4()
            .child(
                div()
                    .w(px(310.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .when(app.profile.manual_player.is_some(), |el| {
                        el.child(player_fields_card(app))
                    })
                    .child(fields_card(
                        "目标属性",
                        &Field::HOSTILE,
                        app,
                        app.profile
                            .has_manual_player()
                            .then_some("预设不自动填入；木桩约内防851/化劲3094。"),
                        cx,
                    ))
                    .when(app.profile.zhenyan_enabled, |el| {
                        el.child(super::zhenyan::card_view(app, cx))
                    }),
            )
            .child(div().relative().flex_1().min_w_0().child(results(app, cx)))
            .into_any_element(),
    ])
}

pub(super) fn card_heading(title: &'static str, app: &AppState) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .h(px(32.))
        .gap_2()
        .text_base()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(
            div()
                .w(px(3.))
                .h(px(15.))
                .rounded_full()
                .bg(app.theme().accent),
        )
        .child(title)
}

fn fields_card(
    title: &'static str,
    fields: &[Field],
    app: &AppState,
    note: Option<&'static str>,
    cx: &mut Context<AppState>,
) -> gpui::AnyElement {
    let theme = app.theme();
    card(theme)
        .flex()
        .flex_col()
        .flex_grow(1.)
        .gap_3()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(card_heading(title, app).flex_1())
                .children(
                    app.profile
                        .manual_targets
                        .iter()
                        .enumerate()
                        .map(|(index, preset)| {
                            components::button(
                                ("fill-target", index),
                                preset.label,
                                theme,
                                false,
                                false,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| this.apply_manual_target(index, cx),
                            ))
                        }),
                ),
        )
        .child(
            div()
                .grid()
                .flex_grow(1.)
                .grid_cols(2)
                .gap_3()
                .children(fields.iter().map(|field| app.field(*field))),
        )
        .when_some(note, |el, note| {
            el.child(div().text_xs().text_color(theme.muted).child(note))
        })
        .into_any_element()
}

fn player_fields_card(app: &AppState) -> gpui::AnyElement {
    let theme = app.theme();
    card(theme)
        .flex()
        .flex_col()
        .flex_grow(1.)
        .gap_3()
        .child(card_heading("面板属性", app))
        .child(
            div().grid().grid_cols(2).gap_3().children(
                PlayerField::ALL
                    .into_iter()
                    .map(|field| app.player_field(field)),
            ),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted)
                .child("攻击力直接填写最终面板值，不再经过主属性或配装换算。"),
        )
        .child(
            div()
                .text_xs()
                .text_color(theme.muted)
                .child("第一版按截图显示单次/每跳伤害；多段/持续、秘籍、奇穴与连招尚未接入。"),
        )
        .into_any_element()
}

use jpcg_api::SkillResultDTO;
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Original,
    Desc,
    Asc,
    Name,
}

struct Row<'a> {
    skill: &'a SkillResultDTO,
    tick: Option<usize>,
    q: u32,
    base: Option<u32>,
}

fn rows<'a>(
    skills: &'a [SkillResultDTO],
    baseline: &[SkillResultDTO],
    query: &str,
    sort: Sort,
) -> (usize, Vec<Row<'a>>) {
    let mut by_name = HashMap::<&str, VecDeque<_>>::new();
    for skill in baseline {
        by_name
            .entry(&skill.skill_name)
            .or_default()
            .push_back(skill);
    }
    let query = query.trim().to_lowercase();
    // 先按原始顺序匹配同名技能，再按整组期望排序，最后展开各跳。
    let mut groups: Vec<_> = skills
        .iter()
        .filter(|s| s.skill_name.to_lowercase().contains(&query))
        .map(|s| {
            let base = by_name
                .get_mut(s.skill_name.as_str())
                .and_then(VecDeque::pop_front);
            (s, base)
        })
        .collect();
    match sort {
        Sort::Original => {}
        Sort::Desc => groups.sort_by_key(|(s, _)| std::cmp::Reverse(s.q)),
        Sort::Asc => groups.sort_by_key(|(s, _)| s.q),
        Sort::Name => groups.sort_by(|a, b| a.0.skill_name.cmp(&b.0.skill_name)),
    }
    let mut result = Vec::new();
    for &(skill, base) in &groups {
        if skill.dot_jumps.is_empty() {
            result.push(Row {
                skill,
                tick: None,
                q: skill.q,
                base: base.map(|s| s.q),
            });
        } else {
            for (index, &q) in skill.dot_jumps.iter().enumerate() {
                result.push(Row {
                    skill,
                    tick: Some(index + 1),
                    q,
                    base: base.and_then(|s| s.dot_jumps.get(index)).copied(),
                });
            }
        }
    }
    (groups.len(), result)
}

fn delta(q: u32, base: u32) -> String {
    let diff = i64::from(q) - i64::from(base);
    if base == 0 {
        format!("{diff:+} / —")
    } else {
        format!("{diff:+} / {:+.1}%", diff as f64 * 100. / base as f64)
    }
}

fn results(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let t = app.theme();
    let compare = app.baseline.is_some();
    let baseline = app
        .baseline
        .as_ref()
        .map_or(&[][..], |(skills, _)| skills.as_slice());
    let (count, visible) = rows(
        &app.skills,
        baseline,
        app.skill_query.read(cx).text(),
        app.skill_sort,
    );
    let total = app.skills.iter().map(|s| u64::from(s.q)).sum::<u64>();
    let max = app.skills.iter().map(|s| s.q).max().unwrap_or_default();
    let len = app.skills.len();
    let denominator = len.max(1) as f64;
    let crit = app.skills.iter().filter(|s| s.h > s.n).count() as f64 * 100. / denominator;
    let cell = || div().w(px(68.)).flex_shrink_0().text_right();
    let name = || div().flex_1().min_w(px(148.));
    let share_cell = || div().w(px(90.)).flex_shrink_0().text_right();
    let diff_cell = || div().w(px(144.)).flex_shrink_0().text_right();
    let line = || {
        div()
            .flex()
            .items_center()
            .gap_1()
            .px_2()
            .py_2()
            .border_b_1()
            .border_color(t.border)
            .text_xs()
    };
    let header = line()
        .bg(t.raised)
        .text_color(t.muted)
        .child(name().child("技能"))
        .children(
            [
                "破防 Y",
                "基础攻击 B",
                "技能基础 I",
                "普通命中 N",
                "会心 H",
                "期望 Q",
            ]
            .map(|label| cell().child(label)),
        )
        .when(compare, |el| el.child(diff_cell().child("较基准 ΔQ")))
        .child(share_cell().child("技能池占比"));
    let body = div()
        .id("calc-results")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .on_scroll(|_, _, cx| cx.stop_propagation())
        .when(visible.is_empty(), |el| {
            el.child(
                div()
                    .p_6()
                    .text_center()
                    .text_sm()
                    .text_color(t.muted)
                    .child(if len == 0 {
                        "暂无计算结果"
                    } else {
                        "没有匹配的技能"
                    }),
            )
        })
        .children(visible.into_iter().map(
            |Row {
                 skill: s,
                 tick,
                 q,
                 base,
             }| {
                let fixed = s.has_critical_strike || s.zhenshishanghai > 0;
                let hit = |value: u32| {
                    if fixed {
                        "—".into()
                    } else {
                        value.to_string()
                    }
                };
                let share = q as f64 / total.max(1) as f64;
                let tag = |text: String| {
                    div()
                        .flex_shrink_0()
                        .rounded_sm()
                        .px_1()
                        .bg(t.accent_soft)
                        .text_color(t.accent)
                        .child(text)
                };
                line()
                    .when(tick.is_none() && q == max && max > 0, |el| {
                        el.bg(t.accent_soft)
                    })
                    .hover(|el| el.bg(t.raised))
                    .child(
                        name()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(div().min_w_0().truncate().child(s.skill_name.clone()))
                            .when(s.has_critical_strike, |el| el.child(tag("无质".into())))
                            .when(s.zhenshishanghai > 0, |el| el.child(tag("真实".into())))
                            .when_some(tick, |el, i| el.child(tag(format!("DOT{i}")))),
                    )
                    .children(
                        [s.y, s.b, s.i].map(|v| cell().text_color(t.muted).child(v.to_string())),
                    )
                    .child(cell().child(hit(s.n)))
                    .child(cell().text_color(t.gold).child(hit(s.h)))
                    .child(
                        cell()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(q.to_string()),
                    )
                    .when(compare, |el| {
                        el.child(
                            diff_cell()
                                .text_color(match base {
                                    Some(b) if q > b => t.success,
                                    Some(b) if q < b => t.danger,
                                    _ => t.muted,
                                })
                                .child(base.map_or_else(|| "—".into(), |b| delta(q, b))),
                        )
                    })
                    .child(
                        share_cell()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().child(components::progress(share as f32, t)))
                            .child(format!("{:.1}%", share * 100.)),
                    )
            },
        ));
    card(t)
        .flex()
        .flex_col()
        .gap_3()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(card_heading("计算结果", app).flex_1())
                .child(
                    div()
                        .text_xs()
                        .text_color(t.muted)
                        .child(format!("{count} / {len} 个技能")),
                )
                .child(
                    components::button(
                        "baseline",
                        if compare {
                            "更新基准"
                        } else {
                            "保存基准"
                        },
                        t,
                        compare,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.save_baseline(cx))),
                )
                .when(compare, |el| {
                    el.child(
                        components::button("restore", "恢复展示", t, false, false)
                            .on_click(cx.listener(|this, _, _, cx| this.restore_baseline(cx))),
                    )
                    .child(
                        components::button("clear-base", "清除基准", t, false, false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.baseline = None;
                                this.status = "已清除基准".into();
                                cx.notify();
                            }),
                        ),
                    )
                }),
        )
        .child(
            div()
                .flex()
                .items_end()
                .gap_2()
                .flex_wrap()
                .child(
                    div()
                        .flex_1()
                        .min_w(px(112.))
                        .child(app.skill_query.clone()),
                )
                .children(
                    [
                        (Sort::Original, "原序"),
                        (Sort::Desc, "期望 ↓"),
                        (Sort::Asc, "期望 ↑"),
                        (Sort::Name, "名称"),
                    ]
                    .into_iter()
                    .map(|(sort, label)| {
                        components::button(label, label, t, app.skill_sort == sort, false).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.skill_sort = sort;
                                cx.notify();
                            }),
                        )
                    }),
                )
                .child(
                    components::button("reset-filter", "重置", t, false, false).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.skill_query
                                .update(cx, |field, cx| field.set_text("", cx));
                            this.skill_sort = Sort::Original;
                            cx.notify();
                        }),
                    ),
                ),
        )
        .child(
            div()
                .id("result-columns")
                .flex_1()
                .min_h_0()
                .overflow_x_scroll()
                .child(
                    div()
                        .min_w(px(if compare { 846. } else { 698. }))
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(header)
                        .child(body),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_sm()
                .text_color(t.muted)
                .child(format!("最大期望  {max}"))
                .child(format!(
                    "平均期望  {:.0}",
                    (total as f64 / denominator).round()
                ))
                .child(format!("会心占比  {crit:.0}%")),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill(name: &str, q: u32, ticks: &[u32]) -> SkillResultDTO {
        SkillResultDTO {
            skill_name: name.into(),
            y: 0,
            b: 0,
            i: 0,
            n: 0,
            h: 0,
            q,
            dot_jumps: ticks.to_vec(),
            has_critical_strike: false,
            zhenshishanghai: 0,
            lost_hp_zhenshishanghai: 0.,
        }
    }

    #[test]
    fn sorting_keeps_duplicate_baselines_and_ticks_together() {
        let skills = [
            skill("曲A", 8, &[]),
            skill("曲B", 20, &[]),
            skill("曲A", 10, &[1, 9]),
        ];
        let base = [skill("曲A", 6, &[]), skill("曲A", 3, &[3])];
        let (count, visible) = rows(&skills, &base, " a ", Sort::Desc);
        assert_eq!(count, 2);
        assert_eq!(
            visible
                .iter()
                .map(|row| (row.tick, row.q, row.base))
                .collect::<Vec<_>>(),
            [
                (Some(1), 1, Some(3)),
                (Some(2), 9, None),
                (None, 8, Some(6))
            ]
        );
        assert_eq!(rows(&skills, &base, "曲", Sort::Asc).1[0].q, 8);
        assert!(rows(&skills, &base, "空", Sort::Original).1.is_empty());
    }

    #[test]
    fn differences_are_signed_and_skip_zero_denominators() {
        assert_eq!(delta(1, 0), "+1 / —");
        assert_eq!(delta(9, 10), "-1 / -10.0%");
    }
}
