use crate::{
    app::AppState,
    components::{self, card, section},
    input::TextField,
};
use gpui::{Context, Entity, div, prelude::*, px};
use jpcg_api::SkillEditorItemDTO;

pub fn render(app: &AppState, cx: &mut Context<AppState>) -> impl IntoElement {
    let theme = app.theme();
    if app.editor.is_none() {
        load_editor(app, cx);
    }
    AppState::page_body(vec![
        card(theme)
            .flex()
            .justify_between()
            .items_center()
            .child(section(
                "技能工作室",
                "全字段映射 SkillEditorItemDTO；attributes 原样保留",
                theme,
            ))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        components::button("new-skill", "新增技能", theme, false, false).on_click(
                            cx.listener(|this, _, _, cx| {
                                let next = this.editor.as_ref().map(|data| data.skills.len());
                                if let Some(data) = &mut this.editor {
                                    data.skills.push(SkillEditorItemDTO::default());
                                }
                                if let Some(index) = next {
                                    this.select_skill(index, cx);
                                }
                            }),
                        ),
                    )
                    .child(
                        components::button("save-skills", "保存到职业 TOML", theme, true, false)
                            .on_click(cx.listener(|this, _, _, cx| this.save_editor(cx))),
                    ),
            )
            .into_any_element(),
        div()
            .flex()
            .gap_4()
            .items_start()
            .child(
                card(theme)
                    .w(px(280.))
                    .flex_shrink_0()
                    .h(px(680.))
                    .flex()
                    .flex_col()
                    .child(section(
                        "技能目录",
                        app.editor.as_ref().map_or("".into(), |d| {
                            format!("{} · {} 项", d.xinfa.xinfa_name, d.skills.len())
                        }),
                        theme,
                    ))
                    .child(
                        div()
                            .id("editor-list")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .children(
                                app.editor
                                    .as_ref()
                                    .map_or(&[][..], |d| d.skills.as_slice())
                                    .iter()
                                    .enumerate()
                                    .map(|(index, skill)| {
                                        div()
                                            .id(format!("edit-skill-{index}"))
                                            .p_2()
                                            .mb_1()
                                            .rounded_md()
                                            .border_1()
                                            .border_color(if app.editor_index == Some(index) {
                                                theme.accent
                                            } else {
                                                theme.border
                                            })
                                            .bg(if app.editor_index == Some(index) {
                                                theme.accent_soft
                                            } else {
                                                theme.raised
                                            })
                                            .cursor_pointer()
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.select_skill(index, cx)
                                            }))
                                            .child(
                                                div()
                                                    .flex()
                                                    .justify_between()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .truncate()
                                                            .child(skill.skill_name.clone()),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(theme.faint)
                                                            .child(format!(
                                                                "{}:{}",
                                                                skill.skill_id, skill.sub_id
                                                            )),
                                                    ),
                                            )
                                    }),
                            ),
                    ),
            )
            .child(
                card(theme)
                    .flex_1()
                    .min_w_0()
                    .h(px(680.))
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .child(section("字段编辑", "字符串、整数、浮点与布尔项", theme))
                            .child(if app.editor_index.is_some() {
                                components::button("delete-skill", "删除技能", theme, false, false)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if let Some(index) = this.editor_index
                                            && let Some(data) = &mut this.editor
                                            && index < data.skills.len()
                                        {
                                            data.skills.remove(index);
                                        }
                                        this.editor_index = None;
                                        this.editor_fields.clear();
                                        cx.notify();
                                    }))
                                    .into_any_element()
                            } else {
                                div().into_any_element()
                            }),
                    )
                    .child(
                        div()
                            .id("editor-fields")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .on_scroll(|_, _, cx| cx.stop_propagation())
                            .child(
                                div()
                                    .grid()
                                    .grid_cols(3)
                                    .gap_3()
                                    .children(app.editor_fields.values().cloned()),
                            ),
                    ),
            )
            .into_any_element(),
    ])
}

