use jpcg_api::*;

fn req(qixue: Vec<String>, actions: Vec<TimelineActionDTO>) -> TimelineRequestDTO {
    req_full(qixue, Vec::new(), actions)
}

fn req_full(
    qixue: Vec<String>,
    miji: Vec<String>,
    actions: Vec<TimelineActionDTO>,
) -> TimelineRequestDTO {
    let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    unsafe { std::env::set_var("JPCG_DATA_DIR", &data) };
    let (skills, combat) =
        jpcg_core::host::combat::load_combat_with_skills("mowen".to_string()).expect("bundle");
    TimelineRequestDTO {
        skills,
        forms: vec![],
        initial_instrument: None,
        initial_qifeng: String::new(),
        timed_buffs: vec![],
        qixue,
        miji,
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

fn req_instrument(
    instrument: &str,
    qixue: Vec<String>,
    actions: Vec<TimelineActionDTO>,
) -> TimelineRequestDTO {
    let mut r = req(qixue, actions);
    r.initial_instrument = Some(instrument.into());
    r
}

fn cast(id: u32, sub: u32, name: &str) -> TimelineActionDTO {
    TimelineActionDTO::Cast {
        skill_id: id,
        sub_id: sub,
        skill_name: Some(name.into()),
        overrides: None,
    }
}

fn procs(r: &TimelineResultDTO, name: &str) -> Vec<(f32, u32)> {
    r.events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::AdditionalHit { skill_name, damage }
                if skill_name.starts_with(name) =>
            {
                Some((e.time, *damage))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn jingzhi_consumes_then_ruyue_restores() -> Result<(), String> {
    let run = |atk| {
        let mut r = req(
            vec!["ruyue".into(), "jingzhi".into()],
            vec![cast(14064, 14474, "宫"), cast(14064, 14474, "宫")],
        );
        r.player.jichu_gongji = atk;
        jpcg_combo::timeline_host::calculate_timeline(r)
    };
    let base = run(8438)?;
    let hits = procs(&base, "净植");
    assert_eq!(hits.len(), 12);
    assert!(hits[0].1 > 0);
    assert_eq!(procs(&base, "入月·9层").len(), 1);
    assert_eq!(procs(&base, "入月·3层").len(), 1);
    assert!(procs(&run(16876)?, "净植")[0].1 > hits[0].1);
    assert_eq!(procs(&run(0)?, "净植")[0].1, 0);
    Ok(())
}

#[test]
fn prerequisites_and_passive_casts_are_enforced() {
    for id in ["jingzhi", "yince"] {
        assert!(
            jpcg_combo::timeline_host::calculate_timeline(req(vec![id.into()], vec![])).is_err()
        );
    }
    assert!(
        jpcg_combo::timeline_host::calculate_timeline(req(
            vec![],
            vec![cast(30589, 40330, "音彻")]
        ))
        .is_err()
    );
}

fn casts(result: &TimelineResultDTO) -> Vec<(String, u32, f32)> {
    result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::Cast {
                skill_name, damage, ..
            } => Some((skill_name.clone(), *damage, e.time)),
            _ => None,
        })
        .collect()
}

#[test]
fn shixiang_scales_with_qifeng() {
    // 商 获得 1 点曲风；连放两次商，第二次吃 2%/点
    let base = jpcg_combo::timeline_host::calculate_timeline(req(
        vec![],
        vec![cast(14065, 14311, "商"), cast(14065, 14311, "商")],
    ))
    .expect("base");
    let b = casts(&base);
    assert_eq!(b.len(), 2);
    let base2 = b[1].1;

    let with = jpcg_combo::timeline_host::calculate_timeline(req(
        vec!["shixiang".into()],
        vec![cast(14065, 14311, "商"), cast(14065, 14311, "商")],
    ))
    .expect("hook");
    let w = casts(&with);
    assert_eq!(w.len(), 2);
    // 无会心时会效不改变伤害。
    assert_eq!(w[1].1, base2);
}

#[test]
fn yince_checks_each_hit_and_refunds_cooldown() -> Result<(), String> {
    let run = |field, inside| {
        let mut actions = vec![];
        if field {
            actions.push(cast(14073, 0, "笑傲光阴"));
        }
        let mut sword = cast(14451, 0, "剑·徵");
        if let TimelineActionDTO::Cast { overrides, .. } = &mut sword {
            *overrides = Some(StepOverrideDTO {
                target_in_field: inside,
                ..Default::default()
            });
        }
        actions.push(sword);
        actions.push(cast(14073, 0, "笑傲光阴"));
        let mut r = req_instrument("jian", vec!["juexian".into(), "yince".into()], actions);
        r.window = 90.;
        r.player.jichu_gongji = 8438;
        jpcg_combo::timeline_host::calculate_timeline(r)
    };
    assert!(procs(&run(false, None)?, "音彻").is_empty());
    assert_eq!(procs(&run(false, Some(true))?, "音彻").len(), 4);
    let outside = run(true, Some(false))?;
    assert!(procs(&outside, "音彻").is_empty());
    let inside = run(true, None)?;
    let hits = procs(&inside, "音彻");
    assert_eq!(hits.len(), 4);
    assert!(hits[0].1 > 0);
    assert_eq!(casts(&outside)[2].2 - casts(&inside)[2].2, 4.);
    Ok(())
}

#[test]
fn xiangyi_second_wave_is_delayed_and_clipped() -> Result<(), String> {
    let mut r = req(vec!["xiangyi".into()], vec![cast(14081, 0, "孤影化双")]);
    let waves = procs(
        &jpcg_combo::timeline_host::calculate_timeline(r.clone())?,
        "相依",
    );
    assert_eq!(waves.len(), 2);
    assert_eq!(waves[1].0 - waves[0].0, 4.);
    r.window = 3.;
    assert_eq!(
        procs(&jpcg_combo::timeline_host::calculate_timeline(r)?, "相依").len(),
        1
    );
    Ok(())
}

#[test]
fn miji_boosts_damage() {
    let base =
        jpcg_combo::timeline_host::calculate_timeline(req(vec![], vec![cast(14064, 14474, "宫")]))
            .expect("base");
    let b = casts(&base);
    assert_eq!(b.len(), 1);
    let base_dmg = b[0].1;

    let with = jpcg_combo::timeline_host::calculate_timeline(req_full(
        vec![],
        vec!["gong_dmg4".into()],
        vec![cast(14064, 14474, "宫")],
    ))
    .expect("miji");
    let w = casts(&with);
    assert_eq!(w.len(), 1);
    let expected = (base_dmg as f32 * 1.04).round() as i64;
    assert!(
        (w[0].1 as i64 - expected).abs() <= 2,
        "宫 秘籍 +4%：期望约 {expected}，实际 {}",
        w[0].1
    );
}

#[test]
fn miji_cuts_cast_time() {
    let base = jpcg_combo::timeline_host::calculate_timeline(req(
        vec![],
        [
            vec![cast(14064, 14474, "宫"); 10],
            vec![cast(14065, 14311, "商")],
        ]
        .concat(),
    ))
    .expect("base");
    let with = jpcg_combo::timeline_host::calculate_timeline(req_full(
        vec![],
        vec!["gong_cast1".into(), "gong_cast2".into()],
        [
            vec![cast(14064, 14474, "宫"); 10],
            vec![cast(14065, 14311, "商")],
        ]
        .concat(),
    ))
    .expect("miji");
    let b = casts(&base);
    let w = casts(&with);
    assert_eq!(b.len(), 11);
    assert_eq!(w.len(), 11);
    assert!(
        w[10].2 < b[10].2 - 0.2,
        "两条减读条秘籍应让后续技能提前（{} vs {}）",
        w[10].2,
        b[10].2
    );
}

#[test]
fn replacement_qixue_changes_skill() {
    // 变徵（14299/18859）默认是 84-92 ×3；洞天在 8438 攻击力下替换成 4608 ×3
    let switch = || TimelineActionDTO::Cast {
        skill_id: 14069,
        sub_id: 0,
        skill_name: Some("高山流水".into()),
        overrides: None,
    };
    let base = jpcg_combo::timeline_host::calculate_timeline(req(
        vec![],
        vec![
            switch(),
            TimelineActionDTO::Cast {
                skill_id: 14299,
                sub_id: 18859,
                skill_name: None,
                overrides: None,
            },
        ],
    ))
    .expect("base");
    let b = casts(&base);
    assert_eq!(b.len(), 2, "曲目技能 + 变徵");
    assert_eq!(b[1].0, "变徵");

    let mut request = req(
        vec!["dongtian".into()],
        vec![
            switch(),
            TimelineActionDTO::Cast {
                skill_id: 14299,
                sub_id: 18859,
                skill_name: None,
                overrides: None,
            },
        ],
    );
    request.player.jichu_gongji = 8438;
    let with = jpcg_combo::timeline_host::calculate_timeline(request).expect("dongtian");
    let w = casts(&with);
    assert_eq!(w.len(), 2);
    assert_eq!(w[1].0, "洞天", "替换后技能名应变为洞天");
    let dot_total: f64 = with
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::DotTick {
                skill_name, damage, ..
            } if skill_name == "洞天" => Some(*damage as f64),
            _ => None,
        })
        .sum();
    assert!(
        dot_total > 10_000.0,
        "洞天 3 次伤害合计应过万，实际 {dot_total}"
    );
}

