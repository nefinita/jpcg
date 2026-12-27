//! 门派扫描只负责发现 ID。展示与计算按同一候选顺序读取首个存在的文件。

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::{
    paths,
    toml::{TomlConfig, read_config_strict_paths},
};
use crate::type_set::xinfa::XinfaSummary;

pub fn list_available_professions() -> Vec<XinfaSummary> {
    list_from_roots(&paths::data_roots())
}

fn summary(key: String, cfg: TomlConfig) -> XinfaSummary {
    let version = cfg.version.unwrap_or_default();
    XinfaSummary {
        value: key,
        label: cfg.xinfa.xinfa_name,
        nom: cfg.xinfa.xinfa_nom,
        version_label: version.label(),
        version,
    }
}

fn list_from_roots(roots: &[PathBuf]) -> Vec<XinfaSummary> {
    let mut ids: BTreeSet<String> = paths::profession_files_in_roots(roots)
        .into_iter()
        .map(|(id, _)| id)
        .collect();
    let mut aliases = BTreeMap::new();
    for root in roots {
        let Ok(entries) = std::fs::read_dir(root.join("shuxing")) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Some(stem) = path
                .file_name()
                .and_then(|s| s.to_str())
                .and_then(|s| s.strip_suffix(".toml"))
            else {
                continue;
            };
            let key = stem.split('_').next().unwrap_or(stem);
            if paths::validate_profession(key).is_err() {
                continue;
            }
            ids.insert(key.to_owned());
            if key != stem {
                aliases.entry(stem.to_owned()).or_insert(path);
            }
        }
    }
    ids.into_iter()
        .filter_map(|id| {
            let candidates = paths::shuxing_paths_in_roots(roots, &id).ok()?;
            match read_config_strict_paths(&candidates, &id) {
                Ok(Some(config)) => Some(summary(id, config)),
                Err(error) => {
                    // 列表接口不返回错误。隐藏损坏项，不能展示低优先级文件的版本。
                    crate::log::error(&error);
                    None
                }
                // 仅无精确文件时保留旧布局按前缀聚合历史版本的行为。
                Ok(None) => aliases
                    .iter()
                    .filter(|(stem, _)| stem.split('_').next() == Some(id.as_str()))
                    .filter_map(|(_, path)| {
                        let text = std::fs::read_to_string(path).ok()?;
                        Some(summary(id.clone(), toml::from_str(&text).ok()?))
                    })
                    .max_by_key(|s| (s.version.level, s.version.season, s.version.modified)),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("jpcg-prof-{}-{}", tag, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn list_merges_across_dirs_user_first() -> std::io::Result<()> {
        let resources = tmp("lp-res");
        let user = tmp("lp-user");
        std::fs::create_dir(resources.join("shuxing"))?;
        std::fs::create_dir(user.join("shuxing"))?;
        std::fs::write(
            resources.join("shuxing/mowen.toml"),
            "[xinfa]\nxinfa_name = \"莫问\"\nxinfa_nom = \"gengu\"\n",
        )
        .unwrap();
        std::fs::write(
            resources.join("shuxing/wanhua.toml"),
            "[xinfa]\nxinfa_name = \"万花\"\nxinfa_nom = \"gengu\"\n",
        )
        .unwrap();
        // 用户目录只有 mowen（模拟“保存单个心法”）
        std::fs::write(
            user.join("shuxing/mowen.toml"),
            "[xinfa]\nxinfa_name = \"莫问改\"\nxinfa_nom = \"gengu\"\n",
        )
        .unwrap();

        let list = list_from_roots(&[user.clone(), resources.clone()]);
        let mut values: Vec<String> = list.iter().map(|s| s.value.clone()).collect();
        values.sort();
        // 跨目录并集：保存单个心法后其他心法仍在
        assert_eq!(values, vec!["mowen", "wanhua"]);
        // 同文件名用户覆盖优先
        assert_eq!(
            list.iter().find(|s| s.value == "mowen").unwrap().label,
            "莫问改"
        );

        let _ = std::fs::remove_dir_all(&resources);
        let _ = std::fs::remove_dir_all(&user);
        Ok(())
    }

    #[test]
    fn canonical_professions_override_legacy_and_form_a_union() {
        let root = tmp("canonical-union");
        let legacy = root.join("shuxing");
        std::fs::create_dir_all(root.join("mowen")).unwrap();
        std::fs::create_dir_all(&legacy).unwrap();
        std::fs::write(
            root.join("mowen/shuxing.toml"),
            "[xinfa]\nxinfa_name = \"莫问新布局\"\nxinfa_nom = \"gengu\"\n",
        )
        .unwrap();
        std::fs::write(
            legacy.join("mowen.toml"),
            "[xinfa]\nxinfa_name = \"莫问旧布局\"\nxinfa_nom = \"gengu\"\n",
        )
        .unwrap();
        std::fs::write(
            legacy.join("badao.toml"),
            "[xinfa]\nxinfa_name = \"刀宗旧布局\"\nxinfa_nom = \"liliang\"\n",
        )
        .unwrap();

        let list = list_from_roots(std::slice::from_ref(&root));
        assert_eq!(
            list.iter()
                .map(|item| item.value.as_str())
                .collect::<Vec<_>>(),
            vec!["badao", "mowen"]
        );
        assert_eq!(
            list.iter()
                .find(|item| item.value == "mowen")
                .unwrap()
                .label,
            "莫问新布局"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn legacy_versions_do_not_mask_an_exact_file() -> std::io::Result<()> {
        let root = tmp("aliases");
        let legacy = root.join("shuxing");
        std::fs::create_dir(&legacy)?;
        let roots = std::slice::from_ref(&root);
        for level in [50, 130] {
            std::fs::write(
                legacy.join(format!("demo_{level}.toml")),
                format!("[version]\nlevel = {level}\n"),
            )?;
        }
        assert_eq!(list_from_roots(roots)[0].version.level, 130);
        std::fs::write(legacy.join("demo.toml"), "[version]\nlevel = 50\n")?;
        assert_eq!(list_from_roots(roots)[0].version.level, 50);
        std::fs::write(legacy.join("demo.toml"), "[invalid")?;
        assert!(list_from_roots(roots).is_empty());
        std::fs::remove_dir_all(root)
    }

    #[test]
    fn user_legacy_precedes_bundle_for_listing_skills_and_rules()
    -> Result<(), Box<dyn std::error::Error>> {
        let root = tmp("cross-layout");
        let roots = [root.join("user"), root.join("bundle")];
        std::fs::create_dir_all(roots[0].join("shuxing"))?;
        std::fs::create_dir_all(roots[1].join("demo"))?;
        let legacy = roots[0].join("shuxing/demo.toml");
        let bundled = roots[1].join("demo/shuxing.toml");
        let fixture = r#"
[xinfa]
xinfa_name = "示例"
xinfa_nom = "根骨"
[version]
level = 50
[[skill]]
skill_name = "新技能"
[attributes]
level = 50
id = "fixture"
value_set = "test-50"
source = "synthetic"
main_stat = "gengu"
damage_kind = "lunar"
qixue_multiplier = { numerator = 1, denominator = 1 }
conversions = [{from = "gengu", to = "gongji_extra", numerator = 1, denominator = 1}]
"#;
        std::fs::write(bundled, fixture)?;
        let paths = paths::shuxing_paths_in_roots(&roots, "demo")?;
        let read = || read_config_strict_paths(&paths, "demo");
        let rules = || super::super::toml::load_attribute_rules_from_paths(&paths, "demo");
        let old = fixture
            .split("[attributes]")
            .next()
            .ok_or("fixture")?
            .replace("50", "130")
            .replace("新技能", "旧技能");
        std::fs::write(&legacy, &old)?;
        assert_eq!(list_from_roots(&roots)[0].version.level, 130);
        assert_eq!(read()?.ok_or("缺少旧配置")?.skill[0].skill_name, "旧技能");
        assert!(matches!(rules(), Err(e) if e.contains("缺少 [attributes]")));
        assert_eq!(std::fs::read_to_string(&legacy)?, old);
        std::fs::write(&legacy, "[invalid")?;
        assert!(list_from_roots(&roots).is_empty());
        assert!(read().is_err() && rules().is_err());
        std::fs::remove_file(&legacy)?;
        assert_eq!(list_from_roots(&roots)[0].version.level, 50);
        assert_eq!(read()?.ok_or("缺少随包配置")?.skill[0].skill_name, "新技能");
        assert_eq!(rules()?.id, "fixture");
        std::fs::remove_dir_all(root)?;
        Ok(())
    }
}