pub const SPECS: &[(&str, &str, bool)] = &[
    ("skill_name", "技能名称", false),
    ("skill_id", "技能 ID", true),
    ("sub_id", "子技能 ID", true),
    ("group", "分组", true),
    ("weapon_request", "武器要求", true),
    ("design_effect", "设计效果", true),
    ("kind_type", "类型", true),
    ("cast_mode", "施法模式", true),
    ("effect_type", "效果类型", true),
    ("jihuoqixue", "激活奇穴", false),
    ("base_damage1", "基础伤害一", true),
    ("base_damage2", "基础伤害二", true),
    ("atk_xishu", "攻击系数", false),
    ("watk_xishu", "武器系数", true),
    ("hit_up", "命中加成", true),
    ("huixin_up", "会心加成", true),
    ("huixiao_up", "会效加成", true),
    ("wushifangyu", "无视防御", true),
    ("wushihuajin", "无视化劲", true),
    ("wushijianshang", "无视减伤", true),
    ("zhenshishanghai", "真实伤害", true),
    ("lost_hp_zhenshishanghai", "损失生命真伤系数", false),
    ("dot_flag", "DOT 标记", true),
    ("dot_interval", "DOT 间隔", false),
    ("dot_duration", "DOT 时长", false),
    ("dot_up", "DOT 递增", false),
    ("cast_time", "读条秒数", false),
    ("gcd_kind", "GCD 类型", true),
    ("cooldown", "调息秒数", false),
    ("charges", "充能层数", true),
    ("recharge", "充能恢复", false),
    ("gcd_base", "形态 GCD", false),
    ("gcd_group", "GCD 分组", true),
    ("buff_id", "增益 ID", false),
    ("guaranteed_hit", "必定命中（0/1）", true),
    ("has_critical_strike", "无质（0/1）", true),
    ("cd_haste", "调息受加速（0/1）", true),
    ("channel", "引导（0/1）", true),
];
pub fn skill_value(skill: &SkillEditorItemDTO, key: &str) -> String {
    match key {
        "skill_name" => return skill.skill_name.clone(),
        "jihuoqixue" => return skill.jihuoqixue.clone(),
        "buff_id" => return skill.buff_id.clone(),
        _ => {}
    }
    macro_rules! m {
        ($($k:ident),+) => {
            match key {
                $(stringify!($k) => crate::input::default_zero(skill.$k),)+
                _ => String::new()
            }
        }
    }
    m!(
        skill_id,
        sub_id,
        group,
        weapon_request,
        design_effect,
        kind_type,
        cast_mode,
        effect_type,
        base_damage1,
        base_damage2,
        atk_xishu,
        watk_xishu,
        hit_up,
        huixin_up,
        huixiao_up,
        wushifangyu,
        wushihuajin,
        wushijianshang,
        zhenshishanghai,
        lost_hp_zhenshishanghai,
        dot_flag,
        dot_interval,
        dot_duration,
        dot_up,
        cast_time,
        gcd_kind,
        cooldown,
        charges,
        recharge,
        gcd_base,
        gcd_group,
        guaranteed_hit,
        has_critical_strike,
        cd_haste,
        channel
    )
}

