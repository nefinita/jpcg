pub fn install() {
    jpcg_combo::runtime::install_json_handler(crate::runtime::call, crate::runtime::free);
}

pub fn bundle() -> Result<(Vec<jpcg_api::SkillPoolItemDTO>, jpcg_api::CombatDataDTO), String> {
    install();
    let mut data = jpcg_core::host::combat::load_combat_source("mowen")?;
    match data.module_name() {
        Some(crate::skills::MODULE) => data.set_inline_skills(
            crate::skills::skills()
                .into_iter()
                .map(Into::into)
                .collect(),
        ),
        Some(module) => return Err(format!("未知莫问技能定义 {module}")),
        None => {}
    }
    data.validate()?;
    jpcg_core::host::combat::load_combat_with_skills_data("mowen", data)
}
