use crate::{app::AppState, components};
use gpui::{Context, div, prelude::*, px};
use jpcg_api::BuffConfigDTO;
use serde::Deserialize;
use std::sync::LazyLock;

#[derive(Deserialize)]
struct Catalog {
    zhenyan: Vec<Preset>,
}

#[derive(Deserialize)]
struct Preset {
    label: String,
    name: String,
    buff: BuffConfigDTO,
}

static CATALOG: LazyLock<Result<Catalog, toml::de::Error>> =
    LazyLock::new(|| toml::from_str(include_str!("zhenyan.toml")));

fn effects(b: &BuffConfigDTO) -> (Vec<String>, Option<String>) {
    let regular = [
        ("基础攻击", b.base_atk_pct),
        ("会心", b.huixin_pct),
        ("会效", b.huixiao_pct),
        ("基础破防等级", b.pofang_dengji_pct),
        ("无视防御", b.wushi_fangyu_pct),
        ("伤害", b.shanghai_pct),
    ]
    .into_iter()
    .filter(|(_, v)| *v != 0.)
    .map(|(k, v)| format!("{k} {v:+}%"))
    .collect();
    let direct = (b.pofang_pct != 0.).then(|| {
        let guo = jpcg_core::type_set::buff::pofang_bonus_guo(b.pofang_pct);
        format!("破防 +{guo} 郭值（+{:.4}%）", guo as f64 * 100.0 / 1024.0)
    });
    (regular, direct)
}

pub fn card_view(app: &AppState, cx: &mut Context<AppState>) -> gpui::Div {
    let t = app.theme();
    let card = components::card(t)
        .flex()
        .flex_col()
        .gap_3()
        .flex_shrink_0();
    let Ok(catalog) = CATALOG.as_ref() else {
        return card.child("阵眼配置读取失败");
    };
    let buff = &app.session.config.buff;
    let off = buff == &BuffConfigDTO::default();
    let active = catalog.zhenyan.iter().find(|p| &p.buff == buff);
    let title = if off {
        "未开启"
    } else {
        active.map_or("自定义增益", |p| p.name.as_str())
    };
    let choices = std::iter::once(("关闭", BuffConfigDTO::default())).chain(
        catalog
            .zhenyan
            .iter()
            .map(|p| (p.label.as_str(), p.buff.clone())),
    );
    card.child(
        div()
            .flex()
            .justify_between()
            .items_center()
            .child(super::calc::card_heading("阵眼", app))
            .child(div().text_sm().text_color(t.accent).child(title.to_owned())),
    )
    .child(
        div()
            .grid()
            .grid_cols(3)
            .gap_2()
            .children(choices.enumerate().map(|(i, (label, value))| {
                components::button(("zhenyan", i), label.to_owned(), t, &value == buff, false)
                    .px_1()
                    .w_full()
                    .text_sm()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.session.config.buff = value.clone();
                        this.schedule_calculation(cx);
                    }))
            })),
    )
    .child(
        div()
            .min_h(px(60.))
            .rounded_md()
            .bg(t.inset)
            .px_2()
            .py_2()
            .flex()
            .flex_col()
            .justify_center()
            .gap_1()
            .text_xs()
            .when(off, |el| {
                el.text_color(t.muted)
                    .items_center()
                    .child(format!("除{}外，均按队友开阵计算", app.profile.xinfa_name))
            })
            .when(!off, |el| {
                let (regular, direct) = effects(buff);
                el.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .gap_1()
                        .children(regular.into_iter().map(|v| div().child(v))),
                )
                .children(
                    direct
                        .into_iter()
                        .map(|v| div().text_color(t.accent).child(v)),
                )
            }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_caster_receives_mowen_rating_and_teammates_exclude_caster_bonuses() {
        let list = &CATALOG.as_ref().unwrap().zhenyan;
        assert_eq!(list.len(), 5);
        assert_eq!(
            effects(&list[3].buff).1.as_deref(),
            Some("破防 +102 郭值（+9.9609%）")
        );
        for (p, (atk, crit, effect, rating, flat)) in list.iter().zip([
            (10., 8., 0., 10., 0.),
            (10., 8., 0., 0., 0.),
            (5., 0., 0., 30., 0.),
            (5., 3., 10., 0., 10.),
            (5., 13., 0., 0., 0.),
        ]) {
            assert_eq!(
                p.buff,
                BuffConfigDTO {
                    base_atk_pct: atk,
                    huixin_pct: crit,
                    huixiao_pct: effect,
                    pofang_dengji_pct: rating,
                    pofang_pct: flat,
                    ..Default::default()
                }
            );
        }
    }
}
