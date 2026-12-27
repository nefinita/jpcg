//! 通过桌面应用使用的 Rust 接口读取自定义心法。只做接入检查，不校准游戏数值。
use jpcg_api::{CalculateRequest, PlayerConfigDTO, TimelineRequestDTO};
use jpcg_combo::timeline_host;
use jpcg_core::host;

fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let usage = "用法：check_profession <心法ID> <值集ID> [技能ID 子ID]";
    let id = args.next().ok_or(usage)?;
    let value_set = args.next().ok_or(usage)?;
    let selection = match (args.next(), args.next(), args.next()) {
        (None, None, None) => None,
        (Some(skill), Some(sub), None) => Some((
            skill.parse::<u32>().map_err(|_| usage)?,
            sub.parse::<u32>().map_err(|_| usage)?,
        )),
        _ => return Err(usage.into()),
    };
    let summary = host::config::list_professions()
        .into_iter()
        .find(|s| s.value == id)
        .ok_or("心法未列出，请检查 JPCG_DATA_DIR 与 shuxing.toml")?;
    let data = host::skill::load_skill_data(id.clone())?;
    let values = host::values::resolve_value_set(Some(&value_set));
    if values.id != value_set
        || values.source != "data"
        || !values.available
        || data.version.as_ref().map(|v| v.level) != Some(values.level)
    {
        return Err("值集不可用、发生回退或与心法等级不匹配".into());
    }
    let coeff = values.coefficient.ok_or("值集没有可用系数")?;
    let bundle = timeline_host::load_combat_bundle(id.clone())?;
    if !bundle.combat.meta.profession.is_empty() && bundle.combat.meta.profession != id {
        return Err("combat.toml 的 meta.profession 与心法目录不一致".into());
    }
    let skill = data
        .skills
        .iter()
        .find(|s| selection.is_none_or(|key| key == (s.skill_id, s.sub_id)))
        .ok_or("找不到要验证的技能")?;
    let player = PlayerConfigDTO {
        jcsx: data.xinfa.xinfa_nom.clone(),
        jichu_gongji: 1000,
        ..Default::default()
    };
    let rows = host::calc::calculate(CalculateRequest {
        xinfa_config: data.xinfa.clone(),
        player: player.clone(),
        hostile: Default::default(),
        buff: Default::default(),
        coefficient: coeff.clone(),
        value_set: Some(value_set.clone()),
    })?;
    let request: TimelineRequestDTO = serde_json::from_value(serde_json::json!({
        "skills": [], "actions": [{
            "kind": "cast", "skill_id": skill.skill_id, "sub_id": skill.sub_id,
            "skill_name": skill.skill_name
        }],
        "player": player, "hostile": {}, "buff": {}, "coeff": coeff,
        "xinfa": data.xinfa, "value_set": value_set, "window": 30.0, "samples": 0
    }))
    .map_err(|error| error.to_string())?;
    let result = timeline_host::calculate_timeline_from_store(request)?;
    if rows.is_empty() || result.skipped_actions != 0 || result.steps.len() != 1 {
        return Err("未得到单技能结果或动作被跳过，请检查初始器形、形态与奇穴门控".into());
    }
    println!(
        "{} ({id}) / {value_set}，单技能 {} 条，{} 排轴成功，窗口伤害 {}",
        summary.label,
        rows.len(),
        skill.skill_name,
        result.total_damage
    );
    Ok(())
}
