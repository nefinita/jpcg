use crate::{app::AppState, components::button};
use gpui::{Context, div, prelude::*, px};
use jpcg_api::{CombatBundleDTO, TimelineActionDTO};

fn ids(bundle: &CombatBundleDTO, index: usize) -> &[String] {
    let Some(skill) = bundle.skills.get(index) else {
        return &[];
    };
    bundle
        .combat
        .skill_combat
        .iter()
        .find(|sc| (sc.skill_id, sc.sub_id) == (skill.skill_id, skill.sub_id))
        .map_or(&[], |sc| sc.miji_ids.as_slice())
}

fn count(group: &[String], selected: &[String]) -> usize {
    group.iter().filter(|id| selected.contains(id)).count()
}

fn toggle(group: &[String], selected: &mut Vec<String>, id: &String, cap: usize) -> bool {
    if !group.contains(id) {
        return false;
    }
    if selected.contains(id) {
        selected.retain(|v| v != id);
    } else if count(group, selected) < cap {
        selected.push(id.clone());
    } else {
        return false;
    }
    true
}

pub fn pool(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let t = app.theme();
    let bundle = &app.bundle;
    let cap = usize::from(bundle.combat.meta.miji_per_skill_cap);
    let selected = &app.session.miji;
    let panel = div().flex_1().min_h_0().flex().flex_col().gap_2();
    let list = div().flex_1().min_h_0();
    if let Some(index) = app.miji_skill
        && let Some(skill) = bundle.skills.get(index)
    {
        let group = ids(bundle, index);
        let used = count(group, selected);
        let shared = bundle
            .skills
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != index && ids(bundle, *i) == group)
            .map(|(_, s)| s.skill_name.as_str())
            .collect::<Vec<_>>();
        return panel
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        button("pool-back", "‹ 技能池", t, false, false).on_click(cx.listener(
                            |this, _, _, cx| {
                                this.miji_skill = None;
                                cx.notify();
                            },
                        )),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(t.accent)
                            .child(format!("秘籍  {used}/{cap}")),
                    ),
            )
            .child(
                div()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(skill.skill_name.clone()),
            )
            .when(!shared.is_empty(), |el| {
                el.child(
                    div()
                        .text_xs()
                        .text_color(t.muted)
                        .child(format!("与{}共用", shared.join("、"))),
                )
            })
            .child(
                list.id(format!("books-{index}"))
                    .overflow_y_scroll()
                    .on_scroll(|_, _, cx| cx.stop_propagation())
                    .children(
                        group
                            .iter()
                            .filter_map(|id| bundle.combat.miji.iter().find(|m| &m.id == id))
                            .map(|book| {
                                let id = book.id.clone();
                                let active = selected.contains(&id);
                                let enabled = active || used < cap;
                                div()
                                    .id(format!("book-{id}"))
                                    .rounded_md()
                                    .mb_1()
                                    .p_2()
                                    .bg(if active { t.accent_soft } else { t.raised })
                                    .text_color(if active {
                                        t.accent
                                    } else if enabled {
                                        t.text
                                    } else {
                                        t.faint
                                    })
                                    .when(enabled, |el| {
                                        el.cursor_pointer().hover(|s| s.bg(t.inset)).on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                if toggle(
                                                    ids(&this.bundle, index),
                                                    &mut this.session.miji,
                                                    &id,
                                                    cap,
                                                ) {
                                                    this.schedule_calculation(cx);
                                                }
                                            }),
                                        )
                                    })
                                    .child(div().text_sm().child(format!(
                                        "{} {}",
                                        if active { "✓" } else { "+" },
                                        book.name
                                    )))
                                    .child(
                                        div()
                                            .text_xs()
                                            .mt_1()
                                            .text_color(t.muted)
                                            .child(book.effects.join(" · ")),
                                    )
                            }),
                    ),
            )
            .into_any_element();
    }
    panel
        .child(
            div()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child("技能池"),
        )
        .child(
            list.id("pool")
                .overflow_y_scroll()
                .on_scroll(|_, _, cx| cx.stop_propagation())
                .children(
                    bundle
                        .skills
                        .iter()
                        .enumerate()
                        .filter(|(_, skill)| {
                            let key = (skill.skill_id, skill.sub_id);
                            !bundle.combat.passive_skills.contains(&key)
                                && !bundle.combat.skill_combat.iter().any(|sc| {
                                    (sc.skill_id, sc.sub_id) == key
                                        && sc
                                            .jihuoqixue_id
                                            .as_ref()
                                            .is_some_and(|gate| !app.session.qixue.contains(gate))
                                })
                        })
                        .map(|(index, skill)| {
                            let group = ids(bundle, index);
                            let used = count(group, selected);
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .border_b_1()
                                .border_color(t.border)
                                .child(
                                    div()
                                        .id(format!("pool-{index}"))
                                        .flex_1()
                                        .min_w_0()
                                        .py_2()
                                        .px_1()
                                        .rounded_md()
                                        .cursor_pointer()
                                        .hover(|s| s.bg(t.accent_soft))
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            let s = &this.bundle.skills[index];
                                            this.session.actions.push(TimelineActionDTO::Cast {
                                                skill_id: s.skill_id,
                                                sub_id: s.sub_id,
                                                skill_name: Some(s.skill_name.clone()),
                                                overrides: None,
                                            });
                                            this.schedule_calculation(cx);
                                        }))
                                        .child(div().text_sm().child(skill.skill_name.clone()))
                                        .when(skill.cooldown > 0., |el| {
                                            el.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(t.muted)
                                                    .child(format!("调息 {} s", skill.cooldown)),
                                            )
                                        }),
                                )
                                .when(!group.is_empty(), |el| {
                                    el.child(
                                        button(
                                            format!("open-books-{index}"),
                                            format!("秘籍 {used}/{cap}"),
                                            t,
                                            used > 0,
                                            false,
                                        )
                                        .h(px(26.))
                                        .px_2()
                                        .text_xs()
                                        .on_click(
                                            cx.listener(move |this, _, _, cx| {
                                                this.miji_skill = Some(index);
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                })
                        }),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slots_are_scoped_and_removable() {
        let a = ["a".into(), "b".into()];
        let b = ["c".into()];
        let mut selected = vec![];
        assert!(toggle(&a, &mut selected, &a[0], 1));
        assert!(!toggle(&a, &mut selected, &a[1], 1));
        assert!(!toggle(&a, &mut selected, &b[0], 1));
        assert!(toggle(&b, &mut selected, &b[0], 1));
        assert!(toggle(&a, &mut selected, &a[0], 1));
        assert_eq!(selected, b);
    }
}
