//! 莫问冻泉回归：宫/变宫添加商、角并刷新目标已有持续，只产生 DOT 跳、不造成直接伤害。

use jpcg_api::*;

#[path = "../src/runtime.rs"]
mod runtime;
#[path = "../src/skills.rs"]
mod skills;
mod support;
#[path = "../src/talents.rs"]
mod talents;

fn req(qixue: Vec<String>, actions: Vec<TimelineActionDTO>) -> TimelineRequestDTO {
    let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    unsafe { std::env::set_var("JPCG_DATA_DIR", &data) };
    let (skills, combat) = support::bundle().expect("bundle");
    TimelineRequestDTO {
        skills,
        forms: vec![],
        initial_instrument: None,
        initial_qifeng: String::new(),
        timed_buffs: vec![],
        qixue,
        miji: vec![],
        techniques: talents::passive(&combat.passive_skills)
            .map(|id| vec![id.into()])
            .unwrap_or_default(),
        actions,
        window: 20.0,
        player: PlayerConfigDTO::default(),
        hostile: HostileConfigDTO::default(),
        xinfa: XinfaConfigDTO::default(),
        buff: BuffConfigDTO::default(),
        coeff: CoefficientConfigDTO {
            pvp_global_jianshang: 0.9,
            ..Default::default()
        },
        value_set: None,
        combat: Some(combat),
        samples: 0,
        seed: None,
    }
}

fn cast(id: u32, sub: u32, name: &str) -> TimelineActionDTO {
    TimelineActionDTO::Cast {
        skill_id: id,
        sub_id: sub,
        skill_name: Some(name.into()),
        overrides: None,
    }
}

fn independent_dot_ticks(result: &TimelineResultDTO, name: &str) -> Vec<(f32, u32)> {
    result
        .events
        .iter()
        .filter_map(|event| match &event.kind {
            TimelineEventKindDTO::DotTick {
                skill_name, damage, ..
            } if skill_name == &format!("{name}·持续") => Some((event.time, *damage)),
            _ => None,
        })
        .collect()
}

fn cast_times(result: &TimelineResultDTO, name: &str) -> Vec<f32> {
    result
        .events
        .iter()
        .filter_map(|event| match &event.kind {
            TimelineEventKindDTO::Cast { skill_name, .. } if skill_name == name => Some(event.time),
            _ => None,
        })
        .collect()
}

fn assert_no_direct_damage_from_dots(result: &TimelineResultDTO, context: &str) {
    for event in &result.events {
        let damage_name = match &event.kind {
            TimelineEventKindDTO::AdditionalHit { skill_name, .. } => Some(skill_name.as_str()),
            TimelineEventKindDTO::Cast {
                skill_name, damage, ..
            } if *damage > 0 => Some(skill_name.as_str()),
            _ => None,
        };
        assert!(
            !matches!(damage_name, Some("商" | "角")),
            "{context}: 添加商、角不应产生直接伤害：{event:?}"
        );
    }
}

// 通过 GPUI 使用的 store 入口展开整组奇穴效果。
fn mowen_store_run(
    talents: &[&str],
    actions: Vec<TimelineActionDTO>,
) -> Result<TimelineResultDTO, String> {
    let mut r = req(talents.iter().map(|id| (*id).into()).collect(), actions);
    r.xinfa.profession = "mowen".into();
    r.window = 60.;
    r.player.jichu_gongji = 8438;
    jpcg_combo::timeline_host::calculate_timeline(r)
}

