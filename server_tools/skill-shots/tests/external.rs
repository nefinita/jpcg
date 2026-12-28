use std::{fs, path::PathBuf, process::Command};

fn command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_skill-shots"));
    command.env_remove("JPCG_SKILL_SHOTS_DIR");
    command
}

#[test]
fn missing_input_does_not_create_the_source_directory() -> std::io::Result<()> {
    let root = scratch("missing");
    let result = command().env("JPCG_SKILL_SHOTS_DIR", &root).output()?;
    assert!(!result.status.success());
    assert!(!root.exists());
    assert!(String::from_utf8_lossy(&result.stderr).contains("找不到截图目录"));
    Ok(())
}

#[test]
fn empty_selection_preserves_previous_results() -> std::io::Result<()> {
    let dir = scratch("empty");
    fs::create_dir(&dir)?;
    let root = dir.join("素材");
    fs::create_dir_all(root.join("莫问"))?;
    let summary = dir.join("summary.json");
    fs::write(&summary, "existing")?;
    for only in ["莫问", "无方"] {
        let result = command()
            .env("JPCG_SKILL_SHOTS_DIR", dir.join("missing"))
            .arg(&root)
            .args(["--only", only, "--out"])
            .arg(&dir)
            .output()?;
        assert!(!result.status.success());
        assert!(String::from_utf8_lossy(&result.stderr).contains("未识别到任何图片"));
        assert_eq!(fs::read_to_string(&summary)?, "existing");
        assert!(!dir.join("莫问.json").exists());
    }
    fs::remove_dir_all(dir)
}

fn scratch(case: &str) -> PathBuf {
    std::env::temp_dir().join(format!("jpcg-skill-shots-{case}-{}", std::process::id()))
}
