// ============================================================================
// host — 连招 DTO 层：计算入口 + 预设 CRUD + 配置导出导入
// 存储与单技能公式全部委托 jpcg_core（combo_io/config_io/JpcgConfig 单源）。
// ============================================================================

use jpcg_api::{
    BuffConfigDTO, CoefficientConfigDTO, ComboPresetDTO, ComboResultDTO, ComboStepDTO,
    HostileConfigDTO, PlayerConfigDTO, XinfaConfigDTO,
};
use jpcg_core::type_set::combo::{ComboPreset, ComboStep};
use jpcg_core::type_set::{
    buff::BuffConfig, coefficient::CoefficientConfig, hostilepile::HostilepileConfig,
    player::PlayerConfig, xinfa::XinfaConfig,
};

use crate::conv;
use crate::engine::{self, ComboConfig};

pub(crate) fn into_core(
    player: PlayerConfigDTO,
    hostile: HostileConfigDTO,
    xinfa: XinfaConfigDTO,
    buff: BuffConfigDTO,
    coeff: CoefficientConfigDTO,
    value_set: Option<String>,
) -> (
    PlayerConfig,
    HostilepileConfig,
    XinfaConfig,
    BuffConfig,
    CoefficientConfig,
) {
    let player = PlayerConfig::from(player);
    let hostile = HostilepileConfig {
        waigong_fangyu: hostile.waigong_fangyu,
        neigong_fangyu: hostile.neigong_fangyu,
        yujin_dengji: hostile.yujin_dengji,
        huajin_dengji: hostile.huajin_dengji,
        jianshang_bili: hostile.jianshang_bili,
        target_hp: hostile.target_hp,
        max_hp: hostile.max_hp,
        current_hp: hostile.current_hp,
    };
    let gcd_base = xinfa.gcd_base;
    let mut xinfa = XinfaConfig::new(
        xinfa.profession,
        xinfa.xinfa_name,
        xinfa.xinfa_nom,
        xinfa.atk_up,
        xinfa.pofang_up,
        xinfa.huixin_up,
    );
    xinfa.gcd_base = gcd_base;
    let buff = BuffConfig {
        base_atk_pct: buff.base_atk_pct,
        huixin_pct: buff.huixin_pct,
        huixiao_pct: buff.huixiao_pct,
        pofang_dengji_pct: buff.pofang_dengji_pct,
        pofang_pct: buff.pofang_pct,
        wushi_fangyu_pct: buff.wushi_fangyu_pct,
        shanghai_pct: buff.shanghai_pct,
        mode_is_point: buff.mode_is_point,
    };
    // 与单技能/求导一致：按值集解析回退基准（None = 默认值集，当前体验服一测）
    let base = jpcg_core::host::values::value_set_constant(value_set.as_deref());
    let coeff = CoefficientConfig::from_dto(&coeff, &base);
    (player, hostile, xinfa, buff, coeff)
}

/// 连招伤害计算（含击杀率蒙特卡洛，host 层默认采样数）
/// - `value_set`: 数值集 id（None = 默认值集；与单技能计算共用同一解析）
pub fn calculate_combo(
    steps: Vec<ComboStepDTO>,
    player: PlayerConfigDTO,
    hostile: HostileConfigDTO,
    xinfa: XinfaConfigDTO,
    buff: BuffConfigDTO,
    coefficient: CoefficientConfigDTO,
    value_set: Option<String>,
    config: ComboConfig,
) -> Result<ComboResultDTO, String> {
    let (player, hostile, xinfa, buff, coeff) =
        into_core(player, hostile, xinfa, buff, coefficient, value_set);

    let skilltypes: Vec<_> = steps
        .iter()
        .map(|s| {
            // 注：预设加载经 ComboPresetDTO 还原完整技能属性（快照），此处 DTO 直转即可
            let mut st = conv::skill_dto_to_skilltype(&s.skill);
            if let Some(ref o) = s.overrides {
                if let Some(v) = o.base_damage_override {
                    st.base_damage1 = v as u32;
                    st.base_damage2 = v as u32;
                }
                if let Some(v) = o.atk_xishu_override {
                    st.atk_xishu = v;
                }
                if let Some(v) = o.jianshang_bili_override {
                    st.wushijianshang = v as u32;
                }
                if let Some(v) = o.wushihuajin_override {
                    st.wushihuajin = v as u32;
                }
                if let Some(v) = o.extra_crit_pct {
                    st.huixin_up = v as u32;
                }
                if let Some(v) = o.extra_crit_dmg_pct {
                    st.huixiao_up = v as u32;
                }
            }
            st
        })
        .collect();

    let result = engine::calculate_combo(
        &skilltypes,
        &player,
        &hostile,
        &xinfa,
        &buff,
        &coeff,
        &config,
    );
    Ok(ComboResultDTO::from(result))
}

