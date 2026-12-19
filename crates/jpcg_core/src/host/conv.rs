// ============================================================================
// host::conv — DTO ↔ core 类型转换
// 原 Tauri 壳 commands/types.rs 中的 From 实现迁入 core，
// 使 JSON 契约类型（jpcg_api）与 core 领域类型双向转换有单一来源。
// ============================================================================

use jpcg_api::{
    ComboPresetDTO, ComboStepDTO, CritVsPofangDTO, DerivativeEntryDTO, DerivativesOutputDTO,
    OptimizeRecommendationDTO, SkillDerivativeDTO, SkillEditorDataDTO, SkillEditorItemDTO,
    SkillPoolItemDTO, SkillResultDTO, TopAttrDTO, VersionInfoDTO, XinfaSummaryDTO,
};

use crate::engine;
use crate::store::TomlConfig;
use crate::type_set::combo::{ComboPreset, ComboStep, StepOverride};
use crate::type_set::skilltype::Skilltype;
use crate::type_set::xinfa::{VersionInfo, XinfaSummary};

// ============ 求导结果 ============

impl From<engine::derivatives::SkillDerivative> for SkillDerivativeDTO {
    fn from(d: engine::derivatives::SkillDerivative) -> Self {
        SkillDerivativeDTO {
            skill_name: d.skill_name,
            derivative: d.derivative,
        }
    }
}

impl From<engine::derivatives::DerivativeEntry> for DerivativeEntryDTO {
    fn from(d: engine::derivatives::DerivativeEntry) -> Self {
        DerivativeEntryDTO {
            attr_name: d.attr_name,
            attr_id: d.attr_id,
            current_value: d.current_value,
            total_derivative: d.total_derivative,
            per_skill: d
                .per_skill
                .into_iter()
                .map(SkillDerivativeDTO::from)
                .collect(),
        }
    }
}

impl From<engine::derivatives::CritVsPofang> for CritVsPofangDTO {
    fn from(c: engine::derivatives::CritVsPofang) -> Self {
        CritVsPofangDTO {
            better: c.better,
            huixin_total: c.huixin_total,
            pofang_total: c.pofang_total,
        }
    }
}

impl From<engine::derivatives::TopAttr> for TopAttrDTO {
    fn from(t: engine::derivatives::TopAttr) -> Self {
        TopAttrDTO {
            attr_name: t.attr_name,
            attr_id: t.attr_id,
            total_derivative: t.total_derivative,
        }
    }
}

impl From<engine::derivatives::OptimizeRecommendation> for OptimizeRecommendationDTO {
    fn from(r: engine::derivatives::OptimizeRecommendation) -> Self {
        OptimizeRecommendationDTO {
            crit_vs_pofang: CritVsPofangDTO::from(r.crit_vs_pofang),
            top3: r.top3.into_iter().map(TopAttrDTO::from).collect(),
        }
    }
}

impl From<engine::derivatives::DerivativesOutput> for DerivativesOutputDTO {
    fn from(o: engine::derivatives::DerivativesOutput) -> Self {
        DerivativesOutputDTO {
            derivatives: o
                .derivatives
                .into_iter()
                .map(DerivativeEntryDTO::from)
                .collect(),
            recommendation: OptimizeRecommendationDTO::from(o.recommendation),
        }
    }
}

// ============ 技能编辑器 ============

