use crate::{app::AppState, components, theme::Palette};
use gpui::{Context, div, prelude::*};

fn metric(label: &'static str, value: String, theme: Palette) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .child(div().text_xs().text_color(theme.muted).child(label))
        .child(
            div()
                .mt_1()
                .text_base()
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(if label == "区间 DPS" {
                    theme.accent
                } else {
                    theme.text
                })
                .child(value),
        )
}

pub fn render(app: &AppState, cx: &mut Context<AppState>) -> gpui::AnyElement {
    let theme = app.theme();
    if app.page == crate::app::Page::Gear {
        return gear_panel(app);
    }
    let player = &app.session.config.player;
    let manual = app.profile.manual_player.is_some();
    let attack_label = if manual { "攻击力" } else { "基础攻击" };
    div()
        .w_full()
        .flex_shrink_0()
        .bg(theme.surface)
        .border_t_1()
        .border_color(theme.border)
        .px_5()
        .py_3()
        .flex()
        .flex_col()
        .gap_3()
        .child(
            div()
                .flex()
                .gap_3()
                .child(metric(attack_label, player.jichu_gongji.to_string(), theme))
                .child(metric(
                    "会心",
                    format!("{:.2}%", app.panel.huixin_pct),
                    theme,
                ))
                .child(metric(
                    "破防",
                    format!("{:.2}%", app.panel.pofang_pct),
                    theme,
                ))
                .child(metric("加速", player.jiasu_dengji.to_string(), theme))
                .child(metric(
                    "减伤",
                    format!("{}%", app.panel.jianshang_pct),
                    theme,
                ))
                .when(app.profile.combo_enabled, |el| {
                    el.child(div().w(gpui::px(1.)).bg(theme.border_strong))
                        .child(metric(
                            "排轴总伤",
                            crate::app::number(app.timeline.total_damage),
                            theme,
                        ))
                        .child(metric(
                            "区间 DPS",
                            crate::app::number(app.timeline.window_dps),
                            theme,
                        ))
                        .child(metric(
                            "击杀率",
                            format!("{:.2}%", app.timeline.final_kill_prob * 100.0),
                            theme,
                        ))
                })
                .child(
                    components::button(
                        "dock-toggle",
                        if app.dock_expanded {
                            "收起详情"
                        } else {
                            "面板详情"
                        },
                        theme,
                        app.dock_expanded,
                        false,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.dock_expanded = !this.dock_expanded;
                        cx.notify();
                    })),
                ),
        )
        .when(app.dock_expanded, |this| {
            this.child(
                div()
                    .pt_3()
                    .border_t_1()
                    .border_color(theme.border)
                    .flex()
                    .gap_3()
                    .when(!manual, |el| {
                        el.child(metric("主属性", player.jichu_shuxing.to_string(), theme))
                    })
                    .child(metric("会效等级", player.huixin_xiaoguo.to_string(), theme))
                    .child(metric("会心等级", player.huixin_dengji.to_string(), theme))
                    .child(metric("破防等级", player.pofang_dengji.to_string(), theme))
                    .when(!manual, |el| {
                        el.child(metric("武器伤害", player.wuqi_shanghai.to_string(), theme))
                    }),
            )
        })
        .into_any_element()
}

// 配装页固定展示合成结果；仅排轴指标等待后台计算完成。
fn gear_panel(app: &AppState) -> gpui::AnyElement {
    let theme = app.theme();
    let bar = div()
        .w_full()
        .flex_shrink_0()
        .bg(theme.surface)
        .border_t_1()
        .border_color(theme.border)
        .px_5()
        .py_3()
        .flex()
        .gap_4()
        .text_sm();
    let Some(gear) = app.composition.as_ref().map(|c| &c.composed) else {
        return bar
            .text_color(theme.warning)
            .child("配装无效，无法显示属性")
            .into_any_element();
    };
    let Some(p) = gear.panel.as_ref() else {
        return bar
            .text_color(theme.warning)
            .child("此配装缺少属性换算规则，请恢复默认配装或导入新版方案")
            .into_any_element();
    };
    let raw = &gear.stats;
    let n = |value: u32| crate::app::count_label(value.into());
    let result = |value: String| if app.busy { "…".to_owned() } else { value };
    let columns = [
        [
            ("根骨", n(p.gengu)),
            ("体质", n(p.tizhi)),
            ("元气", n(p.yuanqi)),
            ("力道", n(p.liliang)),
            ("身法", n(p.shenfa)),
        ],
        [
            ("内功攻击", n(p.gongji)),
            ("基础攻击", n(p.gongji_base)),
            ("心法转化", n(p.gongji_extra)),
            ("武器伤害", n(raw.wuqi_shanghai)),
            ("加速等级", n(raw.jiasu)),
        ],
        [
            ("气血上限", n(p.qixue)),
            ("基础气血", n(p.qixue_base)),
            ("额外气血", n(p.qixue_additional)),
            ("御劲等级", n(raw.yujin)),
            ("化劲等级", n(raw.huajin)),
        ],
        [
            ("会心等级", n(p.huixin)),
            ("会效等级", n(raw.huixiao)),
            ("破防等级", n(p.pofang)),
            ("会心率", format!("{:.2}%", app.panel.huixin_pct)),
            ("破防率", format!("{:.2}%", app.panel.pofang_pct)),
        ],
        [
            (
                "区间 DPS",
                result(crate::app::number(app.timeline.window_dps)),
            ),
            (
                "排轴总伤",
                result(crate::app::number(app.timeline.total_damage)),
            ),
            (
                "击杀率",
                result(format!("{:.2}%", app.timeline.final_kill_prob * 100.)),
            ),
            ("目标减伤", format!("{}%", app.panel.jianshang_pct)),
            (
                "属性来源",
                if p.verified_in_game {
                    "配装"
                } else {
                    "配装推算"
                }
                .into(),
            ),
        ],
    ];
    bar.children(columns.into_iter().enumerate().map(|(index, rows)| {
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .when(index > 0, |col| {
                col.border_l_1().border_color(theme.border).pl_4()
            })
            .children(rows.into_iter().enumerate().map(|(i, (label, value))| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_xs().text_color(theme.muted).child(label))
                    .child(
                        div()
                            .when(i == 0, |d| {
                                d.font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(theme.accent)
                            })
                            .child(value),
                    )
            }))
    }))
    .into_any_element()
}