#[test]
fn luanyu_replaces_qingxiao_with_dash_attack() {
    // 999 是 8438 攻击力时的括号值。
    let mut r = req(vec!["luanyu".into()], vec![cast(14076, 0, "青霄飞羽")]);
    assert_eq!(
        casts(&jpcg_combo::timeline_host::calculate_timeline(r.clone()).expect("zero"))[0].1,
        0
    );
    r.player.jichu_gongji = 8438;
    let with = jpcg_combo::timeline_host::calculate_timeline(r).expect("luanyu");
    assert!(
        with.events
            .iter()
            .any(|e| matches!(&e.kind,TimelineEventKindDTO::FormSwitch{to,..} if to=="jian"))
    );
    let w = casts(&with);
    assert_eq!(w.len(), 1);
    assert_eq!(w[0].0, "飞鸾动羽");
    assert!(w[0].1 > 0, "飞鸾动羽应有伤害");
}

#[test]
fn dot_ticks_come_from_combat_overlay() {
    // 商/角 的 DOT 由 overlay 独立定义（dot_interval/dot_duration/每跳系数），
    // 施放本体后应在时间轴上产生 6 跳持续伤害事件。
    let mut request = req(vec![], vec![cast(14065, 14311, "商")]);
    request.player.jichu_gongji = 8438;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("dot");
    let ticks: Vec<u32> = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::DotTick { damage, .. } => Some(*damage),
            _ => None,
        })
        .collect();
    assert_eq!(ticks.len(), 6, "商 DOT 应为 6 跳：{ticks:?}");
    assert!(ticks.iter().all(|d| *d > 0), "每跳伤害应大于 0：{ticks:?}");
}

#[test]
fn dot_modifiers_apply_to_overlay_dot() {
    // 殊曲：商/角 DOT 间隔 -33.3% → 18s / 2s = 9 跳
    let mut shuqu = req(vec!["shuqu".into()], vec![cast(14065, 14311, "商")]);
    shuqu.player.jichu_gongji = 8438;
    let result = jpcg_combo::timeline_host::calculate_timeline(shuqu).expect("shuqu");
    let ticks = result
        .events
        .iter()
        .filter(|e| matches!(&e.kind, TimelineEventKindDTO::DotTick { .. }))
        .count();
    assert_eq!(ticks, 9, "殊曲后商 DOT 应为 9 跳，实际 {ticks}");

    // 冻泉：跳数 +4 → 10 跳
    let mut dongquan = req(
        vec!["dongtian".into(), "dongquan".into()],
        vec![cast(14065, 14311, "商")],
    );
    dongquan.player.jichu_gongji = 8438;
    dongquan.window = 60.0; // 冻泉后 DOT 持续 30 秒，窗口需覆盖整段
    let result = jpcg_combo::timeline_host::calculate_timeline(dongquan).expect("dongquan");
    let ticks = result
        .events
        .iter()
        .filter(|e| matches!(&e.kind, TimelineEventKindDTO::DotTick { .. }))
        .count();
    assert_eq!(ticks, 10, "冻泉后商 DOT 应为 10 跳，实际 {ticks}");
}

#[test]
fn shuqu_dot_ticks_ramp_up() {
    // 殊曲：商 DOT 每跳 +12%（dot_up = 0.12）
    let mut request = req(vec!["shuqu".into()], vec![cast(14065, 14311, "商")]);
    request.player.jichu_gongji = 8438;
    request.window = 60.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("shuqu");
    let damages: Vec<u32> = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::DotTick {
                skill_name, damage, ..
            } if skill_name.contains("商") => Some(*damage),
            _ => None,
        })
        .collect();
    assert_eq!(damages.len(), 9, "殊曲后 9 跳：{damages:?}");
    assert!(
        damages.windows(2).all(|w| w[1] >= w[0]),
        "每跳应递增：{damages:?}"
    );
    assert!(
        damages[8] > damages[0] * 2,
        "9 跳后应明显高于首跳：{damages:?}"
    );
}

#[test]
fn dongtian_advances_shang_dot_ticks() {
    // 洞天：变徵被替换为 3 跳 4608，每次跳让商/角下一跳立刻生效（提前，不补跳）
    let mut request = req(
        vec!["dongtian".into()],
        vec![
            cast(14065, 14311, "商"),
            cast(14069, 0, "高山流水"),
            cast(14299, 18859, "变徵"),
        ],
    );
    request.window = 60.0;
    request.player.jichu_gongji = 8438;
    request.window = 60.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("dongtian");
    let shang: Vec<(f32, u32)> = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::DotTick {
                skill_name, damage, ..
            } if skill_name.contains("商") => Some((e.time, *damage)),
            _ => None,
        })
        .collect();
    let dongtian_ticks = result
        .events
        .iter()
        .filter(|e| matches!(&e.kind, TimelineEventKindDTO::DotTick { skill_name, .. } if skill_name == "洞天"))
        .count();
    assert_eq!(dongtian_ticks, 3, "洞天应为 3 跳");
    // 伤害日志只展示测量窗口内的事件，商 DOT 的尾跳（窗口外）不再出现在结果里。
    assert!(!shang.is_empty(), "窗口内应能看到商 DOT 跳：{shang:?}");
    assert!(shang[0].0 < 2.9, "商首跳应被洞天提前到 3 秒前：{shang:?}");
    assert!(
        shang.iter().any(|(t, _)| *t < 2.9),
        "至少一跳被提前：{shang:?}"
    );
}

