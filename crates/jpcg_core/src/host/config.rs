// ============================================================================
// host::config — 玩家配置读写与门派列表入口
// ============================================================================

use jpcg_api::{
    BuffConfigDTO, CoefficientConfigDTO, ConfigDataDTO, HostileConfigDTO, PlayerConfigDTO,
    XinfaConfigDTO, XinfaSummaryDTO,
};

use crate::store;

fn into_save_config(
    player: PlayerConfigDTO,
    hostilepile: HostileConfigDTO,
    xinfa: XinfaConfigDTO,
    buff: BuffConfigDTO,
    coefficient: CoefficientConfigDTO,
    value_set: Option<String>,
) -> store::SaveConfig {
    let mut xinfa_core = crate::type_set::xinfa::XinfaConfig::new(
        xinfa.profession,
        xinfa.xinfa_name,
        xinfa.xinfa_nom,
        xinfa.atk_up,
        xinfa.pofang_up,
        xinfa.huixin_up,
    );
    xinfa_core.gcd_base = xinfa.gcd_base;
    store::SaveConfig {
        player: player.into(),
        hostilepile: crate::type_set::hostilepile::HostilepileConfig {
            waigong_fangyu: hostilepile.waigong_fangyu,
            neigong_fangyu: hostilepile.neigong_fangyu,
            yujin_dengji: hostilepile.yujin_dengji,
            huajin_dengji: hostilepile.huajin_dengji,
            jianshang_bili: hostilepile.jianshang_bili,
            target_hp: hostilepile.target_hp,
            max_hp: hostilepile.max_hp,
            current_hp: hostilepile.current_hp,
        },
        xinfa: xinfa_core,
        buff: crate::type_set::buff::BuffConfig {
            base_atk_pct: buff.base_atk_pct,
            huixin_pct: buff.huixin_pct,
            huixiao_pct: buff.huixiao_pct,
            pofang_dengji_pct: buff.pofang_dengji_pct,
            pofang_pct: buff.pofang_pct,
            wushi_fangyu_pct: buff.wushi_fangyu_pct,
            shanghai_pct: buff.shanghai_pct,
            mode_is_point: buff.mode_is_point,
        },
        coefficient: crate::type_set::coefficient::CoefficientConfig {
            pofang_xishu: coefficient.pofang_xishu,
            huixin_xishu: coefficient.huixin_xishu,
            huixiao_xishu: coefficient.huixiao_xishu,
            yujin_xishu: coefficient.yujin_xishu,
            yuhui_xishu: coefficient.yuhui_xishu,
            huajin_xishu: coefficient.huajin_xishu,
            fangyu_xishu: coefficient.fangyu_xishu,
            pvp_global_jianshang: coefficient.pvp_global_jianshang,
            jiasu_xishu: coefficient.jiasu_xishu,
        },
        value_set,
    }
}

/// 保存到 `<工作目录>/<心法ID>/saved_config.toml`。
pub fn save_config(
    player: PlayerConfigDTO,
    hostilepile: HostileConfigDTO,
    xinfa: XinfaConfigDTO,
    buff: BuffConfigDTO,
    coefficient: CoefficientConfigDTO,
    value_set: Option<String>,
) -> Result<(), String> {
    store::config::save_config_data(into_save_config(
        player,
        hostilepile,
        xinfa,
        buff,
        coefficient,
        value_set,
    ))
}

/// 直接导出传入配置，不读取或覆盖磁盘存档。
pub fn export_config(config: ConfigDataDTO) -> Result<String, String> {
    store::config::config_to_toml(&into_save_config(
        config.player,
        config.hostile,
        config.xinfa_config,
        config.buff,
        config.coefficient,
        config.value_set,
    ))
}

fn from_saved(saved: store::SaveConfig) -> ConfigDataDTO {
    ConfigDataDTO {
        player: saved.player.into(),
        hostile: HostileConfigDTO {
            waigong_fangyu: saved.hostilepile.waigong_fangyu,
            neigong_fangyu: saved.hostilepile.neigong_fangyu,
            yujin_dengji: saved.hostilepile.yujin_dengji,
            huajin_dengji: saved.hostilepile.huajin_dengji,
            jianshang_bili: saved.hostilepile.jianshang_bili,
            target_hp: saved.hostilepile.target_hp,
            max_hp: saved.hostilepile.max_hp,
            current_hp: saved.hostilepile.current_hp,
        },
        xinfa_config: XinfaConfigDTO {
            profession: saved.xinfa.profession,
            xinfa_name: saved.xinfa.xinfa_name,
            xinfa_nom: saved.xinfa.xinfa_nom,
            atk_up: saved.xinfa.atk_up,
            pofang_up: saved.xinfa.pofang_up,
            huixin_up: saved.xinfa.huixin_up,
            gcd_base: saved.xinfa.gcd_base,
        },
        buff: BuffConfigDTO {
            base_atk_pct: saved.buff.base_atk_pct,
            huixin_pct: saved.buff.huixin_pct,
            huixiao_pct: saved.buff.huixiao_pct,
            pofang_dengji_pct: saved.buff.pofang_dengji_pct,
            pofang_pct: saved.buff.pofang_pct,
            wushi_fangyu_pct: saved.buff.wushi_fangyu_pct,
            shanghai_pct: saved.buff.shanghai_pct,
            mode_is_point: saved.buff.mode_is_point,
        },
        coefficient: CoefficientConfigDTO {
            pofang_xishu: saved.coefficient.pofang_xishu,
            huixin_xishu: saved.coefficient.huixin_xishu,
            huixiao_xishu: saved.coefficient.huixiao_xishu,
            yujin_xishu: saved.coefficient.yujin_xishu,
            yuhui_xishu: saved.coefficient.yuhui_xishu,
            huajin_xishu: saved.coefficient.huajin_xishu,
            fangyu_xishu: saved.coefficient.fangyu_xishu,
            pvp_global_jianshang: saved.coefficient.pvp_global_jianshang,
            jiasu_xishu: saved.coefficient.jiasu_xishu,
        },
        value_set: saved.value_set,
    }
}

/// 旧无参数接口仅读取根目录历史配置。
pub fn load_config() -> ConfigDataDTO {
    from_saved(store::load_save_config())
}

/// 按心法读取独立配置。
pub fn load_config_for(profession: &str) -> ConfigDataDTO {
    from_saved(store::load_save_config_for(profession))
}

pub fn list_professions() -> Vec<XinfaSummaryDTO> {
    store::list_available_professions()
        .into_iter()
        .map(Into::into)
        .collect()
}