impl From<SkillEditorItemDTO> for Skilltype {
    fn from(dto: SkillEditorItemDTO) -> Self {
        Skilltype {
            skill_name: dto.skill_name,
            skill_id: dto.skill_id,
            sub_id: dto.sub_id,
            group: dto.group,
            weapon_request: dto.weapon_request,
            design_effect: dto.design_effect,
            kind_type: dto.kind_type,
            cast_mode: dto.cast_mode,
            guaranteed_hit: dto.guaranteed_hit,
            has_critical_strike: dto.has_critical_strike,
            effect_type: dto.effect_type,
            jihuoqixue: dto.jihuoqixue,
            channel_ticks: 1,
            base_damage1: dto.base_damage1,
            base_damage2: dto.base_damage2,
            atk_xishu: dto.atk_xishu,
            watk_xishu: dto.watk_xishu,
            hit_up: dto.hit_up,
            huixin_up: dto.huixin_up,
            huixiao_up: dto.huixiao_up,
            wushifangyu: dto.wushifangyu,
            wushihuajin: dto.wushihuajin,
            wushijianshang: dto.wushijianshang,
            zhenshishanghai: dto.zhenshishanghai,
            lost_hp_zhenshishanghai: dto.lost_hp_zhenshishanghai,
            dot_flag: dto.dot_flag,
            dot_interval: dto.dot_interval,
            dot_duration: dto.dot_duration,
            dot_up: dto.dot_up,
            // ---- #92 时序字段 ----
            cast_time: dto.cast_time,
            gcd_kind: dto.gcd_kind,
            cooldown: dto.cooldown,
            charges: dto.charges,
            recharge: dto.recharge,
            cd_haste: dto.cd_haste,
            channel: dto.channel,
            buff_id: dto.buff_id,
            gcd_base: dto.gcd_base,
            gcd_group: dto.gcd_group,
        }
    }
}

impl From<Skilltype> for SkillEditorItemDTO {
    fn from(core: Skilltype) -> Self {
        SkillEditorItemDTO {
            skill_name: core.skill_name,
            skill_id: core.skill_id,
            sub_id: core.sub_id,
            group: core.group,
            weapon_request: core.weapon_request,
            design_effect: core.design_effect,
            kind_type: core.kind_type,
            cast_mode: core.cast_mode,
            guaranteed_hit: core.guaranteed_hit,
            has_critical_strike: core.has_critical_strike,
            effect_type: core.effect_type,
            jihuoqixue: core.jihuoqixue,
            base_damage1: core.base_damage1,
            base_damage2: core.base_damage2,
            atk_xishu: core.atk_xishu,
            watk_xishu: core.watk_xishu,
            hit_up: core.hit_up,
            huixin_up: core.huixin_up,
            huixiao_up: core.huixiao_up,
            wushifangyu: core.wushifangyu,
            wushihuajin: core.wushihuajin,
            wushijianshang: core.wushijianshang,
            zhenshishanghai: core.zhenshishanghai,
            lost_hp_zhenshishanghai: core.lost_hp_zhenshishanghai,
            dot_flag: core.dot_flag,
            dot_interval: core.dot_interval,
            dot_duration: core.dot_duration,
            dot_up: core.dot_up,
            cast_time: core.cast_time,
            gcd_kind: core.gcd_kind,
            cooldown: core.cooldown,
            charges: core.charges,
            recharge: core.recharge,
            cd_haste: core.cd_haste,
            channel: core.channel,
            buff_id: core.buff_id,
            gcd_base: core.gcd_base,
            gcd_group: core.gcd_group,
        }
    }
}

impl From<VersionInfoDTO> for VersionInfo {
    fn from(dto: VersionInfoDTO) -> Self {
        VersionInfo {
            level: dto.level,
            season: dto.season,
            modified: dto.modified,
        }
    }
}

impl From<VersionInfo> for VersionInfoDTO {
    fn from(core: VersionInfo) -> Self {
        VersionInfoDTO {
            level: core.level,
            season: core.season,
            modified: core.modified,
        }
    }
}

// ============ 技能编辑器数据（TomlConfig 组装） ============