/// 保存连招预设
pub fn save_combo_preset(name: String, steps: Vec<ComboStepDTO>) -> Result<(), String> {
    save_combo_preset_with_flags(name, steps, vec![])
}

pub fn save_combo_preset_with_flags(
    name: String,
    steps: Vec<ComboStepDTO>,
    flags: Vec<jpcg_api::ComboFlagDTO>,
) -> Result<(), String> {
    if flags.iter().any(|f| f.position > steps.len()) {
        return Err("预设标记位置超出技能序列".into());
    }
    let core_steps = steps.into_iter().map(ComboStep::from).collect();
    let preset = ComboPreset {
        flags: flags
            .into_iter()
            .map(|f| jpcg_core::type_set::combo::ComboFlag {
                position: f.position,
                start: f.start,
            })
            .collect(),
        name,
        steps: core_steps,
    };
    jpcg_core::combo_io::save_preset(&preset)
}

/// 列出所有连招预设
pub fn list_combo_presets() -> Vec<String> {
    jpcg_core::combo_io::list_presets()
}

/// 加载连招预设
pub fn load_combo_preset(name: String) -> Result<ComboPresetDTO, String> {
    let preset = jpcg_core::combo_io::load_preset(&name).ok_or_else(|| "预设不存在".to_string())?;
    Ok(ComboPresetDTO::from(preset))
}

/// 删除连招预设
pub fn delete_combo_preset(name: String) -> Result<(), String> {
    jpcg_core::combo_io::delete_preset(&name)
}

/// 导出当前配置为 TOML 字符串
pub fn export_config() -> Result<String, String> {
    jpcg_core::config_io::export_config()
}

/// 导入配置 TOML 字符串
pub fn import_config(toml_str: String) -> Result<(), String> {
    jpcg_core::config_io::import_config(&toml_str)
}

#[cfg(test)]
mod tests {
    use super::*;
    use jpcg_api::{ComboStepResultDTO, SkillPoolItemDTO};
    use jpcg_core::type_set::combo::ComboStep;

    fn pool_item(name: &str, lost_hp: f32) -> SkillPoolItemDTO {
        SkillPoolItemDTO {
            skill_name: name.into(),
            skill_id: 32614,
            sub_id: 32616,
            base_damage1: 35,
            base_damage2: 40,
            atk_xishu: 5.15625,
            lost_hp_zhenshishanghai: lost_hp,
            ..Default::default()
        }
    }

    fn player() -> PlayerConfigDTO {
        PlayerConfigDTO {
            jcsx: "gengu".into(),
            jichu_shuxing: 21371,
            jichu_gongji: 64329,
            huixin_dengji: 61877,
            huixin_xiaoguo: 2925,
            pofang_dengji: 109160,
            wuqi_shanghai: 0,
            jiasu_dengji: 0,
            zhuanhua_gongji: None,
        }
    }

    fn hostile() -> HostileConfigDTO {
        HostileConfigDTO {
            waigong_fangyu: 15176,
            neigong_fangyu: 21388,
            yujin_dengji: 5047,
            huajin_dengji: 59402,
            jianshang_bili: 0,
            target_hp: 2_000_000,
            max_hp: 0,
            current_hp: 0,
        }
    }

    fn xinfa() -> XinfaConfigDTO {
        XinfaConfigDTO {
            profession: "mowen".into(),
            xinfa_name: "莫问".into(),
            xinfa_nom: "gengu".into(),
            atk_up: 1.96,
            pofang_up: 2.0,
            huixin_up: 0.0,
            gcd_base: 0.0,
        }
    }

    fn buff_coeff() -> (BuffConfigDTO, CoefficientConfigDTO) {
        (
            BuffConfigDTO::default(),
            // DTO Default 全 0 → 除法溢出；填真源默认换算系数（From 亦会回退）
            CoefficientConfigDTO {
                pofang_xishu: 225957.6,
                huixin_xishu: 197703.0,
                huixiao_xishu: 72844.2,
                yujin_xishu: 197703.0,
                yuhui_xishu: 55123.2,
                huajin_xishu: 30115.8,
                fangyu_xishu: 126007.2,
                pvp_global_jianshang: 0.9,
                jiasu_xishu: 0.0,
            },
        )
    }

