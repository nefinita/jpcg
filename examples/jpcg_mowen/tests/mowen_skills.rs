use jpcg_core::type_set::combat::CombatData;

#[path = "../src/skills.rs"]
mod skills;

#[test]
fn rust_skills_preserve_legacy_instructions_except_tooltip_corrections() -> Result<(), String> {
    let parse = |s: &str| toml::from_str::<CombatData>(s).map_err(|e| e.to_string());
    let expand = |mut data: CombatData| {
        data.set_inline_skills(skills::skills().into_iter().map(Into::into).collect());
        Ok::<CombatData, String>(data)
    };
    let current_data = parse(include_str!("../../../data/mowen/combat.toml"))?;
    assert_eq!(current_data.module_name(), Some(skills::MODULE));
    let current = expand(current_data)?;
    let old = expand(parse(include_str!(
        "../../../crates/jpcg_core/tests/fixtures/mowen-skills-v1.toml"
    ))?)?;
    current.validate()?;
    assert_eq!(old.skill_combat_defs().len(), 32);
    assert_eq!(
        current.skill_combat_defs().len(),
        old.skill_combat_defs().len()
    );
    for (actual, mut expected) in current
        .skill_combat_defs()
        .iter()
        .zip(old.skill_combat_defs().iter().cloned())
    {
        // 剑·徵原图为 2 秒引导，每 0.5 秒一击。旧表误录为瞬发。
        if expected.skill_id == 14451 {
            expected.cast_time = Some(2.);
            expected.channel = Some(true);
            expected.channel_ticks = Some(4);
        }
        // 九衢闻曲只规定羽回一点。其余消耗、瞬发由施放时的曲风判定。
        match expected.skill_id {
            14064 | 14298 => expected.spend_all_qifeng = None,
            14065..=14067 => expected.qifeng_gain = None,
            14076 | 14093 => expected.requires_instrument = None,
            14230 => {
                expected.buff_id = Some("yangchun_active".into());

                expected.charges = Some(2);
                expected.recharge = Some(24.);
                expected.gcd_kind = Some(1);
                expected.on_cast.switch_qifeng = Some("yangchun".into());
            }
            14229 => {
                expected.buff_id = Some("gaoshan_active".into());

                expected.cooldown = Some(45.);
                expected.gcd_kind = Some(1);
                expected.on_cast.switch_qifeng = Some("gaoshan".into());
            }
            14072 => expected.cast_time = Some(2.5),
            14232 => {
                expected.cast_time = Some(2.5);
                expected.cooldown = Some(90.);
                expected.gcd_kind = Some(1);
                expected.on_cast.switch_qifeng = Some("pingsha".into());
            }
            30564 | 42529 => {
                expected.channel = Some(true);
                expected.channel_ticks = Some(3);
                if expected.skill_id == 30564 {
                    expected.cast_time = Some(2.25);
                } else {
                    expected.requires_instrument = None;
                    expected.on_cast.switch_instrument = Some("jian".into());
                }
            }
            _ => {}
        }
        assert_eq!(actual, &expected);
    }
    let missing = parse("skill_combat = 'missing_module'")?;
    assert_eq!(missing.module_name(), Some("missing_module"));
    assert!(missing.validate().is_err());
    Ok(())
}
