//! 旧版带后缀的心法文件必须能通过列表返回的 ID 原样加载和计算。
use jpcg_core::host::{calc, config, skill};
use std::{fs, process::Command};

#[test]
fn legacy_filename_roundtrip() -> Result<(), Box<dyn std::error::Error>> {
    const CHILD: &str = "JPCG_LEGACY_PROFESSION_CHILD";
    if std::env::var_os(CHILD).is_none() {
        let root = std::env::temp_dir().join(format!("jpcg-legacy-id-{}", std::process::id()));
        fs::create_dir(&root)?;
        let result = Command::new(std::env::current_exe()?)
            .args(["--exact", "legacy_filename_roundtrip"])
            .env(CHILD, "1")
            .env("JPCG_DATA_DIR", &root)
            .status();
        fs::remove_dir_all(root)?;
        assert!(result?.success());
        return Ok(());
    }

    let dir = std::path::PathBuf::from(std::env::var("JPCG_DATA_DIR")?).join("shuxing");
    fs::create_dir(&dir)?;
    for level in [50, 130] {
        fs::write(
            dir.join(format!("demo_{level}.toml")),
            format!(
                r#"
[version]
level = {level}
[xinfa]
xinfa_name = "合成心法{level}"
xinfa_nom = "根骨"
[[skill]]
skill_id = {level}
skill_name = "测试{level}"
base_damage1 = 100
base_damage2 = 100
"#
            ),
        )?;
    }
    fs::write(dir.join("_template.toml"), "")?;
    let listed = config::list_professions();
    assert_eq!(
        listed
            .iter()
            .map(|item| item.value.as_str())
            .collect::<Vec<_>>(),
        ["demo_130", "demo_50"]
    );
    for item in listed {
        let level = item.value.strip_prefix("demo_").ok_or("缺少后缀")?;
        let data = skill::load_skill_data(item.value.clone())?;
        assert_eq!(data.xinfa.profession, item.value);
        assert_eq!(data.version.ok_or("缺少版本")?.level.to_string(), level);
        assert_eq!(data.skills[0].skill_name, format!("测试{level}"));
        let rows = calc::calculate(jpcg_api::CalculateRequest {
            xinfa_config: data.xinfa,
            player: Default::default(),
            hostile: Default::default(),
            buff: Default::default(),
            coefficient: Default::default(),
            value_set: None,
        })?;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].skill_name, data.skills[0].skill_name);
    }
    fs::write(dir.join("demo.toml"), "[version]\nlevel = 50\n")?;
    assert_eq!(config::list_professions().len(), 3);
    fs::write(dir.join("demo.toml"), "[invalid")?;
    assert_eq!(config::list_professions().len(), 2);
    Ok(())
}
