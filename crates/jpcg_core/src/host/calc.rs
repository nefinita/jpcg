// ============================================================================
// host::calc — 伤害计算与自动求导入口
// ============================================================================

use jpcg_api::{CalculateRequest, DerivativesOutputDTO, SkillResultDTO};

use crate::engine;
use crate::type_set::{
    buff::BuffConfig, coefficient::CoefficientConfig, hostilepile::HostilepileConfig,
    player::PlayerConfig, skilltype::Skilltype, xinfa::XinfaConfig,
};

/// 动态模块能力探测。ABI 1 的旧模块忽略未知 DTO 字段，调用方应在发送已换算攻击前检查。
pub fn player_attribute_capabilities() -> serde_json::Value {
    serde_json::json!({"supported": ["converted_attack_v1"]})
}

/// 将 DTO 计算请求转换为 core 领域类型
pub(crate) fn into_core(
    req: CalculateRequest,
) -> (
    PlayerConfig,
    HostilepileConfig,
    XinfaConfig,
    BuffConfig,
    CoefficientConfig,
) {
    let player = PlayerConfig::from(req.player);
    // 数值集：按请求选择（None = index.toml 默认）；加载失败回退内置兜底
    let value_set = crate::store::values::load_value_set(req.value_set.as_deref());
    let hostile = HostilepileConfig {
        waigong_fangyu: req.hostile.waigong_fangyu,
        neigong_fangyu: req.hostile.neigong_fangyu,
        yujin_dengji: req.hostile.yujin_dengji,
        huajin_dengji: req.hostile.huajin_dengji,
        jianshang_bili: req.hostile.jianshang_bili,
        target_hp: req.hostile.target_hp,
        max_hp: req.hostile.max_hp,
        current_hp: req.hostile.current_hp,
    };
    let xinfa = XinfaConfig::new(
        req.xinfa_config.profession,
        req.xinfa_config.xinfa_name,
        req.xinfa_config.xinfa_nom,
        req.xinfa_config.atk_up,
        req.xinfa_config.pofang_up,
        req.xinfa_config.huixin_up,
    );
    let buff = BuffConfig {
        base_atk_pct: req.buff.base_atk_pct,
        huixin_pct: req.buff.huixin_pct,
        huixiao_pct: req.buff.huixiao_pct,
        pofang_dengji_pct: req.buff.pofang_dengji_pct,
        pofang_pct: req.buff.pofang_pct,
        wushi_fangyu_pct: req.buff.wushi_fangyu_pct,
        shanghai_pct: req.buff.shanghai_pct,
        mode_is_point: req.buff.mode_is_point,
    };
    let coeff = CoefficientConfig::from_dto(&req.coefficient, &value_set.constant);
    (player, hostile, xinfa, buff, coeff)
}

/// 伤害计算（单技能表，不含连招）
pub fn calculate(req: CalculateRequest) -> Result<Vec<SkillResultDTO>, String> {
    let (player, hostile, xinfa, buff, coeff) = into_core(req);
    let results = engine::start_calculation_with_config(player, hostile, xinfa, &buff, &coeff)
        .map_err(|e| e.to_string())?;
    Ok(results.into_iter().map(SkillResultDTO::from).collect())
}

/// 自动求导（6 属性对全部技能）
pub fn compute_derivatives(req: CalculateRequest) -> Result<DerivativesOutputDTO, String> {
    if req.player.zhuanhua_gongji.is_some() {
        return Err(
            "配装属性已换算，主属性变化需重新合成配装；当前手填属性求导不支持此输入".into(),
        );
    }
    let (player, hostile, xinfa, buff, coeff) = into_core(req);
    let toml_config = crate::store::load_config(&xinfa.profession);
    let output = engine::derivatives::compute_derivatives(
        &player,
        &hostile,
        &buff,
        &coeff,
        &xinfa,
        &toml_config.skill,
    );
    Ok(DerivativesOutputDTO::from(output))
}

/// 技能池条目转换（combo 模块复用）
pub(crate) fn skill_dto_to_skilltype(s: &jpcg_api::SkillPoolItemDTO) -> Skilltype {
    Skilltype {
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
        ..Default::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> CalculateRequest {
        CalculateRequest {
            player: jpcg_api::PlayerConfigDTO {
                jiasu_dengji: 1234,
                zhuanhua_gongji: Some(251),
                jichu_gongji: 1001,
                jichu_shuxing: 100,
                ..Default::default()
            },
            hostile: Default::default(),
            xinfa_config: Default::default(),
            buff: Default::default(),
            coefficient: Default::default(),
            value_set: Some("live-130".into()),
        }
    }

    #[test]
    fn direct_pofang_ten_percent_adds_102_guo() {
        let mut req = request();
        req.player.pofang_dengji = 400;
        req.coefficient.pofang_xishu = 1000.0;
        req.buff.pofang_pct = 10.0;
        // floor(409.6) + floor(102.4) = 511，合并取整会误得 512。
        assert_eq!(panel_stats(req).pofang_pct, 511.0 / 1024.0 * 100.0);
    }

    #[test]
    fn rating_bonus_precedes_conversion_and_flat_bonus() {
        let mut req = request();
        req.player.pofang_dengji = 333;
        req.coefficient.pofang_xishu = 1000.0;
        req.buff.pofang_dengji_pct = 10.0;
        req.buff.pofang_pct = 1.0;
        assert_eq!(panel_stats(req).pofang_pct, (374.0 + 10.0) / 1024.0 * 100.0);
    }

    #[test]
    fn panel_uses_engine_quantization_and_percentage_units() {
        let mut req = request();
        req.player.huixin_dengji = 250;
        req.player.pofang_dengji = 333;
        req.coefficient.huixin_xishu = 1000.0;
        req.coefficient.pofang_xishu = 1000.0;
        req.buff.huixin_pct = 5.0;
        req.buff.pofang_pct = 1.0;
        req.hostile.jianshang_bili = 10;
        let stats = panel_stats(req);
        assert!((stats.huixin_pct - 30.0).abs() < 0.0001);
        // 引擎截断语义：floor(333*1024/1000)=340 + floor(1*1024/100)=10 → 350。
        assert_eq!(stats.pofang_pct, 350.0 / 1024.0 * 100.0);
        assert_eq!(stats.jianshang_pct, 10);
    }

    #[test]
    fn single_skill_host_keeps_converted_attack_and_haste() {
        let (player, _, _, _, _) = into_core(request());
        assert_eq!(player.jiasu_dengji, 1234);
        assert_eq!(player.atk_with_buff(100.0, 12.5).total(), 1377);
    }

    #[test]
    fn derivative_host_requires_recomposition_for_converted_attributes() {
        assert!(
            compute_derivatives(request())
                .unwrap_err()
                .contains("重新合成配装")
        );
    }
}

/// 面板展示与伤害引擎共用换算常数、破防整数精度；不在前端重算。
pub fn panel_stats(req: CalculateRequest) -> jpcg_api::PanelStatsDTO {
    let (player, hostile, _, buff, coeff) = into_core(req);
    let pofang = player.pofang_with_buff(&coeff, &buff);
    jpcg_api::PanelStatsDTO {
        huixin_pct: (player.guo_huixin_with(&coeff) + buff.huixin_pct / 100.0) * 100.0,
        pofang_pct: pofang as f32 / 1024.0 * 100.0,
        jianshang_pct: hostile.jianshang_bili,
    }
}