impl AppState {
    fn select_skill(&mut self, index: usize, cx: &mut Context<Self>) {
        self.editor_fields.clear();
        self.editor_index = Some(index);
        let Some(skill) = self
            .editor
            .as_ref()
            .and_then(|d| d.skills.get(index))
            .cloned()
        else {
            return;
        };
        for (key, label, numeric) in SPECS {
            let key = key.to_string();
            let dark = self.dark;
            let field = cx.new(|cx| {
                TextField::new(
                    format!("editor-{key}"),
                    *label,
                    skill_value(&skill, &key),
                    *numeric,
                    cx,
                )
                .dark(dark)
            });
            cx.subscribe(&field, |this, entity, _: &crate::input::Edited, cx| {
                this.apply_editor_field(entity, cx)
            })
            .detach();
            self.editor_fields.insert(key.clone(), field);
        }
        cx.notify();
    }
    fn apply_editor_field(&mut self, entity: Entity<TextField>, cx: &mut Context<Self>) {
        let Some((key, _)) = self.editor_fields.iter().find(|(_, v)| **v == entity) else {
            return;
        };
        let key = key.clone();
        let text = entity.read(cx).text().to_string();
        let Some(skill) = self
            .editor
            .as_mut()
            .and_then(|d| self.editor_index.and_then(|i| d.skills.get_mut(i)))
        else {
            return;
        };
        macro_rules! set_number {
            ($($k:ident),+) => {
                match key.as_str() {
                    $(stringify!($k) => {
                        if text.is_empty() {
                            skill.$k = Default::default();
                        } else if let Ok(value) = text.parse() {
                            skill.$k = value;
                        }
                    },)+
                    _ => {}
                }
            }
        }
        match key.as_str() {
            "skill_name" => skill.skill_name = text.clone(),
            "jihuoqixue" => skill.jihuoqixue = text.clone(),
            "buff_id" => skill.buff_id = text.clone(),
            _ => {}
        }
        set_number!(
            skill_id,
            sub_id,
            group,
            weapon_request,
            design_effect,
            kind_type,
            cast_mode,
            effect_type,
            base_damage1,
            base_damage2,
            watk_xishu,
            hit_up,
            huixin_up,
            huixiao_up,
            wushifangyu,
            wushihuajin,
            wushijianshang,
            zhenshishanghai,
            dot_flag,
            gcd_kind,
            charges,
            gcd_group,
            atk_xishu,
            lost_hp_zhenshishanghai,
            dot_interval,
            dot_duration,
            dot_up,
            cast_time,
            cooldown,
            recharge,
            gcd_base
        );
        skill.guaranteed_hit = if key == "guaranteed_hit" {
            text == "1" || text == "true"
        } else {
            skill.guaranteed_hit
        };
        skill.has_critical_strike = if key == "has_critical_strike" {
            text == "1" || text == "true"
        } else {
            skill.has_critical_strike
        };
        skill.cd_haste = if key == "cd_haste" {
            text == "1" || text == "true"
        } else {
            skill.cd_haste
        };
        skill.channel = if key == "channel" {
            text == "1" || text == "true"
        } else {
            skill.channel
        };
        self.status = "有未保存的技能修改".into();
    }
    fn save_editor(&mut self, cx: &mut Context<Self>) {
        if let Some(data) = self.editor.clone() {
            let profession = self.profession().to_string();
            match jpcg_core::host::skill::save_skill_data(profession.clone(), data) {
                Ok(()) => {
                    self.status = "技能数据已保存，正在重新载入…".into();
                    match jpcg_combo::timeline_host::load_combat_bundle(profession) {
                        Ok(bundle) => {
                            self.bundle = bundle;
                            self.schedule_calculation(cx);
                        }
                        Err(e) => {
                            self.status = e;
                            cx.notify();
                        }
                    }
                }
                Err(e) => {
                    self.status = format!("保存失败：{e}");
                    cx.notify();
                }
            }
        }
    }
}
fn load_editor(app: &AppState, cx: &mut Context<AppState>) {
    let profession = app.profession().to_string();
    cx.spawn(async move |this, cx| {
        let result = cx
            .background_spawn(async move { jpcg_core::host::skill::load_skill_data(profession) })
            .await;
        let _ = this.update(cx, |this, cx| {
            match result {
                Ok(data) => {
                    this.editor = Some(data);
                    this.status = "技能数据已载入".into();
                    if this.editor_index.is_none() {
                        this.select_skill(0, cx);
                    }
                }
                Err(e) => this.status = e,
            }
            cx.notify();
        });
    })
    .detach();
}
