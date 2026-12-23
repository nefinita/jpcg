//! 产品/心法配置。桌面壳只依赖这里的元数据，不再写死莫问名称。

use jpcg_api::{HostileConfigDTO, PlayerConfigDTO};

/// 手动面板入口的初始值。`attack` 是面板最终攻击力，写入 engine 的
/// `jichu_gongji` 并通过 `zhuanhua_gongji=Some(0)` 禁用主属性二次换算。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManualPlayer {
    pub attack: u32,
    pub huixin_dengji: u32,
    pub huixin_xiaoguo: u32,
    pub pofang_dengji: u32,
    pub jiasu_dengji: u32,
}

impl ManualPlayer {
    pub fn to_player(self) -> PlayerConfigDTO {
        PlayerConfigDTO {
            jichu_gongji: self.attack,
            huixin_dengji: self.huixin_dengji,
            huixin_xiaoguo: self.huixin_xiaoguo,
            pofang_dengji: self.pofang_dengji,
            jiasu_dengji: self.jiasu_dengji,
            zhuanhua_gongji: Some(0),
            ..Default::default()
        }
    }
}

/// 目标栏可一键填入的防御数值。
/// 默认不自动覆盖目标，只在用户点击预设按钮时填入。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ManualTarget {
    pub waigong_fangyu: u32,
    pub neigong_fangyu: u32,
    pub yujin_dengji: u32,
    pub huajin_dengji: u32,
}

impl ManualTarget {
    pub fn apply(self, hostile: &mut HostileConfigDTO) {
        hostile.waigong_fangyu = self.waigong_fangyu;
        hostile.neigong_fangyu = self.neigong_fangyu;
        hostile.yujin_dengji = self.yujin_dengji;
        hostile.huajin_dengji = self.huajin_dengji;
    }
}

/// 目标卡片上的一个可点击预设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TargetPreset {
    pub label: &'static str,
    pub target: ManualTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppProfile {
    /// 数据目录和 combat 中的职业 ID，例如 `mowen`。
    pub id: &'static str,
    /// 心法显示名，例如 `莫问`。
    pub xinfa_name: &'static str,
    /// 应用窗口名，例如 `莫问PVP计算器`。
    pub app_name: &'static str,
    /// 有该值时不用配装，直接用面板数值进入伤害计算。
    pub manual_player: Option<ManualPlayer>,
    /// 目标属性卡片上的预设按钮；为空时不显示按钮。
    pub manual_targets: &'static [TargetPreset],
    pub gear_enabled: bool,
    pub combo_enabled: bool,
    pub derivatives_enabled: bool,
    pub zhenyan_enabled: bool,
}

impl AppProfile {
    pub fn import_error(self) -> String {
        format!("仅支持{}配置", self.xinfa_name)
    }

    pub fn session_file_name(self) -> String {
        format!("{}-session.json", self.id)
    }

    pub fn has_manual_player(self) -> bool {
        self.manual_player.is_some()
    }
}

pub const MOWEN_PROFILE: AppProfile = AppProfile {
    id: "mowen",
    xinfa_name: "莫问",
    app_name: "莫问PVP计算器",
    manual_player: None,
    manual_targets: &[],
    gear_enabled: true,
    combo_enabled: true,
    derivatives_enabled: true,
    zhenyan_enabled: true,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manual_panel_attack_is_final_and_never_reconverted() {
        let player = ManualPlayer {
            attack: 10041,
            huixin_dengji: 2159,
            huixin_xiaoguo: 38,
            pofang_dengji: 4132,
            jiasu_dengji: 0,
        }
        .to_player();
        assert_eq!(player.jichu_gongji, 10041);
        assert_eq!(player.zhuanhua_gongji, Some(0));
        assert_eq!(player.huixin_dengji, 2159);
        assert_eq!(player.huixin_xiaoguo, 38);
        assert_eq!(player.pofang_dengji, 4132);
    }

    #[test]
    fn manual_target_maps_all_four_panel_defenses() {
        let mut hostile = HostileConfigDTO {
            jianshang_bili: 7,
            ..Default::default()
        };
        ManualTarget {
            waigong_fangyu: 812,
            neigong_fangyu: 740,
            yujin_dengji: 214,
            huajin_dengji: 4514,
        }
        .apply(&mut hostile);
        assert_eq!(hostile.waigong_fangyu, 812);
        assert_eq!(hostile.neigong_fangyu, 740);
        assert_eq!(hostile.yujin_dengji, 214);
        assert_eq!(hostile.huajin_dengji, 4514);
        assert_eq!(hostile.jianshang_bili, 7);
    }
}
