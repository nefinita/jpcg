// ============================================================================
// config — 玩家配置读写
// 新保存路径为 <工作目录>/<心法ID>/saved_config.toml；根目录旧文件仅供兼容读取。
// ============================================================================

use crate::log::{info, warn};
use crate::type_set::buff::BuffConfig;
use crate::type_set::coefficient::CoefficientConfig;
use crate::type_set::{hostilepile, player, xinfa};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use super::toml::toml_input;

const CONFIG_FILE: &str = "saved_config.toml";

/// 持久化保存的配置（不含技能数据，技能数据从各自心法文件加载）
#[derive(Default, Debug, Serialize, Deserialize)]
pub struct SaveConfig {
    pub xinfa: xinfa::XinfaConfig,
    pub player: player::PlayerConfig,
    pub hostilepile: hostilepile::HostilepileConfig,
    #[serde(default)]
    pub buff: BuffConfig,
    #[serde(default)]
    pub coefficient: CoefficientConfig,
    #[serde(default)]
    pub value_set: Option<String>,
}

fn config_path(root: &Path, profession: &str) -> Result<PathBuf, String> {
    super::paths::validate_profession(profession)?;
    Ok(root.join(profession).join(CONFIG_FILE))
}

fn write_config(root: &Path, config: &SaveConfig) -> Result<PathBuf, String> {
    let path = config_path(root, &config.xinfa.profession)?;
    let directory = path
        .parent()
        .ok_or_else(|| "无法确定配置保存目录".to_string())?;
    std::fs::create_dir_all(directory)
        .map_err(|e| format!("创建心法配置目录失败（{}）：{e}", directory.display()))?;
    let content = config_to_toml(config)?;
    std::fs::write(&path, content)
        .map_err(|e| format!("保存配置失败（{}）：{e}", path.display()))?;
    Ok(path)
}

/// 将当前配置保存到 `<工作目录>/<心法ID>/saved_config.toml`。
pub fn save_config(
    player: player::PlayerConfig,
    hostilepile: hostilepile::HostilepileConfig,
    xinfa: xinfa::XinfaConfig,
    buff: BuffConfig,
    coefficient: CoefficientConfig,
    value_set: Option<String>,
) -> Result<(), String> {
    let config = SaveConfig {
        player,
        hostilepile,
        xinfa,
        buff,
        coefficient,
        value_set,
    };
    save_config_data(config)
}

pub fn save_config_data(config: SaveConfig) -> Result<(), String> {
    let root = std::env::current_dir().map_err(|e| format!("无法确定工作目录：{e}"))?;
    let path = write_config(&root, &config)?;
    info(&format!("配置已成功保存到 {}", path.display()));
    Ok(())
}

fn read_config(path: &Path) -> Option<SaveConfig> {
    let content = std::fs::read_to_string(path).ok()?;
    match toml::from_str(&content) {
        Ok(config) => Some(config),
        Err(error) => {
            warn(&format!(
                "已保存的配置无效（{}）：{error}，使用默认值。",
                path.display()
            ));
            None
        }
    }
}

/// 按心法加载独立配置，未找到或内容无效时返回默认值。
pub fn load_save_config_for(profession: &str) -> SaveConfig {
    let Some(root) = std::env::current_dir().ok() else {
        return SaveConfig::default();
    };
    let Ok(path) = config_path(&root, profession) else {
        return SaveConfig::default();
    };
    read_config(&path).unwrap_or_default()
}

/// 旧无参数接口仅读取根目录历史配置；新应用应使用 [`load_save_config_for`]。
pub fn load_save_config() -> SaveConfig {
    let content = match toml_input("saved_config") {
        Some(content) => content,
        None => {
            warn("未找到已保存的配置，使用默认值。");
            return SaveConfig::default();
        }
    };
    toml::from_str(&content).unwrap_or_else(|_| {
        warn("已保存的配置无效，使用默认值。");
        SaveConfig::default()
    })
}

pub fn config_to_toml(config: &SaveConfig) -> Result<String, String> {
    toml::to_string_pretty(config).map_err(|e| format!("序列化失败：{e}"))
}

/// 旧导出接口读取根目录历史配置。
pub fn export_config_toml() -> Result<String, String> {
    config_to_toml(&load_save_config())
}

/// 按心法导出独立配置，不写入磁盘。
pub fn export_config_toml_for(profession: &str) -> Result<String, String> {
    super::paths::validate_profession(profession)?;
    config_to_toml(&load_save_config_for(profession))
}

/// 导入配置并按其心法 ID 写入独立目录。
pub fn import_config_toml(toml_str: &str) -> Result<(), String> {
    let config: SaveConfig = toml::from_str(toml_str).map_err(|e| format!("解析配置失败：{e}"))?;
    let root = std::env::current_dir().map_err(|e| format!("无法确定工作目录：{e}"))?;
    write_config(&root, &config).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(profession: &str, attack: u32) -> SaveConfig {
        let mut config = SaveConfig::default();
        config.xinfa.profession = profession.into();
        config.player.jichu_gongji = attack;
        config
    }

    fn temp_root(tag: &str) -> Result<PathBuf, String> {
        let root = std::env::temp_dir().join(format!("jpcg-config-{tag}-{}", std::process::id()));
        if root.exists() {
            std::fs::remove_dir_all(&root).map_err(|e| e.to_string())?;
        }
        std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        Ok(root)
    }

    #[test]
    fn writes_and_reads_each_profession_independently() -> Result<(), String> {
        let root = temp_root("isolated")?;
        let mowen = write_config(&root, &config("mowen", 8438))?;
        let wufang = write_config(&root, &config("wufang", 10041))?;
        assert_eq!(mowen, root.join("mowen/saved_config.toml"));
        assert_eq!(wufang, root.join("wufang/saved_config.toml"));
        assert_eq!(
            read_config(&mowen).map(|c| c.player.jichu_gongji),
            Some(8438)
        );
        assert_eq!(
            read_config(&wufang).map(|c| c.player.jichu_gongji),
            Some(10041)
        );
        assert!(!root.join(CONFIG_FILE).exists());
        std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
        Ok(())
    }

    #[test]
    fn rejects_profession_path_traversal() -> Result<(), String> {
        let root = temp_root("validation")?;
        assert!(write_config(&root, &config("../wufang", 1)).is_err());
        assert!(write_config(&root, &config("", 1)).is_err());
        std::fs::remove_dir_all(root).map_err(|e| e.to_string())?;
        Ok(())
    }
}
