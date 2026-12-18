use crate::{
    app::AppState,
    components::{self, card, metric, section},
};
use gpui::{Context, div, prelude::*, px};
pub fn render(app: &AppState, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = app.theme();
    AppState::page_body(vec![
        card(theme)
            .flex()
            .justify_between()
            .items_center()
            .child(section(
                "属性收益分析",
                "基于当前有效配置；不会因切换配装自动使用旧结果",
                theme,
            ))
            .child(
                components::button("derivatives-run", "重新分析", theme, true, app.busy)
                    .on_click(cx.listener(|this, _, _, cx| this.compute_derivatives(cx))),
            )
            .into_any_element(),
        if let Some(result) = &app.derivatives {
            div()
                .flex()
                .gap_3()
                .children(
                    result
                        .recommendation
                        .top3
                        .iter()
                        .enumerate()
                        .map(|(i, item)| {
                            metric(
                                format!("TOP {}", i + 1),
                                item.attr_name.clone(),
                                format!("收益 {:.4}", item.total_derivative),
                                theme,
                            )
                        }),
                )
                .into_any_element()
        } else {
            card(theme)
                .child("点击「重新分析」计算各属性的边际收益。")
                .into_any_element()
        },
        if let Some(result) = &app.derivatives {
            card(theme)
                .child(section("会心 / 破防", "当前属性下的相对收益", theme))
                .child(div().text_lg().text_color(theme.accent).child(format!(
                    "建议优先：{}",
                    result.recommendation.crit_vs_pofang.better
                )))
                .child(
                    div()
                        .mt_2()
                        .text_sm()
                        .text_color(theme.muted)
                        .child(format!(
                            "会心 {:.4} · 破防 {:.4}",
                            result.recommendation.crit_vs_pofang.huixin_total,
                            result.recommendation.crit_vs_pofang.pofang_total
                        )),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        },
        if let Some(result) = &app.derivatives {
            card(theme)
                .flex()
                .flex_col()
                .child(section("完整属性排行", "总导数与逐技能收益", theme))
                .children(result.derivatives.iter().map(|entry| {
                    div()
                        .py_3()
                        .border_b_1()
                        .border_color(theme.border)
                        .child(
                            div()
                                .flex()
                                .child(div().w(px(150.)).text_sm().child(entry.attr_name.clone()))
                                .child(
                                    div()
                                        .w(px(120.))
                                        .text_sm()
                                        .text_color(theme.accent)
                                        .child(format!("{:.6}", entry.total_derivative)),
                                )
                                .child(div().text_xs().text_color(theme.muted).child(format!(
                                    "当前 {:.2} · {}",
                                    entry.current_value, entry.attr_id
                                ))),
                        )
                        .child(div().mt_2().grid().grid_cols(3).gap_2().children(
                            entry.per_skill.iter().map(|skill| {
                                div()
                                    .flex()
                                    .justify_between()
                                    .px_2()
                                    .text_xs()
                                    .text_color(theme.muted)
                                    .child(skill.skill_name.clone())
                                    .child(format!("{:.5}", skill.derivative))
                            }),
                        ))
                }))
                .into_any_element()
        } else {
            div().into_any_element()
        },
    ])
}