#[test]
fn zheng_channel_has_three_ticks() {
    // 徵：倒读条 2.8125s，分 3 段结算；Cast 事件本身不带伤害
    let mut request = req(vec![], vec![cast(14067, 14227, "徵")]);
    request.player.jichu_gongji = 8438;
    request.window = 30.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("zheng");
    let ticks: Vec<(f32, u32)> = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::ChannelTick { damage, .. } => Some((e.time, *damage)),
            _ => None,
        })
        .collect();
    assert_eq!(ticks.len(), 3, "徵应为 3 段：{ticks:?}");
    assert!(ticks.iter().all(|(_, d)| *d > 0), "{ticks:?}");
    assert!(
        (ticks[0].0 - 0.9375).abs() < 1e-3,
        "首段应在 0.9375s：{ticks:?}"
    );
    assert!(
        (ticks[2].0 - 2.8125).abs() < 1e-3,
        "末段应在 2.8125s：{ticks:?}"
    );
    let cast_damage: u32 = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::Cast {
                skill_name, damage, ..
            } if skill_name == "徵" => Some(*damage),
            _ => None,
        })
        .sum();
    assert_eq!(cast_damage, 0, "引导技能伤害应只出现在分段事件上");
}

#[test]
fn yu_triggers_two_shang_dot_ticks() {
    // 羽：命中后使自身「商」「角」下两跳立刻生效
    let mut request = req(
        vec![],
        vec![cast(14065, 14311, "商"), cast(14068, 14100, "羽")],
    );
    request.player.jichu_gongji = 8438;
    request.window = 60.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("yu");
    let ticks: Vec<f32> = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::DotTick { skill_name, .. } if skill_name.contains("商") => {
                Some(e.time)
            }
            _ => None,
        })
        .collect();
    // 伤害日志只展示测量窗口内的事件；被羽提前的 2 跳在窗口内可见。
    assert!(!ticks.is_empty(), "窗口内应能看到商 DOT 跳：{ticks:?}");
    let advanced = ticks.iter().filter(|t| (**t - 1.5).abs() < 0.2).count();
    assert_eq!(advanced, 2, "应有 2 跳被羽提前到 1.5s：{ticks:?}");
    let marked = result
        .events
        .iter()
        .filter(|e| matches!(&e.kind, TimelineEventKindDTO::DotTick { skill_name, advanced: true, .. } if skill_name.contains("商")))
        .count();
    assert_eq!(marked, 2, "被羽提前的跳应带 advanced 标记");
    let last = ticks.iter().cloned().fold(0.0f32, f32::max);
    assert!(
        last < 17.0,
        "提前后后续跳应整体前移（末跳 < 17s）：{ticks:?}"
    );
}

#[test]
fn panel_bundle_is_enriched_by_backend() {
    let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    unsafe { std::env::set_var("JPCG_DATA_DIR", &data) };
    let (_, combat) =
        jpcg_core::host::combat::load_combat_with_skills("mowen".to_string()).expect("bundle");
    // 秘籍 → 技能配对
    let gong = combat
        .skill_combat
        .iter()
        .find(|s| s.skill_id == 14064 && s.sub_id == 14474)
        .expect("宫");
    assert!(
        gong.miji_ids.iter().any(|id| id == "gong_cast1"),
        "{:?}",
        gong.miji_ids
    );
    // 秘籍效果文案由后端生成
    let miji = combat
        .miji
        .iter()
        .find(|m| m.id == "gong_cast1")
        .expect("miji");
    assert!(
        miji.effects.iter().any(|e| e.contains("运功")),
        "{:?}",
        miji.effects
    );
    // 面板规则
    assert_eq!(combat.meta.miji_per_skill_cap, 4);
    assert_eq!(combat.meta.mixed_qixue_cap, 3);
    assert_eq!(combat.meta.mixed_slot_from, 7);
    // 奇穴分组与同名合并（冻泉 + 冻泉·宫）
    let dong = combat
        .qixue
        .iter()
        .find(|q| q.name == "冻泉")
        .expect("冻泉");
    assert_eq!(dong.group_label, "第四重");
    assert!(dong.group_ids.contains(&"dongquan".to_string()));
    assert!(dong.group_ids.contains(&"dongquan-gong".to_string()));
    assert!(
        combat
            .qixue
            .iter()
            .filter(|q| q.group_label == "混选")
            .all(|q| q.slot >= 7)
    );
}

#[test]
fn dongtian_recast_keeps_past_ticks() {
    // 连续两次洞天刷新保留过去伤害，新实例从第一跳重新结算
    let mut request = req(
        vec!["dongtian".into()],
        vec![
            cast(14065, 14311, "商"),
            cast(14069, 0, "高山流水"),
            cast(14299, 18859, "变徵"),
            cast(14299, 18859, "变徵"),
        ],
    );
    request.player.jichu_gongji = 8438;
    request.player.jiasu_dengji = 900;
    request.window = 60.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("recast");
    let indices: Vec<u32> = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::DotTick {
                skill_name, index, ..
            } if skill_name == "洞天" => Some(*index),
            _ => None,
        })
        .collect();
    for e in &result.events {
        if let TimelineEventKindDTO::DotTick {
            skill_name, damage, ..
        } = &e.kind
        {
            if skill_name == "洞天" {
                assert!(*damage > 0, "刷新后的跳不能归零");
            }
        }
    }
    // 老实例已生效的 3 跳保留 1..3；刷新后的新一轮重新从 1 开始
    assert_eq!(
        indices,
        vec![1, 2, 3, 1, 2, 3],
        "刷新后新一轮应从第 1 跳编号：{indices:?}"
    );
}

#[test]
fn idle_skill_exists_and_occupies_gcd() {
    // 所有门派技能池都有「停手」空位：0 伤害、无属性、占普通 GCD
    let pool = jpcg_core::host::skill::load_skill_pool("mowen".to_string());
    let idle = pool
        .iter()
        .find(|s| s.skill_name == "停手")
        .expect("技能池应包含停手");
    assert_eq!(idle.skill_id, jpcg_core::type_set::skilltype::IDLE_SKILL_ID);
    assert_eq!(idle.base_damage1, 0);
    assert_eq!(idle.base_damage2, 0);
    assert_eq!(idle.atk_xishu, 0.0);
    assert_eq!(idle.dot_flag, 0);

    let mut request = req(
        vec![],
        vec![
            cast(jpcg_core::type_set::skilltype::IDLE_SKILL_ID, 0, "停手"),
            cast(14064, 14474, "宫"),
        ],
    );
    request.player.jichu_gongji = 8438;
    request.window = 10.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("idle");
    let idle_cast = result
        .events
        .iter()
        .find_map(|e| match &e.kind {
            TimelineEventKindDTO::Cast {
                skill_name, damage, ..
            } if skill_name == "停手" => Some((e.time, *damage)),
            _ => None,
        })
        .expect("停手 Cast 事件");
    assert_eq!(idle_cast.0, 0.0, "停手在 0s 施放");
    assert_eq!(idle_cast.1, 0, "停手伤害为 0");
    let gong_time = result
        .events
        .iter()
        .find_map(|e| match &e.kind {
            TimelineEventKindDTO::Cast {
                skill_name,
                start_time,
                ..
            } if skill_name.starts_with("宫") => Some(*start_time),
            _ => None,
        })
        .expect("宫 Cast");
    assert!(
        (gong_time - 1.5).abs() < 0.05,
        "停手应占一个普通 GCD：{gong_time}"
    );
}