    #[test]
    fn combo_and_timeline_adapter_keeps_converted_attack_and_haste() {
        let mut dto = player();
        dto.jiasu_dengji = 1234;
        dto.jichu_gongji = 1001;
        dto.zhuanhua_gongji = Some(251);
        let (buff, coeff) = buff_coeff();
        let (core, _, _, _, _) = into_core(dto, hostile(), xinfa(), buff, coeff, None);
        assert_eq!(core.jiasu_dengji, 1234);
        assert_eq!(core.atk_with_buff(100.0, 12.5).total(), 1377);
    }

    /// 回归：连招与单技能/求导共用同一运行期值集解析（分母省略时按值集回退）
    #[test]
    fn combo_uses_runtime_value_set_base() {
        let dto = CoefficientConfigDTO {
            pvp_global_jianshang: 0.9,
            ..Default::default()
        };
        let base = jpcg_core::host::values::value_set_constant(None);
        let (_, _, _, _, coeff) = into_core(
            player(),
            hostile(),
            xinfa(),
            buff_coeff().0,
            dto.clone(),
            None,
        );
        assert_eq!(
            coeff.huixin_xishu, base.huixin_xishu,
            "省略分母应按运行期默认值集回退"
        );
        assert_eq!(coeff.pofang_xishu, base.pofang_xishu);

        // 显式值集与单技能入口使用同一解析
        let (_, _, _, _, coeff2) = into_core(
            player(),
            hostile(),
            xinfa(),
            buff_coeff().0,
            dto,
            Some("live-130".into()),
        );
        assert_eq!(
            coeff2.huixin_xishu,
            jpcg_core::host::values::value_set_constant(Some("live-130")).huixin_xishu
        );
    }

    /// 预设往返：DTO → ComboStep(快照) → 预设 TOML → DTO，技能全属性（含追加真伤）不丢失
    #[test]
    fn preset_roundtrip_keeps_full_skill() {
        let step_dto = ComboStepDTO {
            skill: pool_item("怒锋倾涛·单持·破绽3层", 0.18),
            overrides: None,
        };
        let core: ComboStep = ComboStep::from(step_dto.clone());
        assert!(core.skill_snapshot.is_some(), "保存时应写入技能快照");

        let toml_str = toml::to_string_pretty(&ComboPreset {
            flags: vec![],
            name: "test".into(),
            steps: vec![core],
        })
        .expect("序列化");
        let loaded: ComboPreset = toml::from_str(&toml_str).expect("反序列化");
        let back_dto = ComboPresetDTO::from(loaded);
        let skill = &back_dto.steps[0].skill;
        assert_eq!(skill.skill_name, "怒锋倾涛·单持·破绽3层");
        assert_eq!(skill.base_damage1, 35);
        assert_eq!(skill.atk_xishu, 5.15625);
        assert_eq!(
            skill.lost_hp_zhenshishanghai, 0.18,
            "追加真伤应随预设往返保留"
        );
    }

    /// 加载预设后计算：追加真伤按已损失生命值生效（快照丢失则本步追加为 0）
    #[test]
    fn loaded_preset_applies_lost_hp_zhenshi() {
        let step_dto = ComboStepDTO {
            skill: pool_item("怒锋倾涛·单持·破绽3层", 0.18),
            overrides: None,
        };
        let core: ComboStep = ComboStep::from(step_dto);
        let rounds: ComboPresetDTO = ComboPresetDTO::from(ComboPreset {
            flags: vec![],
            name: "test".into(),
            steps: vec![core],
        });
        let (b, c) = buff_coeff();
        let (p, h, x) = (player(), hostile(), xinfa());
        let result: ComboResultDTO =
            calculate_combo(rounds.steps, p, h, x, b, c, None, ComboConfig::default())
                .expect("计算");
        let s0: &ComboStepResultDTO = &result.steps[0];
        assert!(
            s0.lost_hp_zhenshi_damage > 0.0,
            "加载预设后首击追加真伤应 > 0: got {}",
            s0.lost_hp_zhenshi_damage
        );
        assert!(
            s0.cumulative_mean_wan > s0.q_damage as f64 / 10000.0,
            "累计期望应含追加真伤"
        );
    }

    /// 旧存档（无快照）兼容：回退 DTO 重建，不 panic
    #[test]
    fn old_preset_without_snapshot_parses() {
        let legacy_toml = r#"
name = "旧存档"
[[steps]]
skill_id = 32614
sub_id = 32616
skill_name = "怒锋倾涛·单持·破绽0层"
"#;
        let loaded: ComboPreset = toml::from_str(legacy_toml).expect("旧存档可解析");
        assert!(loaded.steps[0].skill_snapshot.is_none());
        let back = ComboPresetDTO::from(loaded);
        assert_eq!(back.steps[0].skill.skill_name, "怒锋倾涛·单持·破绽0层");
    }
}