#[test]
fn triggered_dots_apply_once_or_refresh_as_described() -> Result<(), String> {
    let run = |talents, actions| {
        let mut r = req(talents, actions);
        r.window = 45.;
        r.player.jichu_gongji = 8438;
        jpcg_combo::timeline_host::calculate_timeline(r)
    };
    let ice = run(
        vec!["dongtian".into(), "dongquan".into()],
        vec![cast(14064, 14474, "宫")],
    )?;
    assert_eq!(independent_dot_ticks(&ice, "商").len(), 10);
    assert_eq!(independent_dot_ticks(&ice, "角").len(), 10);
    let tai = run(
        vec!["taichanglv".into()],
        vec![
            cast(30564, 0, "太常律"),
            cast(14229, 0, "高山流水曲"),
            cast(30564, 0, "太常律"),
        ],
    )?;
    assert!(!tai.steps[0].legal && tai.steps[2].legal);
    for name in ["商", "角"] {
        let dots = independent_dot_ticks(&tai, name);
        assert_eq!(dots.len(), 6);
        assert!(dots[0].0 < 4.);
    }
    Ok(())
}

#[test]
fn dongquan_extends_both_independent_dots_with_and_without_shuqu() -> Result<(), String> {
    for (id, sub, name) in [(14065, 14311, "商"), (14066, 14312, "角")] {
        for (shuqu, base, interval) in [(false, 6, 3.), (true, 9, 2.)] {
            let mut talents = vec!["dongtian"];
            if shuqu {
                talents.push("shuqu");
            }
            let before = mowen_store_run(&talents, vec![cast(id, sub, name)])?;
            assert_eq!(independent_dot_ticks(&before, name).len(), base);
            talents.push("dongquan");
            let after = mowen_store_run(&talents, vec![cast(id, sub, name)])?;
            let ticks = independent_dot_ticks(&after, name);
            assert_eq!(ticks.len(), base + 4, "{name} {talents:?}");
            for (i, (time, _)) in ticks.iter().enumerate() {
                assert!(
                    (time - (i + 1) as f32 * interval).abs() < 0.001,
                    "{name} {time}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn dongquan_both_gongs_are_instant_restore_three_and_apply_both_dots() -> Result<(), String> {
    for (id, sub, name) in [(14064, 14474, "宫"), (14298, 18860, "变宫")] {
        let gong = cast(id, sub, name);
        assert!(mowen_store_run(&["dongquan"], vec![gong.clone()]).is_err());
        let high = cast(14069, 0, "高山流水");
        let talents = ["dongtian", "dongquan"];
        let single = mowen_store_run(&talents, vec![high.clone(), gong.clone()])?;
        assert_eq!(single.skipped_actions, 0);
        let gong_time = *cast_times(&single, name).first().ok_or("缺少宫施放事件")?;
        for dot in ["商", "角"] {
            let ticks = independent_dot_ticks(&single, dot);
            assert_eq!(ticks.len(), 10, "{name} 未添加 {dot}");
            for (i, (time, _)) in ticks.iter().enumerate() {
                let expected = gong_time + (i + 1) as f32 * 3.;
                assert!(
                    (time - expected).abs() < 0.001,
                    "{name} {dot}: {time} != {expected}"
                );
            }
        }
        assert_no_direct_damage_from_dots(&single, name);

        let pair = mowen_store_run(&talents, vec![high.clone(), gong.clone(), gong.clone()])?;
        let times: Vec<_> = pair
            .events
            .iter()
            .filter_map(|e| match &e.kind {
                TimelineEventKindDTO::Cast {
                    skill_name,
                    start_time,
                    ..
                } if skill_name == name => {
                    assert_eq!(e.time, *start_time, "{name} 应为瞬发");
                    Some(*start_time)
                }
                _ => None,
            })
            .collect();
        assert_eq!(times, vec![0., 12.], "{name}");
        let refresh = times[1];
        for dot in ["商", "角"] {
            let ticks = independent_dot_ticks(&pair, dot);
            let kept = ticks
                .iter()
                .filter(|(time, _)| *time <= refresh + 1e-4)
                .count();
            assert_eq!(
                ticks.len(),
                kept + 10,
                "{name} {dot}: 第二次宫应刷掉旧持续并重排完整 10 跳"
            );
            let last = ticks.last().ok_or("缺少持续跳")?;
            assert!(
                (last.0 - (refresh + 30.)).abs() < 0.001,
                "{name} {dot}: 最后一跳 {} != {}",
                last.0,
                refresh + 30.
            );
            assert!(
                ticks
                    .iter()
                    .all(|(time, _)| *time <= refresh + 1e-4 || *time >= refresh + 3. - 1e-4),
                "{name} {dot}: 旧持续未来跳未截断"
            );
        }
        assert_no_direct_damage_from_dots(&pair, name);

        // 先用三次洞天耗空九点，回复后恰好只能再打一次洞天。
        let mut actions = vec![high];
        let dong = cast(14299, 18859, "变徵");
        actions.extend(vec![dong.clone(); 3]);
        actions.extend([gong, dong.clone(), dong]);
        let result = mowen_store_run(&talents, actions)?;
        assert!(result.steps[..6].iter().all(|s| s.legal), "{name}");
        assert!(
            result.steps[6].skipped_reason.contains("3 点曲风"),
            "{name}"
        );
    }
    Ok(())
}

#[test]
fn dongquan_gong_with_shuqu_adds_extended_both_dots() -> Result<(), String> {
    let talents = ["dongtian", "dongquan", "shuqu"];
    let high = cast(14069, 0, "高山流水");
    for (id, sub, name) in [(14064, 14474, "宫"), (14298, 18860, "变宫")] {
        let result = mowen_store_run(&talents, vec![high.clone(), cast(id, sub, name)])?;
        let gong_time = *cast_times(&result, name).first().ok_or("缺少宫施放事件")?;
        for dot in ["商", "角"] {
            let ticks = independent_dot_ticks(&result, dot);
            assert_eq!(ticks.len(), 13, "{name} {dot}");
            for (i, (time, _)) in ticks.iter().enumerate() {
                let expected = gong_time + (i + 1) as f32 * 2.;
                assert!(
                    (time - expected).abs() < 0.001,
                    "{name} {dot}: {time} != {expected}"
                );
            }
        }
        assert_no_direct_damage_from_dots(&result, name);
    }
    Ok(())
}

#[test]
fn dongquan_gong_refreshes_existing_skill_dot() -> Result<(), String> {
    let talents = ["dongtian", "dongquan"];
    for (dot_id, dot_sub, dot_name) in [(14065, 14311, "商"), (14066, 14312, "角")] {
        // 商/角先挂，宫随后刷掉目标身上已有的持续。
        let result = mowen_store_run(
            &talents,
            vec![cast(dot_id, dot_sub, dot_name), cast(14064, 14474, "宫")],
        )?;
        let gong = *cast_times(&result, "宫").first().ok_or("缺少宫施放事件")?;
        let ticks = independent_dot_ticks(&result, dot_name);
        assert_eq!(ticks.len(), 10, "{dot_name}: 宫应刷掉已有持续而不是叠加");
        assert!(
            (ticks[0].0 - (gong + 3.)).abs() < 0.001,
            "{dot_name}: 旧持续未来跳未截断 {:?}",
            ticks
        );
        assert!(
            (ticks[9].0 - (gong + 30.)).abs() < 0.001,
            "{dot_name}: 刷新后周期错误 {:?}",
            ticks
        );

        // 宫先挂，重新施放商/角也会刷掉宫添加的持续。
        let result = mowen_store_run(
            &talents,
            vec![cast(14064, 14474, "宫"), cast(dot_id, dot_sub, dot_name)],
        )?;
        let skill = *cast_times(&result, dot_name)
            .first()
            .ok_or("缺少商/角施放事件")?;
        let ticks = independent_dot_ticks(&result, dot_name);
        assert_eq!(ticks.len(), 10, "{dot_name}: 重新施放应刷掉宫添加的持续");
        assert!(
            (ticks[0].0 - (skill + 3.)).abs() < 0.001,
            "{dot_name}: 刷新后首跳错误 {:?}",
            ticks
        );
        assert!(
            (ticks[9].0 - (skill + 30.)).abs() < 0.001,
            "{dot_name}: 刷新后周期错误 {:?}",
            ticks
        );
    }
    Ok(())
}