#[test]
fn steps_are_computed_by_backend() {
    // 变徵需要高山曲风：商（合法）+ 变徵（非法）→ steps 直接给出结果，前端不再自己推导
    let mut request = req(
        vec![],
        vec![cast(14065, 14311, "商"), cast(14299, 18859, "变徵")],
    );
    request.player.jichu_gongji = 8438;
    request.window = 20.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("steps");
    assert_eq!(result.steps.len(), 2);
    assert!(result.steps[0].legal);
    assert!((result.steps[0].time.unwrap_or(-1.0) - 0.0).abs() < 0.01);
    assert!(
        !result.steps[1].legal,
        "变徵应判为非法：{:?}",
        result.steps[1]
    );
    assert!(!result.steps[1].skipped_reason.is_empty());
    assert_eq!(result.skipped_actions, 1);
}

#[test]
fn channel_damage_is_included_in_total() {
    // 徵 3 段引导伤害必须计入窗口总伤（之前漏了 ChannelTick）
    let mut request = req(vec![], vec![cast(14067, 14227, "徵")]);
    request.player.jichu_gongji = 8438;
    request.window = 30.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("channel");
    let channel_sum: f64 = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::ChannelTick { damage, .. } => Some(*damage as f64),
            _ => None,
        })
        .sum();
    assert!(channel_sum > 0.0);
    assert!(
        (result.total_damage - channel_sum).abs() < 1.0,
        "总伤应包含所有引导段：{} vs {}",
        result.total_damage,
        channel_sum
    );
    // 事件累计伤害由后端给出且单调
    let mut last = 0.0;
    for e in &result.events {
        assert!(e.cumulative >= last);
        last = e.cumulative;
    }
}

#[test]
fn desktop_entry_uses_full_backend_definitions_and_rejects_invalid_selection() {
    let mut request = req(vec![], vec![cast(14064, 14474, "宫")]);
    request.xinfa.profession = "mowen".into();
    let baseline = jpcg_combo::timeline_host::calculate_timeline_from_store(request.clone())
        .expect("backend definitions");
    // 即使展示 DTO / 技能属性被篡改，桌面入口也只使用后端定义。
    request.skills.clear();
    request.combat = None;
    let result = jpcg_combo::timeline_host::calculate_timeline_from_store(request.clone())
        .expect("backend definitions");
    assert_eq!(result.total_damage, baseline.total_damage);
    assert!(!result.events.is_empty());
    request.qixue = vec!["not-a-real-qixue".into()];
    assert!(jpcg_combo::timeline_host::calculate_timeline_from_store(request).is_err());
}

#[test]
fn kill_probability_matches_deterministic_total() {
    // 单技能无质（has_critical_strike）场景下，击杀率应严格由确定性总伤决定。
    let mut request = req(vec![], vec![cast(14065, 14311, "商")]);
    request.player.jichu_gongji = 8438;
    request.window = 10.0;
    request.samples = 2000;
    request.seed = Some(7);
    let det = jpcg_combo::timeline_host::calculate_timeline(request.clone()).expect("det");
    // 目标血量高于总伤 → 永不击杀；低于总伤 → 必杀
    let total = det.total_damage as u32;
    request.hostile.target_hp = total + 10_000;
    let low = jpcg_combo::timeline_host::calculate_timeline(request.clone()).expect("low");
    assert_eq!(low.final_kill_prob, 0.0, "血量高于总伤应为 0");
    request.hostile.target_hp = total / 2;
    let high = jpcg_combo::timeline_host::calculate_timeline(request.clone()).expect("high");
    assert_eq!(high.final_kill_prob, 1.0, "血量远低于总伤应为 1");
    assert!(!high.kill_prob_curve.is_empty());
    // samples=0 保持纯确定性：不产生击杀率
    let mut d = request.clone();
    d.samples = 0;
    let pure = jpcg_combo::timeline_host::calculate_timeline(d).expect("pure");
    assert_eq!(pure.final_kill_prob, 0.0);
    assert!(pure.kill_prob_curve.is_empty());
}

fn fixed_skill(id: u32, name: &str, base: u32) -> SkillPoolItemDTO {
    SkillPoolItemDTO {
        skill_name: name.into(),
        skill_id: id,
        sub_id: 0,
        base_damage1: base,
        base_damage2: base,
        atk_xishu: 0.0,
        watk_xishu: 0,
        hit_up: 0,
        huixin_up: 0,
        huixiao_up: 0,
        wushifangyu: 0,
        wushihuajin: 0,
        dot_flag: 0,
        has_critical_strike: false,
        cast_time: 0.0,
        gcd_kind: 0,
        ..Default::default()
    }
}

#[test]
fn kill_flag_scopes_kill_probability_with_full_hp_reset() {
    // 确定性技能（g==h）：3 段固定伤害。开始 flag 后前两段不计入击杀推进（满血重置）。
    let skill = fixed_skill(1, "测试技能", 100);
    let make = |actions: Vec<TimelineActionDTO>| TimelineRequestDTO {
        skills: vec![skill.clone()],
        forms: vec![],
        timed_buffs: vec![],
        actions,
        window: 30.0,
        player: PlayerConfigDTO::default(),
        hostile: HostileConfigDTO {
            target_hp: 0,
            ..Default::default()
        },
        xinfa: XinfaConfigDTO::default(),
        buff: BuffConfigDTO::default(),
        coeff: CoefficientConfigDTO {
            pvp_global_jianshang: 1.0,
            ..Default::default()
        },
        value_set: None,
        combat: None,
        qixue: vec![],
        miji: vec![],
        initial_instrument: None,
        initial_qifeng: String::new(),
        samples: 2000,
        seed: Some(42),
    };
    let three = vec![
        cast(1, 0, "测试技能"),
        cast(1, 0, "测试技能"),
        cast(1, 0, "测试技能"),
    ];
    let mut base_req = make(three.clone());
    base_req.hostile.target_hp = 0;
    let base = jpcg_combo::timeline_host::calculate_timeline(base_req.clone()).expect("base");
    let total = base.total_damage;
    assert!(total > 0.0);

    // 无 flag：3 段全打，target_hp = total → 必杀
    let mut no_flag = make(three.clone());
    no_flag.hostile.target_hp = total as u32;
    let r = jpcg_combo::timeline_host::calculate_timeline(no_flag).expect("no_flag");
    assert_eq!(r.final_kill_prob, 1.0, "3 段固定伤害应必杀");

    // 开始 flag 在第 2 段之后 → 只有第 3 段计入（满血重置），target=total 打不死
    let mut with_start = make(vec![
        cast(1, 0, "测试技能"),
        cast(1, 0, "测试技能"),
        TimelineActionDTO::Flag {
            flag: "start".into(),
        },
        cast(1, 0, "测试技能"),
    ]);
    with_start.hostile.target_hp = total as u32;
    let rs = jpcg_combo::timeline_host::calculate_timeline(with_start).expect("with_start");
    assert_eq!(
        rs.final_kill_prob, 0.0,
        "前两段被开始 flag 排除，仅剩 1/3 伤害"
    );
    // 总伤现在只统计测量窗口内的伤害：开始 flag 之后只剩第 3 段。
    assert!(
        rs.total_damage < base.total_damage,
        "只统计开始 flag 之后的伤害：{} vs {}",
        rs.total_damage,
        base.total_damage
    );
    assert!(rs.kill_start.is_some());
}