/// TomlConfig → SkillEditorDataDTO
pub fn toml_to_editor_data(toml_cfg: &TomlConfig) -> SkillEditorDataDTO {
    SkillEditorDataDTO {
        xinfa: jpcg_api::XinfaConfigDTO {
            profession: toml_cfg.xinfa.profession.clone(),
            xinfa_name: toml_cfg.xinfa.xinfa_name.clone(),
            xinfa_nom: toml_cfg.xinfa.xinfa_nom.clone(),
            atk_up: toml_cfg.xinfa.atk_up,
            pofang_up: toml_cfg.xinfa.pofang_up,
            huixin_up: toml_cfg.xinfa.huixin_up,
            gcd_base: toml_cfg.xinfa.gcd_base,
        },
        version: toml_cfg.version.clone().map(VersionInfoDTO::from),
        attributes: toml_cfg.attributes.clone(),
        skills: toml_cfg
            .skill
            .iter()
            .cloned()
            .map(SkillEditorItemDTO::from)
            .collect(),
    }
}

// ============ 计算/连招结果 ============

impl From<engine::CalculateResult> for SkillResultDTO {
    fn from(core: engine::CalculateResult) -> Self {
        SkillResultDTO {
            skill_name: core.skill_name,
            y: core.y,
            b: core.b,
            i: core.i,
            n: core.n,
            h: core.h,
            q: core.q,
            dot_jumps: core.dot_jumps,
            has_critical_strike: core.has_critical_strike,
            zhenshishanghai: core.zhenshishanghai,
            lost_hp_zhenshishanghai: core.lost_hp_zhenshishanghai,
        }
    }
}

impl From<ComboStepDTO> for ComboStep {
    fn from(dto: ComboStepDTO) -> Self {
        ComboStep {
            skill_id: dto.skill.skill_id,
            sub_id: dto.skill.sub_id,
            skill_name: dto.skill.skill_name.clone(),
            skill_snapshot: Some(super::calc::skill_dto_to_skilltype(&dto.skill)),
            overrides: dto.overrides.map(|o| StepOverride {
                base_damage_override: o.base_damage_override,
                atk_xishu_override: o.atk_xishu_override,
                jianshang_bili_override: o.jianshang_bili_override,
                wushihuajin_override: o.wushihuajin_override,
                extra_atk_pct: o.extra_atk_pct,
                gain_override: o.gain_override,
                extra_crit_pct: o.extra_crit_pct,
                extra_crit_dmg_pct: o.extra_crit_dmg_pct,
                target_in_field: o.target_in_field,
            }),
        }
    }
}

/// Skilltype → 技能池条目（预设加载时用快照还原完整属性）
pub(crate) fn skilltype_to_pool_item(s: &Skilltype) -> SkillPoolItemDTO {
    SkillPoolItemDTO {
        skill_name: s.skill_name.clone(),
        skill_id: s.skill_id,
        sub_id: s.sub_id,
        base_damage1: s.base_damage1,
        base_damage2: s.base_damage2,
        atk_xishu: s.atk_xishu,
        watk_xishu: s.watk_xishu,
        hit_up: s.hit_up,
        huixin_up: s.huixin_up,
        huixiao_up: s.huixiao_up,
        wushifangyu: s.wushifangyu,
        wushihuajin: s.wushihuajin,
        dot_flag: s.dot_flag,
        dot_interval: s.dot_interval,
        dot_duration: s.dot_duration,
        dot_up: s.dot_up,
        wushijianshang: s.wushijianshang,
        zhenshishanghai: s.zhenshishanghai,
        has_critical_strike: s.has_critical_strike,
        lost_hp_zhenshishanghai: s.lost_hp_zhenshishanghai,
        cast_time: s.cast_time,
        gcd_kind: s.gcd_kind,
        cooldown: s.cooldown,
        charges: s.charges,
        recharge: s.recharge,
        cd_haste: s.cd_haste,
        channel: s.channel,
        buff_id: s.buff_id.clone(),
        gcd_base: s.gcd_base,
        gcd_group: s.gcd_group,
    }
}

