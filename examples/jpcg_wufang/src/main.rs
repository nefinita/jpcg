use jpcg_gpui::profile::{AppProfile, ManualPlayer, ManualTarget, TargetPreset};

/// 目标属性卡片上的预设。
///
/// 木桩预设来自用户提供的目标信息：内功防御 7.3%、化劲 47.5%。
/// 按 `live-50` 的换算系数反推，约等于内防等级 851、化劲等级 3094；
/// 木桩未提供御劲和攻击伤害减免，这里填 0。
static WUFANG_TARGET_PRESETS: [TargetPreset; 2] = [
    TargetPreset {
        label: "自身防御",
        target: ManualTarget {
            waigong_fangyu: 812,
            neigong_fangyu: 740,
            yujin_dengji: 214,
            huajin_dengji: 4514,
        },
    },
    TargetPreset {
        label: "木桩目标",
        target: ManualTarget {
            waigong_fangyu: 0,
            neigong_fangyu: 851,
            yujin_dengji: 0,
            huajin_dengji: 3094,
        },
    },
];

/// 无方独立客户端。界面组件复用 `jpcg_gpui`；第一版伤害页使用
/// 手动面板，初值来自玩家提供的 2026-12-23 角色属性截图：
/// 攻击力 10041、会心 2159、会效 38、破防 4132、加速 0；
/// 自身防御面板：外防 812、内防 740、御劲 214、化劲 4514。
const WUFANG_PROFILE: AppProfile = AppProfile {
    id: "wufang",
    xinfa_name: "无方",
    app_name: "无方PVP计算器",
    manual_player: Some(ManualPlayer {
        attack: 10041,
        huixin_dengji: 2159,
        huixin_xiaoguo: 38,
        pofang_dengji: 4132,
        jiasu_dengji: 0,
    }),
    manual_targets: &WUFANG_TARGET_PRESETS,
    gear_enabled: false,
    combo_enabled: false,
    derivatives_enabled: false,
    zhenyan_enabled: false,
};

fn main() -> anyhow::Result<()> {
    jpcg_gpui::run(WUFANG_PROFILE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_presets_include_self_and_training_dummy() {
        assert_eq!(WUFANG_PROFILE.manual_targets.len(), 2);
        assert_eq!(WUFANG_PROFILE.manual_targets[0].label, "自身防御");
        assert_eq!(WUFANG_PROFILE.manual_targets[0].target.waigong_fangyu, 812);
        assert_eq!(WUFANG_PROFILE.manual_targets[1].label, "木桩目标");
        assert_eq!(WUFANG_PROFILE.manual_targets[1].target.neigong_fangyu, 851);
        assert_eq!(WUFANG_PROFILE.manual_targets[1].target.huajin_dengji, 3094);
        assert_eq!(WUFANG_PROFILE.manual_targets[1].target.yujin_dengji, 0);
    }
}