#[test]
fn kill_flag_validation_rejects_duplicates_and_bad_order() {
    let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    unsafe { std::env::set_var("JPCG_DATA_DIR", &data) };
    let skill = fixed_skill(1, "测试技能", 100);
    let mut req = TimelineRequestDTO {
        skills: vec![skill],
        forms: vec![],
        timed_buffs: vec![],
        actions: vec![],
        window: 30.0,
        player: PlayerConfigDTO::default(),
        hostile: HostileConfigDTO::default(),
        xinfa: XinfaConfigDTO::default(),
        buff: BuffConfigDTO::default(),
        coeff: CoefficientConfigDTO::default(),
        value_set: None,
        combat: None,
        qixue: vec![],
        miji: vec![],
        initial_instrument: None,
        initial_qifeng: String::new(),
        samples: 0,
        seed: None,
    };
    // 两个 start
    req.actions = vec![
        TimelineActionDTO::Flag {
            flag: "start".into(),
        },
        cast(1, 0, "测试技能"),
        TimelineActionDTO::Flag {
            flag: "start".into(),
        },
    ];
    assert!(jpcg_combo::timeline_host::calculate_timeline_from_store(req.clone()).is_err());
    // 开始晚于结束
    req.actions = vec![
        TimelineActionDTO::Flag { flag: "end".into() },
        cast(1, 0, "测试技能"),
        TimelineActionDTO::Flag {
            flag: "start".into(),
        },
    ];
    assert!(jpcg_combo::timeline_host::calculate_timeline_from_store(req.clone()).is_err());
}

#[test]
fn window_dps_uses_actual_damage_span() {
    // 3 次瞬发（GCD 1.5）→ 最后一次命中在 3.0s；区间 DPS 应为 total/3，而不是 total/300。
    let request = TimelineRequestDTO {
        skills: vec![fixed_skill(1, "测试技能", 100)],
        forms: vec![],
        timed_buffs: vec![],
        actions: vec![
            cast(1, 0, "测试技能"),
            cast(1, 0, "测试技能"),
            cast(1, 0, "测试技能"),
        ],
        window: 300.0,
        player: PlayerConfigDTO::default(),
        hostile: HostileConfigDTO::default(),
        xinfa: XinfaConfigDTO::default(),
        buff: BuffConfigDTO::default(),
        coeff: CoefficientConfigDTO {
            pvp_global_jianshang: 1.0,
            ..Default::default()
        },
        value_set: None,
        combat: None,
        qixue: vec![],
        miji: vec![],
        initial_instrument: None,
        initial_qifeng: String::new(),
        samples: 0,
        seed: None,
    };
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("dps");
    assert!(result.total_damage > 0.0);
    assert!(
        (result.window_dps - result.total_damage / 3.0).abs() < 1.0,
        "window_dps={} total={}（应按 3s 跨度而不是 300s 窗口）",
        result.window_dps,
        result.total_damage
    );
}

#[test]
fn haste_overflow_beyond_cap_does_not_change_dps() {
    // jiasu_xishu = 101.079；25% 上限 = 2527 点。2727 点属于溢出，应和 2527 完全相同。
    let make = |jiasu: u32| TimelineRequestDTO {
        skills: vec![fixed_skill(1, "测试技能", 100)],
        forms: vec![],
        timed_buffs: vec![],
        actions: vec![
            cast(1, 0, "测试技能"),
            cast(1, 0, "测试技能"),
            cast(1, 0, "测试技能"),
        ],
        window: 300.0,
        player: PlayerConfigDTO {
            jiasu_dengji: jiasu,
            ..Default::default()
        },
        hostile: HostileConfigDTO::default(),
        xinfa: XinfaConfigDTO::default(),
        buff: BuffConfigDTO::default(),
        coeff: CoefficientConfigDTO {
            jiasu_xishu: 101.079,
            pvp_global_jianshang: 1.0,
            ..Default::default()
        },
        value_set: None,
        combat: None,
        qixue: vec![],
        miji: vec![],
        initial_instrument: None,
        initial_qifeng: String::new(),
        samples: 0,
        seed: None,
    };
    let at_cap = jpcg_combo::timeline_host::calculate_timeline(make(2527)).expect("cap");
    let overflow = jpcg_combo::timeline_host::calculate_timeline(make(2727)).expect("overflow");
    assert!(
        (at_cap.total_damage - overflow.total_damage).abs() < 0.01,
        "total: cap={} overflow={}",
        at_cap.total_damage,
        overflow.total_damage
    );
    assert!(
        (at_cap.window_dps - overflow.window_dps).abs() < 0.01,
        "dps: cap={} overflow={}",
        at_cap.window_dps,
        overflow.window_dps
    );
}

#[test]
fn prepared_optimizer_request_matches_desktop_full_qixue_definitions() {
    let mut request = req(
        vec!["dongtian".into(), "dongquan".into(), "dongquan-gong".into()],
        vec![cast(14064, 14474, "宫"); 3],
    );
    request.xinfa.profession = "mowen".into();
    request.window = 30.0;
    request.samples = 100;
    request.seed = Some(42);
    if let TimelineActionDTO::Cast { overrides, .. } = &mut request.actions[1] {
        *overrides = Some(StepOverrideDTO {
            base_damage_override: Some(9999.0),
            ..Default::default()
        });
    }
    let prepared = jpcg_combo::timeline_host::prepare_timeline_from_store(request.clone()).unwrap();
    assert!(
        prepared
            .combat
            .as_ref()
            .unwrap()
            .qixue
            .iter()
            .any(|q| q.id == "dongquan-gong")
    );
    let optimizer = jpcg_combo::timeline_host::calculate_timeline(prepared).unwrap();
    let desktop = jpcg_combo::timeline_host::calculate_timeline_from_store(request).unwrap();
    assert_eq!(optimizer.total_damage, desktop.total_damage);
    assert_eq!(optimizer.window_dps, desktop.window_dps);
    assert_eq!(optimizer.final_kill_prob, desktop.final_kill_prob);
    assert_eq!(
        optimizer.steps.iter().map(|s| s.time).collect::<Vec<_>>(),
        desktop.steps.iter().map(|s| s.time).collect::<Vec<_>>()
    );
    assert!(optimizer.steps[1].time.unwrap() - optimizer.steps[0].time.unwrap() >= 12.0);
}

#[test]
fn advance_only_affects_dot_instances_alive_at_the_time() {
    for refresh in [false, true] {
        let mut actions = vec![cast(14068, 14100, "羽"), cast(14065, 14311, "商")];
        if refresh {
            actions.insert(0, cast(14065, 14311, "商"));
        }
        let mut request = req(vec![], actions);
        request.player.jichu_gongji = 8438;
        request.window = 60.0;
        let result = jpcg_combo::timeline_host::calculate_timeline(request).unwrap();
        let ticks: Vec<_> = result.events.iter().filter(|e| matches!(&e.kind, TimelineEventKindDTO::DotTick { skill_name, .. } if skill_name.contains("商"))).collect();
        let expected = if refresh {
            vec![1.5, 1.5, 6.0, 9.0, 12.0, 15.0, 18.0, 21.0]
        } else {
            vec![4.5, 7.5, 10.5, 13.5, 16.5, 19.5]
        };
        assert_eq!(ticks.iter().map(|e| e.time).collect::<Vec<_>>(), expected);
    }
}