impl From<ComboPreset> for ComboPresetDTO {
    fn from(core: ComboPreset) -> Self {
        ComboPresetDTO {
            flags: core
                .flags
                .into_iter()
                .map(|f| jpcg_api::ComboFlagDTO {
                    position: f.position,
                    start: f.start,
                })
                .collect(),
            name: core.name,
            steps: core
                .steps
                .into_iter()
                .map(|s| {
                    let mut skill = match &s.skill_snapshot {
                        Some(snap) => skilltype_to_pool_item(snap),
                        // 旧存档：仅有名称与 ID，属性缺失（保留原行为）
                        None => SkillPoolItemDTO {
                            skill_name: s.skill_name,
                            skill_id: s.skill_id,
                            sub_id: s.sub_id,
                            ..Default::default()
                        },
                    };
                    if let Some(ref o) = s.overrides {
                        if let Some(v) = o.base_damage_override {
                            skill.base_damage1 = v as u32;
                            skill.base_damage2 = v as u32;
                        }
                        if let Some(v) = o.atk_xishu_override {
                            skill.atk_xishu = v;
                        }
                    }
                    ComboStepDTO {
                        skill,
                        overrides: s.overrides.map(|o| jpcg_api::StepOverrideDTO {
                            base_damage_override: o.base_damage_override,
                            atk_xishu_override: o.atk_xishu_override,
                            jianshang_bili_override: o.jianshang_bili_override,
                            wushihuajin_override: o.wushihuajin_override,
                            extra_atk_pct: o.extra_atk_pct,
                            gain_override: o.gain_override,
                            extra_crit_pct: o.extra_crit_pct,
                            extra_crit_dmg_pct: o.extra_crit_dmg_pct,
                            target_in_field: o.target_in_field,
                        }),
                    }
                })
                .collect(),
        }
    }
}

// ============ 门派列表 ============

impl From<XinfaSummary> for XinfaSummaryDTO {
    fn from(core: XinfaSummary) -> Self {
        XinfaSummaryDTO {
            value: core.value,
            label: core.label,
            nom: core.nom,
            version_label: core.version_label,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preset_roundtrip_keeps_damage_fields() -> Result<(), Box<dyn std::error::Error>> {
        let input = SkillPoolItemDTO {
            skill_name: "预设伤害属性回归".into(),
            skill_id: 1,
            sub_id: 2,
            base_damage1: 100,
            base_damage2: 200,
            atk_xishu: 1.5,
            watk_xishu: 16,
            hit_up: 32,
            huixin_up: 64,
            huixiao_up: 128,
            wushifangyu: 256,
            wushihuajin: 512,
            dot_flag: 1,
            dot_interval: 2.0,
            dot_duration: 18.0,
            dot_up: 0.12,
            wushijianshang: 128,
            zhenshishanghai: 12345,
            has_critical_strike: true,
            lost_hp_zhenshishanghai: 0.18,
            ..Default::default()
        };
        // 与保存/加载预设相同的转换及 TOML 往返，不读写文件或修改全局状态。
        let preset = ComboPreset {
            flags: vec![
                crate::type_set::combo::ComboFlag {
                    position: 0,
                    start: true,
                },
                crate::type_set::combo::ComboFlag {
                    position: 1,
                    start: false,
                },
            ],
            name: "regression".into(),
            steps: vec![ComboStep::from(ComboStepDTO {
                skill: input.clone(),
                overrides: None,
            })],
        };
        let encoded = toml::to_string_pretty(&preset)?;
        let decoded: ComboPreset = toml::from_str(&encoded)?;
        let actual = ComboPresetDTO::from(decoded);
        assert_eq!(actual.steps.len(), 1);
        assert_eq!(
            actual
                .flags
                .iter()
                .map(|f| (f.position, f.start))
                .collect::<Vec<_>>(),
            vec![(0, true), (1, false)]
        );
        let old: ComboPreset = toml::from_str("name = 'old'\nsteps = []")?;
        assert!(ComboPresetDTO::from(old).flags.is_empty());
        assert_eq!(
            serde_json::to_value(&actual.steps[0].skill)?,
            serde_json::to_value(&input)?,
            "预设往返必须保留技能池条目的全部属性"
        );
        Ok(())
    }
}
