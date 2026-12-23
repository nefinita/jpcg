// ============================================================================
// jpcg_core - JX3 PVP 计算核心库
// 提供剑网3 伤害计算的核心数据结构、配置加载与保存、以及计算入口。
// 该库作为底层 crate，被 jpcg_update、jpcg_app (Tauri) 等上层 crate 依赖。
// ============================================================================

pub mod engine;
pub use crate::engine as cal;
pub mod ffi;
pub mod host;
mod log;
mod store;
pub mod type_set;

/// 本 core 模块库版本（供宿主 UI 展示，与 FFI jpcg_core_version 一致）
pub const CORE_VERSION: &str = env!("CARGO_PKG_VERSION");

pub mod load_config {
    use crate::store::{SaveConfig, TomlConfig, load_config, load_save_config};

    pub fn default_load() -> SaveConfig {
        load_save_config()
    }

    pub fn load_for(profession: &str) -> SaveConfig {
        crate::store::load_save_config_for(profession)
    }

    pub fn show_config(profession: &str) -> TomlConfig {
        load_config(profession)
    }
}

pub mod save_config {
    use crate::store::save_config;
    use crate::type_set::{
        buff::BuffConfig, coefficient::CoefficientConfig, hostilepile::HostilepileConfig,
        player::PlayerConfig,
    };

    pub fn save(
        player: PlayerConfig,
        hostilepile: HostilepileConfig,
        xinfa: crate::type_set::xinfa::XinfaConfig,
        buff: BuffConfig,
        coefficient: CoefficientConfig,
        value_set: Option<String>,
    ) -> Result<(), String> {
        save_config(player, hostilepile, xinfa, buff, coefficient, value_set)
    }
}

pub mod combo_io {
    use crate::store;
    use crate::type_set::combo::ComboPreset;

    pub fn list_presets() -> Vec<String> {
        store::list_combo_presets()
    }

    pub fn load_preset(name: &str) -> Option<ComboPreset> {
        store::load_combo_preset(name)
    }

    pub fn save_preset(preset: &ComboPreset) -> Result<(), String> {
        store::save_combo_preset(preset)
    }

    pub fn delete_preset(name: &str) -> Result<(), String> {
        store::delete_combo_preset(name)
    }
}

pub mod config_io {
    use crate::store;

    pub fn export_config() -> Result<String, String> {
        store::export_config_toml()
    }

    pub fn export_config_for(profession: &str) -> Result<String, String> {
        store::export_config_toml_for(profession)
    }

    pub fn import_config(toml_str: &str) -> Result<(), String> {
        store::import_config_toml(toml_str)
    }
}

pub mod profession_list {
    use crate::type_set::xinfa::XinfaSummary;

    pub fn list_available() -> Vec<XinfaSummary> {
        crate::store::list_available_professions()
    }
}

pub mod skill_editor {
    use crate::store::{self, TomlConfig};
    use crate::type_set::skilltype::Skilltype;
    use crate::type_set::xinfa::{VersionInfo, XinfaConfig};

    pub fn load_skills(profession: &str) -> TomlConfig {
        store::load_config(profession)
    }

    /// 从本心法 TOML 严格读取显式属性规则，不使用历史规则或默认系数兜底。
    pub fn load_attribute_rules(profession: &str) -> Result<jpcg_api::AttributeRules, String> {
        store::load_attribute_rules(profession)
    }

    pub fn save_skills(
        profession: &str,
        xinfa: XinfaConfig,
        skills: Vec<Skilltype>,
        version: Option<VersionInfo>,
    ) -> Result<(), String> {
        let config = TomlConfig {
            xinfa,
            skill: skills,
            version,
            attributes: None, // 旧 Rust 编辑器入口由 store 保留现有规则。
        };
        store::save_skill_toml(profession, config)
    }
}

pub mod derivatives {
    use crate::engine as cal;
    use crate::type_set::{
        buff::BuffConfig, coefficient::CoefficientConfig, hostilepile::HostilepileConfig,
        player::PlayerConfig, skilltype::Skilltype, xinfa::XinfaConfig,
    };

    /// 固定面板偏导；已换算输入的转换结果视为常量，不能用来估算配装主属性收益。
    /// 装备敏感度应重新合成原属性后比较；host::calc::compute_derivatives 对此输入报错。
    pub fn compute_derivatives(
        player: &PlayerConfig,
        hostile: &HostilepileConfig,
        buff: &BuffConfig,
        coeff: &CoefficientConfig,
        xinfa: &XinfaConfig,
        skills: &[Skilltype],
    ) -> cal::derivatives::DerivativesOutput {
        cal::derivatives::compute_derivatives(player, hostile, buff, coeff, xinfa, skills)
    }
}

pub mod calculate {
    use std::io::Error;

    use crate::engine as cal;
    use crate::type_set::{
        buff::BuffConfig, coefficient::CoefficientConfig, hostilepile::HostilepileConfig,
        player::PlayerConfig, xinfa::XinfaConfig,
    };

    pub fn start(
        player: PlayerConfig,
        hostilepile: HostilepileConfig,
        xinfa: XinfaConfig,
    ) -> Result<Vec<cal::CalculateResult>, Error> {
        cal::start_calculation(player, hostilepile, xinfa)
    }

    pub fn start_with_config(
        player: PlayerConfig,
        hostilepile: HostilepileConfig,
        xinfa: XinfaConfig,
        buff: &BuffConfig,
        coeff: &CoefficientConfig,
    ) -> Result<Vec<cal::CalculateResult>, Error> {
        cal::start_calculation_with_config(player, hostilepile, xinfa, buff, coeff)
    }
}

/// 与现有 data 通道同源的宿主数据路径（不暴露存储实现）。
pub mod data_paths {
    pub use crate::store::paths::{data_root_writable, gear_dir};
}