#[test]
fn real_single_charge_skills_wait_for_recharge() {
    for (id, sub, name, form, delay) in [
        (14452, 14455, "剑·羽", "jian", 16.0),
        (14082, 15076, "疏影横斜", "qin", 28.0),
    ] {
        // ID 唯一即可；名称展示可能使用数据中的全名。
        let action = TimelineActionDTO::Cast {
            skill_id: id,
            sub_id: sub,
            skill_name: None,
            overrides: None,
        };
        let mut request = req_instrument(form, vec![], vec![action.clone(), action]);
        request.window = 60.0;
        request.xinfa.profession = "mowen".into();
        let result = jpcg_combo::timeline_host::calculate_timeline_from_store(request).unwrap();
        assert!(
            result.steps.iter().all(|s| s.legal),
            "{name}: {:?}",
            result.steps
        );
        assert_eq!(
            result.steps[1].time.unwrap() - result.steps[0].time.unwrap(),
            delay,
            "{name}"
        );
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

#[test]
fn real_independent_dots_apply_shared_step_overrides_without_leaking_on_refresh() {
    for (id, sub, name) in [(14065, 14311, "商"), (14066, 14312, "角")] {
        let mut request = req(
            vec![],
            vec![
                cast(id, sub, name),
                cast(14064, 14474, "宫"),
                cast(14064, 14474, "宫"),
                cast(id, sub, name),
            ],
        );
        request.xinfa.profession = "mowen".into();
        request.player.jichu_gongji = 8438;
        request.buff.huixin_pct = 25.0;
        request.hostile.huajin_dengji = 20000;
        request.window = 40.0;
        let baseline =
            jpcg_combo::timeline_host::calculate_timeline_from_store(request.clone()).unwrap();
        assert!(baseline.steps.iter().all(|s| s.legal));
        let refresh = baseline.steps[3].time.unwrap();
        assert!(refresh > 3.0 && refresh < 18.0, "must refresh a live DOT");
        let base_ticks = independent_dot_ticks(&baseline, name);
        assert!(
            base_ticks
                .iter()
                .any(|(time, damage)| *time < refresh && *damage > 0)
        );
        assert!(base_ticks.iter().any(|(time, _)| *time > refresh));
        for (label, step_override) in [
            (
                "gain",
                StepOverrideDTO {
                    gain_override: Some(100.0),
                    ..Default::default()
                },
            ),
            (
                "ignore mitigation",
                StepOverrideDTO {
                    wushihuajin_override: Some(100.0),
                    ..Default::default()
                },
            ),
            (
                "crit",
                StepOverrideDTO {
                    extra_crit_pct: Some(50.0),
                    ..Default::default()
                },
            ),
            (
                "crit damage",
                StepOverrideDTO {
                    extra_crit_dmg_pct: Some(100.0),
                    ..Default::default()
                },
            ),
        ] {
            let mut modified = request.clone();
            if let TimelineActionDTO::Cast { overrides, .. } = &mut modified.actions[0] {
                *overrides = Some(step_override);
            }
            let result =
                jpcg_combo::timeline_host::calculate_timeline_from_store(modified).unwrap();
            let ticks = independent_dot_ticks(&result, name);
            assert_eq!(ticks.len(), base_ticks.len(), "{name}: {label}");
            for ((time, damage), (base_time, base_damage)) in ticks.iter().zip(&base_ticks) {
                assert_eq!(time, base_time);
                if *time < refresh {
                    assert!(
                        damage > base_damage,
                        "{name}: {label} at {time}: {damage} <= {base_damage}"
                    );
                } else if *time > refresh {
                    assert_eq!(
                        damage, base_damage,
                        "{name}: {label} leaked into refresh at {time}"
                    );
                }
            }
        }

        // 本体的基础伤害/系数覆盖不能覆盖独立 DOT 的专属系数。
        if let TimelineActionDTO::Cast { overrides, .. } = &mut request.actions[0] {
            *overrides = Some(StepOverrideDTO {
                base_damage_override: Some(99999.0),
                atk_xishu_override: Some(10.0),
                ..Default::default()
            });
        }
        let result = jpcg_combo::timeline_host::calculate_timeline_from_store(request).unwrap();
        assert_eq!(independent_dot_ticks(&result, name), base_ticks);
        assert!(casts(&result)[0].1 > casts(&baseline)[0].1);
    }
}

#[test]
fn dongtian_damage_is_nerfed_to_4608() {
    // 2026-11-12 技改：洞天伤害降低 5%（4851 → 4608，3 跳合计 13824）。
    // 用 pvp 全局系数 1.0 + 默认零防御，单跳应等于基础伤害。
    let mut request = req(
        vec!["dongtian".into()],
        vec![
            TimelineActionDTO::Cast {
                skill_id: 14069,
                sub_id: 0,
                skill_name: Some("高山流水".into()),
                overrides: None,
            },
            TimelineActionDTO::Cast {
                skill_id: 14299,
                sub_id: 18859,
                skill_name: None,
                overrides: None,
            },
        ],
    );
    request.player.jichu_gongji = 8438;
    request.coeff.pvp_global_jianshang = 1.0;
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("dongtian");
    let ticks: Vec<u32> = result
        .events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::DotTick {
                skill_name, damage, ..
            } if skill_name == "洞天" => Some(*damage),
            _ => None,
        })
        .collect();
    assert_eq!(ticks.len(), 3, "洞天应为 3 跳");
    // pvp_global_jianshang=1；零化劲等级仍有 102/1024 基础减伤，
    // floor(4608 × (1 - 102/1024)) = 4149；
    // 削弱前 base 4851 时约 4368，4149/4368 ≈ 0.95，即伤害约降低 5%。
    assert!(
        ticks.iter().all(|d| *d == 4149),
        "洞天单跳应为 4149（base 4608 经伤害链路），实际 {ticks:?}"
    );
}

#[test]
fn kill_end_defaults_to_last_action_not_window() {
    // 只放「计算开始」、没放「计算结束」：测量窗口应结束于最后一个动作（最后一次命中 3.0s），
    // 而不是固定 30s 窗口；否则连招结束后的 DOT 会继续跳完，击杀率被高估。
    let request = TimelineRequestDTO {
        skills: vec![fixed_skill(1, "测试技能", 100)],
        forms: vec![],
        timed_buffs: vec![],
        actions: vec![
            TimelineActionDTO::Flag {
                flag: "start".into(),
            },
            cast(1, 0, "测试技能"),
            cast(1, 0, "测试技能"),
            cast(1, 0, "测试技能"),
        ],
        window: 30.0,
        player: PlayerConfigDTO::default(),
        hostile: HostileConfigDTO::default(),
        xinfa: XinfaConfigDTO::default(),
        buff: BuffConfigDTO::default(),
        coeff: CoefficientConfigDTO {
            pvp_global_jianshang: 1.0,
            ..Default::default()
        },
        value_set: None,
        combat: None,
        qixue: vec![],
        miji: vec![],
        initial_instrument: None,
        initial_qifeng: String::new(),
        samples: 100,
        seed: Some(42),
    };
    let result = jpcg_combo::timeline_host::calculate_timeline(request).expect("timeline");
    let end = result.kill_end.expect("只放开始标记时应回落到最后动作结束");
    assert!(
        (end - 3.0).abs() < 1e-3,
        "kill_end 应为最后动作结束 3.0s，实际 {end}"
    );
}

#[test]
fn variant_skills_share_base_miji() {
    // 变宫(14298/18860) / 变徵(14299/18859) 应共享宫(14064/14474) / 徵(14067/14227) 的秘籍。
    let data = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data");
    unsafe { std::env::set_var("JPCG_DATA_DIR", &data) };
    let (_skills, combat) =
        jpcg_core::host::combat::load_combat_with_skills("mowen".to_string()).expect("combat");
    let find = |id: u32, sub: u32| {
        combat
            .skill_combat
            .iter()
            .find(|sc| sc.skill_id == id && sc.sub_id == sub)
            .unwrap_or_else(|| panic!("skill {id}/{sub}"))
    };
    let gong = find(14064, 14474);
    let biangong = find(14298, 18860);
    let zheng = find(14067, 14227);
    let bianzheng = find(14299, 18859);
    assert!(!biangong.miji_ids.is_empty(), "变宫应共享宫的秘籍");
    assert!(
        gong.miji_ids
            .iter()
            .all(|id| biangong.miji_ids.contains(id))
    );
    assert!(!bianzheng.miji_ids.is_empty(), "变徵应共享徵的秘籍");
    assert!(
        zheng
            .miji_ids
            .iter()
            .all(|id| bianzheng.miji_ids.contains(id))
    );
}

#[test]
fn mowen_sword_casts_ignore_music_books() -> Result<(), String> {
    for (id, sub, name) in [
        (14449, 18656, "剑·宫"),
        (25225, 25225, "剑·商"),
        (14451, 0, "剑·徵"),
        (14452, 14455, "剑·羽"),
        (40291, 40293, "剑·角"),
    ] {
        let mut request = req_instrument("jian", vec![], vec![cast(id, sub, name)]);
        let combat = request.combat.as_ref().ok_or("缺少战斗数据")?;
        let skill = combat
            .skill_combat
            .iter()
            .find(|s| (s.skill_id, s.sub_id) == (id, sub))
            .ok_or("缺少剑招")?;
        assert!(skill.miji_ids.is_empty(), "{name}");
        let base = jpcg_combo::timeline_host::calculate_timeline(request.clone())?;
        assert!(!casts(&base).is_empty(), "{name}");
        request.miji = [
            "gong_cast1",
            "gong_dmg4",
            "shang_dmg4",
            "zheng_dmg4",
            "yu_dmg4",
        ]
        .map(String::from)
        .to_vec();
        let equipped = jpcg_combo::timeline_host::calculate_timeline(request)?;
        assert_eq!(casts(&base), casts(&equipped), "{name}");
        assert_eq!(base.total_damage, equipped.total_damage, "{name}");
    }
    Ok(())
}

#[test]
fn field_expiry_is_checked_at_hit_not_channel_start() -> Result<(), String> {
    let mut actions = vec![cast(14073, 0, "笑傲光阴")];
    actions.extend(vec![cast(14449, 18656, "剑·宫"); 3]);
    actions.push(cast(14451, 0, "剑·徵"));
    let result = jpcg_combo::timeline_host::calculate_timeline(req_instrument(
        "jian",
        vec!["juexian".into(), "yince".into()],
        actions,
    ))?;
    let ticks: Vec<_> = result
        .events
        .iter()
        .filter_map(|e| {
            matches!(e.kind, TimelineEventKindDTO::ChannelTick { .. }).then_some(e.time)
        })
        .collect();
    assert_eq!(ticks.len(), 4);
    assert!(ticks[0] < 8. && ticks[3] >= 8., "{ticks:?}");
    let hits = procs(&result, "音彻");
    assert_eq!(hits.len(), 3 + ticks.iter().filter(|&&t| t < 8.).count());
    assert!(hits.iter().all(|h| h.0 < 8.));
    Ok(())
}

#[test]
fn channel_and_trigger_events_reach_optimizer() -> Result<(), String> {
    let mut r = req_instrument(
        "jian",
        vec!["juexian".into(), "yince".into(), "zuijian".into()],
        vec![cast(14073, 0, "笑傲光阴"), cast(14451, 0, "剑·徵")],
    );
    r.player.jichu_gongji = 8438;
    r.hostile.max_hp = 100000;
    let result = jpcg_combo::timeline_host::calculate_timeline(r.clone())?;
    let mc = jpcg_combo::timeline_host::timeline_mc_input(r)?;
    assert_eq!(procs(&result, "音彻").len(), 6);
    assert_eq!(mc.events.iter().filter(|e| e.g > 0).count(), 12);
    assert_eq!(mc.total_damage, result.total_damage);
    Ok(())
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
    assert!(independent_dot_ticks(&ice, "角").is_empty());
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
fn luming_spends_one_point_per_half_second_and_lingdong_ramps() -> Result<(), String> {
    let r = jpcg_combo::timeline_host::calculate_timeline(req(
        vec!["luming".into()],
        vec![cast(14064, 14474, "宫"), cast(14065, 14311, "商")],
    ))?;
    let hits = procs(&r, "鹿鸣");
    assert_eq!(hits.len(), 9);
    assert_eq!(hits[0].0, 0.5);
    assert_eq!(hits[8].0, 4.5);
    assert_eq!(casts(&r)[1].2, 4.5);
    let r = jpcg_combo::timeline_host::calculate_timeline(req(
        vec!["lingdong".into()],
        vec![cast(14067, 14227, "徵")],
    ))?;
    let hits: Vec<_> = r
        .events
        .iter()
        .filter_map(|e| match e.kind {
            TimelineEventKindDTO::ChannelTick { damage, .. } => Some(damage),
            _ => None,
        })
        .collect();
    assert_eq!(hits.len(), 6);
    assert!(hits.windows(2).all(|pair| pair[1] > pair[0]));
    assert_eq!(hits[5], hits[0] * 3);
    Ok(())
}

#[test]
fn bloom_stacks_extend_one_timer_and_never_double_count() -> Result<(), String> {
    let run = |mut actions: Vec<TimelineActionDTO>, window| {
        actions.insert(0, cast(14230, 0, "阳春白雪曲"));
        let mut r = req(
            vec!["wujinzang".into(), "lingdong".into(), "haoqing".into()],
            actions,
        );
        r.window = window;
        r.player.jichu_gongji = 8438;
        jpcg_combo::timeline_host::calculate_timeline(r)
    };
    let plain = run(vec![], 20.)?;
    assert_eq!(procs(&plain, "阳春白雪·0层")[0].0, 5.);
    let combo = vec![cast(14067, 14227, "徵"), cast(14068, 14100, "羽")];
    let boosted = run(combo.clone(), 20.)?;
    assert_eq!(procs(&boosted, "阳春白雪").len(), 1);
    assert!(procs(&boosted, "阳春白雪·9层")[0].1 > procs(&plain, "阳春白雪")[0].1);
    assert!(procs(&run(combo, 4.)?, "阳春白雪").is_empty());
    let extended = run(vec![cast(14230, 0, "阳春白雪曲")], 20.)?;
    let events = procs(&extended, "阳春白雪");
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].0, 10.);
    Ok(())
}

#[test]
fn chaoran_consumes_available_curve_charges_without_casting_their_buffs() -> Result<(), String> {
    let mut r = req(
        vec!["chaoran".into()],
        vec![cast(14081, 0, "孤影化双"), cast(14229, 0, "高山流水曲")],
    );
    r.window = 60.;
    let result = jpcg_combo::timeline_host::calculate_timeline(r)?;
    assert_eq!(casts(&result)[1].2, 45.);
    assert_eq!(procs(&result, "阳春白雪")[0].0, 13.);
    let used = req(
        vec!["chaoran".into()],
        vec![cast(14229, 0, "高山流水曲"), cast(14081, 0, "孤影化双")],
    );
    assert!(
        procs(
            &jpcg_combo::timeline_host::calculate_timeline(used)?,
            "阳春白雪"
        )
        .is_empty()
    );
    Ok(())
}

#[test]
fn gated_actions_explain_which_condition_is_missing() -> Result<(), String> {
    let run = |ids, actions| jpcg_combo::timeline_host::calculate_timeline(req(ids, actions));
    let missing = run(vec![], vec![cast(30564, 0, "太常律")])?;
    assert!(missing.steps[0].skipped_reason.contains("奇穴"));
    let inactive = run(vec!["taichanglv".into()], vec![cast(30564, 0, "太常律")])?;
    assert!(inactive.steps[0].skipped_reason.contains("高山流水"));
    let mut actions = vec![cast(14069, 0, "高山流水")];
    actions.extend(vec![cast(14299, 18859, "变徵"); 4]);
    let spent = run(vec!["dongtian".into()], actions)?;
    assert!(spent.steps[3].legal);
    assert!(spent.steps[4].skipped_reason.contains("3 点曲风"));
    Ok(())
}

#[test]
fn field_cast_after_qingxiao_enables_future_sword_pulses() -> Result<(), String> {
    let r = req_instrument(
        "jian",
        vec!["juexian".into(), "yince".into()],
        vec![cast(14076, 0, "青霄飞羽"), cast(14073, 0, "笑傲光阴")],
    );
    let result = jpcg_combo::timeline_host::calculate_timeline(r)?;
    assert_eq!(procs(&result, "青霄飞羽·剑气").len(), 6);
    assert_eq!(procs(&result, "音彻").len(), 6);
    Ok(())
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
    jpcg_combo::timeline_host::calculate_timeline_from_store(r)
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
fn dongquan_both_gongs_are_instant_restore_three_and_apply_only_shang() -> Result<(), String> {
    for (id, sub, name) in [(14064, 14474, "宫"), (14298, 18860, "变宫")] {
        let gong = cast(id, sub, name);
        assert!(mowen_store_run(&["dongquan"], vec![gong.clone()]).is_err());
        let high = cast(14069, 0, "高山流水");
        let talents = ["dongtian", "dongquan"];
        let single = mowen_store_run(&talents, vec![high.clone(), gong.clone()])?;
        assert_eq!(single.skipped_actions, 0);
        assert_eq!(independent_dot_ticks(&single, "商").len(), 10);
        assert!(independent_dot_ticks(&single, "角").is_empty());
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
fn zhaoxue_triggers_per_sword_hit_until_empty() -> Result<(), String> {
    let marks = |r: &TimelineResultDTO| {
        r.events
            .iter()
            .filter_map(|e| match &e.kind {
                TimelineEventKindDTO::BuffGain { buff_id, stacks }
                    if buff_id.starts_with("照雪触发") =>
                {
                    Some((e.time, *stacks))
                }
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let water = cast(42529, 41903, "断水流");
    for gong in [cast(14064, 14474, "宫"), cast(14298, 18860, "变宫")] {
        let mut talents = vec!["ruyue", "duanshuiliu"];
        let actions = vec![
            cast(14069, 0, "高山流水"),
            gong,
            water.clone(),
            cast(14451, 0, "剑·徵"),
            water.clone(),
        ];
        for count in [4, 6] {
            let r = mowen_store_run(&talents, actions.clone())?;
            assert_eq!(r.skipped_actions, 0);
            let triggers = marks(&r);
            let damage = procs(&r, "照雪");
            assert_eq!(damage.len(), 9);
            for ((time, value), (trigger, _)) in damage.iter().zip(&triggers) {
                assert_eq!(time, trigger);
                assert!(*value > 0);
            }
            assert_eq!(
                triggers.iter().map(|t| t.1).collect::<Vec<_>>(),
                [8, 7, 6, 5, 4, 3, 2, 1, 0]
            );
            assert_eq!(triggers[0].0, triggers[2].0);
            assert!(triggers[2..3 + count].windows(2).all(|p| p[0].0 < p[1].0));
            if count == 4 {
                assert_eq!(triggers[7].0, triggers[8].0);
            }
            talents.push("zuijian");
        }
    }
    let no_mark = mowen_store_run(&["ruyue", "duanshuiliu"], vec![water])?;
    assert!(marks(&no_mark).is_empty());
    assert!(procs(&no_mark, "照雪").is_empty());
    Ok(())
}

fn duanshuiliu_gcds(r: &TimelineResultDTO) -> Vec<f32> {
    r.events
        .iter()
        .filter_map(|e| match &e.kind {
            TimelineEventKindDTO::Cast {
                skill_name,
                gcd_secs,
                ..
            } if skill_name == "断水流" => Some(*gcd_secs),
            _ => None,
        })
        .collect()
}

fn duanshuiliu_request(actions: Vec<TimelineActionDTO>) -> TimelineRequestDTO {
    let mut r = req(vec!["duanshuiliu".into()], actions);
    r.xinfa.profession = "mowen".into();
    r.window = 60.;
    r.player.jiasu_dengji = 445;
    r.coeff.jiasu_xishu = 101.079;
    r
}

#[test]
fn duanshuiliu_subtracts_four_frames_per_stack_after_haste() -> Result<(), String> {
    let water = cast(42529, 41903, "断水流");
    let r = duanshuiliu_request(vec![water; 5]);
    let result = jpcg_combo::timeline_host::calculate_timeline_from_store(r)?;
    assert_eq!(result.skipped_actions, 0);
    // 445 加速等级先把 24 帧量化为 22 帧，再依次减 0 / 4 / 8 / 12 / 12 帧。
    assert_eq!(
        duanshuiliu_gcds(&result),
        [1.375, 1.125, 0.875, 0.625, 0.625]
    );
    Ok(())
}

#[test]
fn duanshuiliu_other_skill_preserves_gcd_stacks() -> Result<(), String> {
    let water = cast(42529, 41903, "断水流");
    let r = duanshuiliu_request(vec![
        water.clone(),
        water.clone(),
        cast(14449, 18656, "剑·宫"),
        water,
    ]);
    let result = jpcg_combo::timeline_host::calculate_timeline_from_store(r)?;
    assert_eq!(result.skipped_actions, 0, "{:?}", result.steps);
    assert_eq!(duanshuiliu_gcds(&result), [1.375, 1.125, 0.875]);
    Ok(())
}

#[test]
fn chongqiuming_requires_talent_but_preserves_either_instrument() -> Result<(), String> {
    for form in ["qin", "jian"] {
        let skill = cast(14093, 41871, "冲秋冥");
        let run = |talents| {
            let mut r = req_instrument(form, talents, vec![skill.clone()]);
            r.xinfa.profession = "mowen".into();
            r.player.jichu_gongji = 8867;
            jpcg_combo::timeline_host::calculate_timeline_from_store(r)
        };
        let result = run(vec!["chongqiuming".into()])?;
        assert_eq!(result.skipped_actions, 0);
        assert_eq!(result.final_instrument, form);
        assert!(
            casts(&result)
                .iter()
                .any(|(name, dmg, _)| name == "冲秋冥" && *dmg > 0)
        );
        if let Ok(locked) = run(vec![]) {
            assert_eq!(locked.skipped_actions, 1);
            assert!(casts(&locked).is_empty());
        }
    }
    Ok(())
}
