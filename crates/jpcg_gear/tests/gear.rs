use jpcg_gear::*;
use std::path::PathBuf;

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/synthetic/gear")
}
fn catalog() -> Catalog {
    Catalog::load(&dir()).expect("sample catalog")
}
fn loadout() -> Loadout {
    toml::from_str(&std::fs::read_to_string(dir().join("sample-loadout.toml")).unwrap()).unwrap()
}
fn request() -> OptimizeRequest {
    toml::from_str(&std::fs::read_to_string(dir().join("sample-request.toml")).unwrap()).unwrap()
}
fn select(l: &mut Loadout, slot: Slot, source: Source, tier: Tier) {
    let c = l.choices.iter_mut().find(|c| c.slot == slot).unwrap();
    c.source = source;
    c.tier = tier;
}

// 子进程设置数据目录，避免 edition 2024 下 unsafe set_var 与全局环境竞争；CI 无需外部 env。
fn runtime_child(name: &str) -> bool {
    if std::env::var_os("JPCG_GEAR_TEST_CHILD").is_some() {
        return true;
    }
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", name])
        .env("JPCG_GEAR_TEST_CHILD", "1")
        .env("JPCG_DATA_DIR", dir().parent().unwrap())
        .status()
        .unwrap();
    assert!(status.success(), "runtime child failed: {name}");
    false
}

fn evaluate(c: &Composed) -> Result<f64, String> {
    Ok(c.stats.gongji as f64 + c.stats.pofang as f64)
}

#[test]
fn sample_roundtrips_and_maps_school() {
    let c = catalog();
    let l = loadout();
    let a = c.compose(&l).unwrap();
    assert_eq!(c.templates.len(), 56);
    assert_eq!(a.stats.gongji, 40000 + 11 * 20 + 30 + 13);
    assert_eq!(a.stats.qixue, 101200);
    assert_eq!(a.stats.huajin, 7);
    assert_eq!(a.stats.yujin, 15 + 9);
    assert_eq!(a.cooldowns.len(), 1);
    assert_eq!(a.active_bonuses.len(), 4); // 防具2/4、饰品2/3
    assert_eq!(player(&a).jcsx, "根骨");
    assert_eq!(a.profile.gongji_type, DamageType::Neigong);
    let back: Loadout = toml::from_str(&toml::to_string_pretty(&l).unwrap()).unwrap();
    assert_eq!(c.compose(&back).unwrap().stats, a.stats);
    assert!(a.warnings.iter().any(|s| s.contains("样例")));
}
#[test]
fn cross_source_2plus2_stacks_once_and_pants_do_not_count() {
    let c = catalog();
    let mut l = loadout();
    for slot in [Slot::Tou, Slot::Shou] {
        select(&mut l, slot, Source::Mingjian, Tier::Base);
    }
    select(&mut l, Slot::Xie, Source::Baowu, Tier::Base);
    let out = c.compose(&l).unwrap();
    assert_eq!(
        out.active_bonuses
            .iter()
            .filter(|b| b.threshold == 2)
            .count(),
        3
    ); // +饰品
    assert!(out.cooldowns.is_empty());
    assert_eq!(
        out.active_bonuses
            .iter()
            .find(|b| b.set == "sample-weiwang")
            .unwrap()
            .pieces,
        2
    );
    select(&mut l, Slot::Ku, Source::Mingjian, Tier::Base);
    let changed = c.compose(&l).unwrap();
    assert_eq!(
        changed
            .active_bonuses
            .iter()
            .find(|b| b.set == "sample-mingjian")
            .unwrap()
            .pieces,
        2
    );
}
#[test]
fn four_same_source_never_gives_two_two_piece_rewards() {
    let c = catalog();
    let out = c.compose(&loadout()).unwrap();
    assert_eq!(
        out.active_bonuses
            .iter()
            .filter(|b| b.set == "sample-weiwang" && b.threshold == 2)
            .count(),
        1
    );
}
#[test]
fn mixed_upgrade_thresholds_are_independent() {
    let c = catalog();
    let mut l = loadout();
    for slot in [Slot::Tou, Slot::Yi, Slot::Xianglian, Slot::Yaozhui] {
        select(&mut l, slot, Source::Weiwang, Tier::Upgraded);
    }
    let out = c.compose(&l).unwrap();
    for b in &out.active_bonuses {
        assert_eq!(
            b.tier,
            if b.threshold == 2 {
                Tier::Upgraded
            } else {
                Tier::Base
            }
        );
    }
    assert_eq!(out.stats.huajin, 14);
    assert_eq!(out.stats.yujin, 24);
    assert_eq!(out.cooldowns[0].seconds, 1.0);
    select(&mut l, Slot::Jie1, Source::Weiwang, Tier::Upgraded);
    assert_eq!(c.compose(&l).unwrap().stats.yujin, 33);
}
#[test]
fn accessory_variants_mix_freely() {
    let c = catalog();
    let a = c.compose(&loadout()).unwrap();
    let mut l = loadout();
    l.choices
        .iter_mut()
        .find(|c| c.slot == Slot::Jie2)
        .unwrap()
        .variant = 2;
    let b = c.compose(&l).unwrap();
    assert_eq!(a.stats.huixin, b.stats.huixin + 15);
    assert_eq!(a.stats.pofang + 15, b.stats.pofang);
    assert_eq!(a.stats.huajin, b.stats.huajin);
}
#[test]
fn invalid_catalog_rules_are_rejected() {
    type Mutation = Box<dyn Fn(&mut Catalog)>;
    let mutations: Vec<Mutation> = vec![
        Box::new(|c| c.templates.push(c.templates[0].clone())),
        Box::new(|c| c.templates[0].choice.variant = 1),
        Box::new(|c| c.templates[0].set = Some("missing".into())),
        Box::new(|c| c.templates[0].school = "missing".into()),
        Box::new(|c| {
            c.templates
                .iter_mut()
                .find(|t| t.choice.slot == Slot::Ku)
                .unwrap()
                .set = Some("sample-mingjian".into())
        }),
        Box::new(|c| {
            c.templates
                .iter_mut()
                .find(|t| t.choice.source == Source::Baowu)
                .unwrap()
                .choice
                .tier = Tier::Upgraded
        }),
        Box::new(|c| {
            c.templates
                .iter_mut()
                .find(|t| t.choice.slot.accessory())
                .unwrap()
                .choice
                .source = Source::Mingjian
        }),
        Box::new(|c| c.templates[0].green = Green::Yujin),
        Box::new(|c| c.sets.push(c.sets[0].clone())),
        Box::new(|c| c.sets[0].source = Source::Baowu),
        Box::new(|c| c.sets[0].tiers[0].cooldown4.clear()),
        Box::new(|c| c.sets[0].tiers[0].bonus2 = Stats::default()),
        Box::new(|c| c.sets[2].tiers[0].bonus2.huajin = 0),
        Box::new(|c| c.sets[2].tiers[0].bonus3.as_mut().unwrap().yujin = 0),
        Box::new(|c| c.version.schema = 2),
        Box::new(|c| c.templates.retain(|t| t.choice.slot != Slot::Anqi)),
        Box::new(|c| {
            c.templates
                .retain(|t| !(t.choice.slot == Slot::Jie1 && t.choice.variant == 2))
        }),
    ];
    for mutate in mutations {
        let mut c = catalog();
        mutate(&mut c);
        assert!(c.validate().is_err());
    }
}
#[test]
fn compose_rejects_missing_duplicate_stale_and_overflow() {
    let c = catalog();
    let mut l = loadout();
    l.choices.pop();
    assert!(c.compose(&l).is_err());
    let mut l = loadout();
    l.choices[0] = l.choices[1].clone();
    assert!(c.compose(&l).is_err());
    let mut l = loadout();
    l.revision = "old".into();
    assert!(c.compose(&l).is_err());
    let mut l = loadout();
    l.value_set = "other".into();
    assert!(c.compose(&l).is_err());
    let mut l = loadout();
    l.base.gongji = u32::MAX;
    assert!(c.compose(&l).is_err());
}
#[test]
fn overrides_apply_explicit_higher_attack_and_versions_are_checked() {
    let temp = tempfile::tempdir().unwrap();
    for file in [
        "templates.toml",
        "sets.toml",
        "schools.toml",
        "overrides.toml",
        "enchants.toml",
        "wucai.toml",
    ] {
        std::fs::copy(dir().join(file), temp.path().join(file)).unwrap();
    }
    let raw = std::fs::read_to_string(temp.path().join("overrides.toml"))
        .unwrap()
        .replace("overrides = []", "");
    let extra = r#"
[[overrides]]
school="mowen"
[overrides.choice]
slot="shou"
source="weiwang"
tier="base"
variant=0
[overrides.stats]
gongji=100
qixue=100
yujin=15
zhushuxing=10
"#;
    std::fs::write(temp.path().join("overrides.toml"), format!("{raw}{extra}")).unwrap();
    let overridden = Catalog::load(temp.path()).unwrap();
    assert_eq!(
        overridden.compose(&loadout()).unwrap().stats.gongji,
        catalog().compose(&loadout()).unwrap().stats.gongji + 70
    );
    std::fs::write(
        temp.path().join("schools.toml"),
        std::fs::read_to_string(dir().join("schools.toml"))
            .unwrap()
            .replace("synthetic-v1", "old"),
    )
    .unwrap();
    assert!(Catalog::load(temp.path()).is_err());
}
#[test]
fn optimizer_obeys_hard_constraints_and_finds_exhaustive_best() {
    let c = catalog();
    let mut r = request();
    r.constraints.locked.push(
        r.loadout
            .choices
            .iter()
            .find(|c| c.slot == Slot::Jie1)
            .unwrap()
            .clone(),
    );
    r.constraints.stats.insert(
        "huajin".into(),
        Bounds {
            min: Some(7),
            max: Some(7),
        },
    );
    let out = optimize_with(&c, &r, evaluate, |_| true).unwrap();
    assert!(out.complete);
    assert_eq!(out.progress.visited, 16); // 8 模板 × 2 五彩石选项（旧模式跳过不兼容的五维石）
    assert_eq!(out.progress.evaluated, 8);
    let best = out.best.unwrap();
    assert!(best.score >= out.baseline.score);
    assert!(
        best.composed
            .loadout
            .choices
            .iter()
            .all(|c| c.source == Source::Weiwang && c.tier == Tier::Base)
    );
    assert_eq!(best.composed.stats.pofang, r.loadout.base.pofang + 45);
    assert_eq!(out.pareto.len(), 1);
}
#[test]
fn infeasible_budget_and_cancellation_are_explicit() {
    let c = catalog();
    let mut r = request();
    r.constraints.stats.insert(
        "huajin".into(),
        Bounds {
            min: Some(1000),
            max: None,
        },
    );
    let out = optimize_with(&c, &r, evaluate, |_| true).unwrap();
    assert!(out.complete);
    assert!(out.best.is_none());
    r.max_combinations = 1;
    let out = optimize_with(&c, &r, evaluate, |_| true).unwrap();
    assert!(!out.complete);
    assert_eq!(out.stop_reason, "budget_exhausted");
    let out = optimize_with(&c, &r, evaluate, |_| false).unwrap();
    assert_eq!(out.progress.visited, 0);
    assert_eq!(out.stop_reason, "cancelled");
}
#[test]
fn conflicting_constraints_fail_before_search() {
    let c = catalog();
    let mut r = request();
    r.constraints
        .required_sources
        .insert(Slot::Tou, Source::Baowu);
    assert!(optimize_with(&c, &r, evaluate, |_| true).is_err());
    let mut r = request();
    r.constraints.stats.insert("typo".into(), Bounds::default());
    assert!(optimize_with(&c, &r, evaluate, |_| true).is_err());
    let mut r = request();
    r.constraints.locked = vec![r.loadout.choices[0].clone(); 2];
    assert!(optimize_with(&c, &r, evaluate, |_| true).is_err());
    let mut r = request();
    r.constraints.banned.push(r.loadout.choices[0].clone());
    assert!(optimize_with(&c, &r, evaluate, |_| true).is_err());
}
#[test]
fn cross_source_constraint_does_not_count_accessory_set() {
    let c = catalog();
    let mut r = request();
    r.constraints.allow_cross_source_2plus2 = false;
    assert!(
        optimize_with(&c, &r, evaluate, |_| true)
            .unwrap()
            .best
            .is_some()
    );
    r.constraints.sources = vec![Source::Mingjian, Source::Weiwang, Source::Baowu];
    for slot in Slot::ALL {
        let mut choice = r
            .loadout
            .choices
            .iter()
            .find(|c| c.slot == slot)
            .unwrap()
            .clone();
        if [Slot::Tou, Slot::Shou].contains(&slot) {
            choice.source = Source::Mingjian;
        }
        if slot == Slot::Xie {
            choice.source = Source::Baowu;
        }
        r.constraints.locked.push(choice);
    }
    assert!(
        optimize_with(&c, &r, evaluate, |_| true)
            .unwrap()
            .best
            .is_none()
    );
}
#[test]
fn teacher_export_preserves_fixed_decorations_topk_and_rule_scoring() {
    if !runtime_child("teacher_export_preserves_fixed_decorations_topk_and_rule_scoring") {
        return;
    }
    let c = catalog();
    let mut r = request();
    r.max_combinations = 1_000_000;
    let exported = export_teacher(&c, &r, 5).unwrap();
    assert!(exported.result.complete);
    assert_eq!(exported.result.stop_reason, "exhausted");
    assert_eq!(exported.result.progress.combinations, 16);
    assert_eq!(exported.top_k.len(), 5);
    assert!(exported.top_k.windows(2).all(|pair| {
        pair[0].score > pair[1].score
            || (pair[0].score == pair[1].score
                && pair[0].tie_break_damage >= pair[1].tie_break_damage)
    }));
    for candidate in &exported.top_k {
        assert_eq!(candidate.composed.loadout.enchants, r.loadout.enchants);
        assert_eq!(candidate.composed.loadout.wucai, r.loadout.wucai);
    }
    let best = exported.result.best.clone().unwrap();
    let evaluated = evaluate_teacher_candidate(&c, &r, &best.composed.loadout).unwrap();
    assert!(evaluated.feasible);
    assert_eq!(evaluated.candidate.unwrap().score, best.score);

    let mut rejected = r.clone();
    rejected.constraints.stats.insert(
        "gongji".into(),
        Bounds {
            min: Some(best.composed.stats.gongji + 1),
            max: None,
        },
    );
    let evaluated = evaluate_teacher_candidate(&c, &rejected, &best.composed.loadout).unwrap();
    assert!(!evaluated.feasible);
    assert!(evaluated.candidate.is_none());
}

#[test]
fn json_api_has_strict_input_and_error_envelopes() {
    let c = catalog();
    assert!(matches!(
        call(&c, r#"{"method":"validate"}"#),
        ApiResponse::Ok { .. }
    ));
    for input in [
        r#"{"method":"compose","loadout":{}}"#,
        r#"{"method":"validate","typo":1}"#,
        r#"{"method":"unknown"}"#,
        "bad",
    ] {
        assert!(matches!(call(&c, input), ApiResponse::Error { .. }));
    }
    assert!(toml::from_str::<Stats>("gongjii=1").is_err());
}
#[test]
fn expected_objective_matches_existing_core_and_is_deterministic() {
    if !runtime_child("expected_objective_matches_existing_core_and_is_deterministic") {
        return;
    }
    let c = catalog();
    let r = request();
    let a = optimize(&c, &r, |_| true).unwrap();
    let b = optimize(&c, &r, |_| true).unwrap();
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        serde_json::to_value(&b).unwrap()
    );
    assert!(a.complete);
    assert!(a.delta.unwrap() >= 0.0);
    let best = a.best.unwrap();
    let mut config = r.config;
    config.player = player(&best.composed);
    let core = jpcg_core::host::calc::calculate(config).unwrap();
    assert_eq!(
        best.score,
        core.iter().find(|s| s.skill_name == "徵").unwrap().q as f64
    );
}
#[test]
fn kill_probability_matches_existing_seeded_combo_and_cd_is_never_silent() {
    if !runtime_child("kill_probability_matches_existing_seeded_combo_and_cd_is_never_silent") {
        return;
    }
    let c = catalog();
    let mut r = request();
    r.config.hostile.target_hp = 100_000;
    r.config.hostile.neigong_fangyu = 0;
    r.config.hostile.huajin_dengji = 0;
    r.config.hostile.yujin_dengji = 0;
    r.objective = Objective::KillProbability {
        steps: vec![jpcg_api::ComboStepDTO {
            skill: jpcg_api::SkillPoolItemDTO {
                skill_name: "synthetic-strike".into(),
                base_damage1: 10000,
                base_damage2: 100000,
                atk_xishu: 1.0,
                ..Default::default()
            },
            overrides: None,
        }],
        samples: 1000,
        seed: 42,
        allow_unapplied_cd: false,
    };
    assert!(optimize(&c, &r, |_| true).unwrap_err().contains("CD"));
    if let Objective::KillProbability {
        allow_unapplied_cd, ..
    } = &mut r.objective
    {
        *allow_unapplied_cd = true;
    }
    let a = optimize(&c, &r, |_| true).unwrap();
    let b = optimize(&c, &r, |_| true).unwrap();
    assert_eq!(
        serde_json::to_value(&a).unwrap(),
        serde_json::to_value(&b).unwrap()
    );
    let Objective::KillProbability {
        steps,
        samples,
        seed,
        ..
    } = r.objective
    else {
        panic!()
    };
    let out = jpcg_combo::host::calculate_combo(
        steps,
        player(&a.baseline.composed),
        r.config.hostile,
        r.config.xinfa_config,
        r.config.buff,
        r.config.coefficient,
        r.config.value_set,
        jpcg_combo::engine::ComboConfig {
            samples,
            seed: Some(seed),
        },
    )
    .unwrap();
    assert_eq!(a.baseline.score, out.final_kill_prob);
    assert_eq!(
        a.baseline.tie_break_damage,
        out.total_expected_damage_wan * 10_000.0
    );
    assert!(a.baseline.tie_break_damage > 0.0);
    assert!(
        (0.0..=1.0).contains(&a.baseline.score),
        "击杀率必须在 [0,1]"
    );
    assert!(a.warnings.iter().any(|s| s.contains("CD")));
}
#[test]
fn mismatched_context_and_unsafe_numeric_inputs_are_rejected() {
    if !runtime_child("mismatched_context_and_unsafe_numeric_inputs_are_rejected") {
        return;
    }
    let c = catalog();
    let mut r = request();
    r.config.value_set = Some("missing".into());
    assert!(optimize(&c, &r, |_| true).is_err());
    let mut r = request();
    r.config.xinfa_config.xinfa_nom = "力道".into();
    assert!(optimize(&c, &r, |_| true).is_err());
    let mut r = request();
    r.config.xinfa_config.atk_up = 999.0;
    assert!(optimize(&c, &r, |_| true).is_err());
    let mut r = request();
    r.config.hostile.huajin_dengji = u32::MAX;
    assert!(optimize(&c, &r, |_| true).is_err());
}

#[test]
fn cli_stdout_is_json_and_errors_exit_nonzero() {
    let binary = env!("CARGO_BIN_EXE_gear-opt");
    let output = std::process::Command::new(binary)
        .args([
            "--catalog",
            dir().to_str().unwrap(),
            "optimize",
            "--request",
            dir().join("sample-request.toml").to_str().unwrap(),
        ])
        .env("JPCG_DATA_DIR", dir().parent().unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["complete"], true);
    assert_eq!(result["progress"]["visited"], 32);
    use std::io::Write;
    let mut process = std::process::Command::new(binary)
        .args(["--catalog", dir().to_str().unwrap(), "api"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    process
        .stdin
        .take()
        .unwrap()
        .write_all(b"{\"method\":\"validate\",\"typo\":1}")
        .unwrap();
    let output = process.wait_with_output().unwrap();
    assert!(!output.status.success());
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["status"], "error");
}

#[test]
fn pareto_keeps_damage_survival_tradeoff_and_removes_dominated_results() {
    let mut c = catalog();
    // 合成样例：某项链属性套2用气血换攻击，不引入实战生存公式。
    let t = c
        .templates
        .iter_mut()
        .find(|t| {
            t.choice.slot == Slot::Xianglian && t.choice.tier == Tier::Base && t.choice.variant == 2
        })
        .unwrap();
    t.stats.gongji += 100;
    t.stats.qixue = 0;
    let r = request();
    let out = optimize_with(&c, &r, |v| Ok(v.stats.gongji as f64), |_| true).unwrap();
    assert_eq!(out.pareto.len(), 2);
    assert_ne!(
        out.pareto[0].composed.stats.qixue,
        out.pareto[1].composed.stats.qixue
    );
}

#[test]
fn parallel_and_serial_reject_invalid_budgets_and_constraints_identically() {
    let c = catalog();
    for budget in [0, 1_000_001] {
        let mut req = request();
        req.max_combinations = budget;
        let serial = optimize(&c, &req, |_| true).unwrap_err();
        let parallel = optimize_parallel(&c, &req, &OptimizeProgress::new()).unwrap_err();
        assert_eq!(serial, parallel);
        assert!(serial.contains("max_combinations"));
    }
    let mut req = request();
    req.constraints.required_sets.insert("不存在".into(), 4);
    assert_eq!(
        optimize(&c, &req, |_| true).unwrap_err(),
        optimize_parallel(&c, &req, &OptimizeProgress::new()).unwrap_err()
    );
}

#[test]
fn upper_bounds_keep_feasible_base_tiers_in_both_search_modes() {
    if !runtime_child("upper_bounds_keep_feasible_base_tiers_in_both_search_modes") {
        return;
    }
    let c = catalog();
    let mut r = request();
    r.constraints = Constraints::default();
    r.constraints.sources = vec![Source::Mingjian, Source::Weiwang];
    r.constraints.allow_upgraded = true;
    r.constraints.allow_cross_source_2plus2 = true;
    let head = r
        .loadout
        .choices
        .iter_mut()
        .find(|x| x.slot == Slot::Tou)
        .unwrap();
    head.source = Source::Mingjian;
    head.tier = Tier::Upgraded;
    r.constraints.locked = r
        .loadout
        .choices
        .iter()
        .filter(|x| x.slot != Slot::Tou)
        .cloned()
        .collect();
    r.constraints
        .required_sources
        .insert(Slot::Tou, Source::Mingjian);
    let mut base = r.loadout.clone();
    base.choices
        .iter_mut()
        .find(|x| x.slot == Slot::Tou)
        .unwrap()
        .tier = Tier::Base;
    let base_stats = c.compose(&base).unwrap().stats;
    let max = base_stats.pofang + 5;
    r.constraints.stats.insert(
        "pofang".into(),
        Bounds {
            min: None,
            max: Some(max),
        },
    );
    for out in [
        optimize_with(&c, &r, evaluate, |_| true).unwrap(),
        optimize_parallel(&c, &r, &OptimizeProgress::new()).unwrap(),
    ] {
        assert!(out.complete);
        let best = out.best.expect("base tier satisfies cap");
        assert!(best.composed.stats.pofang <= max);
        assert_eq!(
            best.composed
                .loadout
                .choices
                .iter()
                .find(|c| c.slot == Slot::Tou)
                .unwrap()
                .tier,
            Tier::Base
        );
    }
}

#[test]
fn full_loadout_search_checks_constraints_after_enchants_and_stone() {
    if !runtime_child("full_loadout_search_checks_constraints_after_enchants_and_stone") {
        return;
    }
    let mut c = catalog();
    let mut r = request();
    r.constraints = Constraints::default();
    r.constraints.sources = vec![Source::Mingjian, Source::Weiwang];
    r.constraints.allow_upgraded = true;
    r.constraints.allow_cross_source_2plus2 = true;
    r.constraints.locked = r.loadout.choices.clone();
    r.loadout.enchants.clear();
    r.loadout.wucai = None;
    c.enchants = vec![EnchantDef {
        slot: Slot::Shou,
        id: "pofang".into(),
        name: "破防附魔".into(),
        stats: Stats {
            pofang: 90,
            ..Default::default()
        },
    }];
    c.wucai = vec![WucaiDef {
        id: "stone".into(),
        name: "破防石".into(),
        stats: Stats {
            pofang: 20,
            ..Default::default()
        },
    }];
    let base = c.compose(&r.loadout).unwrap().stats.pofang;
    for min in [base + 1, base + 100] {
        r.constraints.stats.insert(
            "pofang".into(),
            Bounds {
                min: Some(min),
                max: None,
            },
        );
        for out in [
            optimize_with(&c, &r, evaluate, |_| true).unwrap(),
            optimize(&c, &r, |_| true).unwrap(),
            optimize_parallel(&c, &r, &OptimizeProgress::new()).unwrap(),
        ] {
            assert!(out.complete);
            assert_eq!(out.progress.combinations, 4);
            assert!(out.best.unwrap().composed.stats.pofang >= min);
        }
    }
    r.max_combinations = 1;
    let out = optimize_parallel(&c, &r, &OptimizeProgress::new()).unwrap();
    assert!(!out.complete);
    assert_eq!(out.stop_reason, "budget_exhausted");
}

#[test]
fn timeline_overrides_match_desktop_and_both_optimizer_paths() {
    if !runtime_child("timeline_overrides_match_desktop_and_both_optimizer_paths") {
        return;
    }
    let mut c = catalog();
    c.wucai.clear();
    let mut r = request();
    r.constraints.locked = r.loadout.choices.clone();
    let bundle = jpcg_combo::timeline_host::load_combat_bundle("mowen".into()).unwrap();
    let skill = bundle.skills.iter().find(|s| s.skill_name == "宫").unwrap();
    let action = serde_json::json!({"kind":"cast","skill_id":skill.skill_id,"sub_id":skill.sub_id,"skill_name":skill.skill_name});
    let mut timeline: jpcg_api::TimelineRequestDTO=serde_json::from_value(serde_json::json!({
        "skills":bundle.skills,"actions":[action.clone(),action],"window":30.0,
        "player":player(&c.compose(&r.loadout).unwrap()),"hostile":r.config.hostile,"xinfa":r.config.xinfa_config,
        "buff":r.config.buff,"coeff":r.config.coefficient,"value_set":r.config.value_set
    })).unwrap();
    let before = jpcg_combo::timeline_host::calculate_timeline(timeline.clone()).unwrap();
    if let jpcg_api::TimelineActionDTO::Cast { overrides, .. } = &mut timeline.actions[1] {
        *overrides = Some(jpcg_api::StepOverrideDTO {
            base_damage_override: Some(100000.0),
            ..Default::default()
        });
    }
    let desktop = jpcg_combo::timeline_host::calculate_timeline(timeline.clone()).unwrap();
    assert!(desktop.total_damage > before.total_damage);
    r.objective = Objective::Timeline {
        request: timeline,
        metric: TimelineMetric::TotalDamage,
    };
    for out in [
        optimize(&c, &r, |_| true).unwrap(),
        optimize_parallel(&c, &r, &OptimizeProgress::new()).unwrap(),
    ] {
        assert_eq!(out.baseline.score, desktop.total_damage);
    }
}

#[test]
fn allow_upgraded_searches_upgraded_tiers_only() {
    if !runtime_child("allow_upgraded_searches_upgraded_tiers_only") {
        return;
    }
    let c = catalog();
    let mut r = request();
    r.constraints = Constraints::default();
    r.constraints.sources = vec![Source::Weiwang, Source::Mingjian];
    r.constraints.allow_upgraded = true;
    r.constraints.allow_cross_source_2plus2 = true;
    r.max_combinations = 1_000_000;
    for out in [
        optimize(&c, &r, |_| true).unwrap(),
        optimize_parallel(&c, &r, &OptimizeProgress::new()).unwrap(),
    ] {
        assert!(out.complete, "只考虑升级装备后空间应可全量遍历");
        let best = out.best.expect("best");
        assert!(
            best.composed
                .loadout
                .choices
                .iter()
                .all(|ch| ch.tier == Tier::Upgraded),
            "只考虑升级装备"
        );
    }
}

#[test]
fn joint_search_matches_reference_with_arena_haste_and_mandatory_decorations() {
    if !runtime_child("joint_search_matches_reference_with_arena_haste_and_mandatory_decorations") {
        return;
    }
    let mut c = catalog();
    let mut r = request();
    r.loadout.base.zhushuxing = 0;
    r.loadout.base.huixin = 0;
    r.config.hostile.neigong_fangyu = 0;
    r.config.hostile.huajin_dengji = 0;
    r.config.hostile.yujin_dengji = 0;
    r.loadout.enchants.clear();
    r.loadout.wucai = None;
    c.wucai = vec![WucaiDef {
        id: "haste-stone".into(),
        name: "加速石".into(),
        stats: Stats {
            jiasu: 7,
            ..Default::default()
        },
    }];
    c.enchants = vec![
        EnchantDef {
            slot: Slot::Tou,
            id: "slow".into(),
            name: "慢".into(),
            stats: Stats::default(),
        },
        EnchantDef {
            slot: Slot::Tou,
            id: "fast".into(),
            name: "快".into(),
            stats: Stats {
                jiasu: 11,
                ..Default::default()
            },
        },
        EnchantDef {
            slot: Slot::Yi,
            id: "fixed".into(),
            name: "固定".into(),
            stats: Stats {
                jiasu: 13,
                ..Default::default()
            },
        },
    ];
    r.constraints.locked = r.loadout.choices.clone();
    r.constraints
        .required_sets
        .insert("sample-weiwang".into(), 4);
    let haste = c.compose(&r.loadout).unwrap().stats.jiasu + 31;
    r.constraints.stats.insert(
        "jiasu".into(),
        Bounds {
            min: Some(haste),
            max: Some(haste),
        },
    );
    let bundle = jpcg_combo::timeline_host::load_combat_bundle("mowen".into()).unwrap();
    let skill = bundle.skills.iter().find(|s| s.skill_name == "宫").unwrap();
    let action = serde_json::json!({"kind":"cast","skill_id":skill.skill_id,"sub_id":skill.sub_id,"skill_name":skill.skill_name});
    let mut timeline: jpcg_api::TimelineRequestDTO = serde_json::from_value(serde_json::json!({
        "skills": bundle.skills, "actions": [action.clone(),action], "window": 30.0,
        "player": player(&c.compose(&r.loadout).unwrap()), "hostile": r.config.hostile,
        "xinfa": r.config.xinfa_config, "buff": r.config.buff, "coeff": r.config.coefficient,
        "value_set": r.config.value_set, "samples": 50_000
    }))
    .unwrap();
    let prepared = jpcg_combo::timeline_host::prepare_timeline(timeline.clone()).unwrap();
    let mc = jpcg_combo::timeline_host::TimelineTemplate::new(prepared)
        .unwrap()
        .mc_input()
        .unwrap();
    r.config.hostile.target_hp = (mc
        .events
        .iter()
        .map(|e| u64::from(e.g) + u64::from(e.h))
        .sum::<u64>()
        / 2) as u32;
    timeline.hostile = r.config.hostile.clone();
    let expected = r.objective.clone();
    for objective in [
        expected,
        Objective::Timeline {
            request: timeline,
            metric: TimelineMetric::KillProbability,
        },
    ] {
        r.objective = objective;
        let mut reference = r.clone();
        if let Objective::Timeline { request, .. } = &mut reference.objective {
            request.seed = Some(0);
        }
        let brute = optimize(&c, &reference, |_| true).unwrap();
        let progress = OptimizeProgress::new();
        let joint = optimize_joint(&c, &r, &progress).unwrap();
        if matches!(r.objective, Objective::Timeline { .. })
            && std::env::var_os("JPCG_TEST_CPU_ONLY").is_none()
        {
            assert!(
                joint.best.as_ref().unwrap().score > 0.0
                    && joint.best.as_ref().unwrap().score < 1.0
            );
            for backend in jpcg_compute::list_backends()
                .into_iter()
                .filter(|b| b.kind == "wgpu")
                .filter(|b| {
                    std::env::var("JPCG_TEST_WGPU_INDEX")
                        .map_or(true, |index| b.id == format!("wgpu:{index}"))
                })
            {
                let mut gpu_req = r.clone();
                gpu_req.compute = Some(backend.id.clone());
                let gpu = optimize_joint(&c, &gpu_req, &OptimizeProgress::new()).unwrap();
                assert_eq!(
                    gpu.best.as_ref().unwrap().score,
                    joint.best.as_ref().unwrap().score,
                    "{}",
                    backend.label
                );
                assert_eq!(gpu.progress.evaluated, joint.progress.evaluated);
                eprintln!(
                    "Joint search CPU/{} parity passed: {}",
                    backend.id, backend.label
                );
            }
        }
        assert!(joint.complete);
        assert_eq!(joint.progress.visited, joint.progress.combinations);
        assert_eq!(joint.progress.evaluated, 1);
        assert!(progress.done.load(std::sync::atomic::Ordering::Relaxed));
        assert_eq!(joint.baseline.score, brute.baseline.score);
        let best = joint.best.unwrap();
        assert_eq!(best.score, brute.best.unwrap().score);
        assert_eq!(best.composed.stats.jiasu, haste);
        assert_eq!(best.composed.loadout.enchants[&Slot::Yi], "fixed");
        assert_eq!(best.composed.loadout.enchants[&Slot::Tou], "fast");
        assert_eq!(best.composed.set_counts["sample-weiwang"], 5);
    }
    // 零收益装饰与基线同分时，也必须返回佩戴了必选附魔/五彩石的方案。
    r.objective = request().objective;
    r.constraints.stats.clear();
    for enchant in &mut c.enchants {
        enchant.stats = Stats::default();
    }
    for stone in &mut c.wucai {
        stone.stats = Stats::default();
    }
    let tied = optimize_joint(&c, &r, &OptimizeProgress::new())
        .unwrap()
        .best
        .unwrap();
    assert_eq!(tied.composed.loadout.enchants[&Slot::Yi], "fixed");
    assert!(tied.composed.loadout.wucai.is_some());
    // 四件套在当前锁定装备下不可达，应完整结束且无需任何评分。
    r.constraints.required_sets.clear();
    r.constraints
        .required_sets
        .insert("sample-mingjian".into(), 4);
    let joint = optimize_joint(&c, &r, &OptimizeProgress::new()).unwrap();
    assert!(joint.complete);
    assert!(joint.best.is_none());
    assert_eq!(joint.progress.evaluated, 0);
    assert_eq!(joint.progress.visited, joint.progress.combinations);
}

#[test]
fn joint_damage_search_locks_defense_and_scores_every_retained_candidate() {
    if !runtime_child("joint_damage_search_locks_defense_and_scores_every_retained_candidate") {
        return;
    }
    let mut c = catalog();
    let mut r = request();
    c.wucai.clear();
    r.loadout.wucai = None;
    r.loadout.enchants.clear();
    r.constraints.stats.clear();
    r.constraints.locked = r.loadout.choices.clone();
    c.enchants = vec![
        EnchantDef {
            slot: Slot::Yi,
            id: "life".into(),
            name: "life".into(),
            stats: Stats {
                qixue: 100,
                ..Default::default()
            },
        },
        EnchantDef {
            slot: Slot::Yi,
            id: "defense".into(),
            name: "defense".into(),
            stats: Stats {
                huajin: 100,
                ..Default::default()
            },
        },
    ];
    let bundle = jpcg_combo::timeline_host::load_combat_bundle("mowen".into()).unwrap();
    let sk = bundle.skills.iter().find(|s| s.skill_name == "宫").unwrap();
    let timeline = serde_json::from_value(serde_json::json!({
        "skills": bundle.skills,
        "actions":[{"kind":"cast","skill_id":sk.skill_id,"sub_id":sk.sub_id,"skill_name":sk.skill_name}],
        "player":player(&c.compose(&r.loadout).unwrap()),"hostile":r.config.hostile,
        "xinfa":r.config.xinfa_config,"buff":r.config.buff,"coeff":r.config.coefficient,
        "value_set":r.config.value_set,"samples":257,"seed":0
    })).unwrap();
    r.objective = Objective::Timeline {
        request: timeline,
        metric: TimelineMetric::KillProbability,
    };
    let result = optimize_joint(&c, &r, &OptimizeProgress::new()).unwrap();
    assert!(result.complete);
    assert_eq!(result.progress.combinations, 1);
    assert_eq!(result.progress.evaluated, 1);
    assert_eq!(result.mc_evaluations, 1);
    assert_eq!(result.pareto.len(), 1);
    assert_eq!(
        result.best.as_ref().unwrap().composed.loadout.enchants[&Slot::Yi],
        "defense"
    );
    assert!(result.best.unwrap().score <= 1.0);
    // 生存属性成为硬约束时不能折叠，两个保留候选都必须独立评分。
    r.constraints.stats.insert(
        "huajin".into(),
        Bounds {
            min: Some(0),
            max: None,
        },
    );
    let constrained = optimize_joint(&c, &r, &OptimizeProgress::new()).unwrap();
    assert_eq!(constrained.progress.combinations, 2);
    assert_eq!(constrained.progress.evaluated, 2);
    assert_eq!(constrained.mc_evaluations, 2);
    assert_eq!(constrained.pareto.len(), 1);
}

#[test]
fn joint_json_session_matches_direct_engine_and_cli_stdout_is_clean() {
    if !runtime_child("joint_json_session_matches_direct_engine_and_cli_stdout_is_clean") {
        return;
    }
    let mut c = catalog();
    c.wucai.clear();
    let mut r = request();
    r.constraints.locked = r.loadout.choices.clone();
    let expected = optimize_joint(&c, &r, &OptimizeProgress::new()).unwrap();
    let input = serde_json::to_string(&r).unwrap();
    let id: OptimizeJobId =
        serde_json::from_value(host::dispatch(&c, "optimize_joint_start", &input).unwrap())
            .unwrap();
    let input = serde_json::to_string(&id).unwrap();
    let started = std::time::Instant::now();
    loop {
        let status: OptimizeJobStatus =
            serde_json::from_value(host::dispatch(&c, "optimize_joint_poll", &input).unwrap())
                .unwrap();
        if status.done {
            assert!(status.error.is_none());
            assert_eq!(
                serde_json::to_value(status.result.unwrap()).unwrap(),
                serde_json::to_value(&expected).unwrap()
            );
            break;
        }
        assert!(started.elapsed().as_secs() < 10);
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let bundle = jpcg_combo::timeline_host::load_combat_bundle("mowen".into()).unwrap();
    let skill = bundle.skills.iter().find(|s| s.skill_name == "宫").unwrap();
    let timeline=serde_json::from_value(serde_json::json!({
        "skills":bundle.skills,"actions":[{"kind":"cast","skill_id":skill.skill_id,"sub_id":skill.sub_id,"skill_name":skill.skill_name}],
        "player":r.config.player,"hostile":r.config.hostile,"xinfa":r.config.xinfa_config,
        "buff":r.config.buff,"coeff":r.config.coefficient,"value_set":r.config.value_set,"samples":17,"seed":0
    })).unwrap();
    r.objective = Objective::Timeline {
        request: timeline,
        metric: TimelineMetric::KillProbability,
    };
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), serde_json::to_string(&r).unwrap()).unwrap();
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_gear-opt"))
        .args([
            "--catalog",
            dir().to_str().unwrap(),
            "joint",
            "--request",
            file.path().to_str().unwrap(),
            "--seconds",
            "0",
        ])
        .env("JPCG_DATA_DIR", dir().parent().unwrap())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let result: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(result["complete"], false);
    assert_eq!(result["stop_reason"], "cancelled");
}

#[cfg(feature = "engine")]
#[test]
fn mowen_50_weiwang_and_mingjian_armor_stack() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/jpcg_mowen/data");
    if std::env::var_os("JPCG_MOWEN_ARMOR_CHILD").is_none() {
        let status = std::process::Command::new(std::env::current_exe()?)
            .args(["--exact", "mowen_50_weiwang_and_mingjian_armor_stack"])
            .env("JPCG_MOWEN_ARMOR_CHILD", "1")
            .env("JPCG_DATA_DIR", &root)
            .status()?;
        assert!(status.success());
        return Ok(());
    }
    let dir = root.join("mowen/gear");
    let mut catalog = Catalog::load(&dir)?;
    let mut gear: Loadout =
        toml::from_str(&std::fs::read_to_string(dir.join("sample-loadout.toml"))?)?;
    // 冰心头和裤子不参与计数，莫问名剑衣腰、威望手鞋各两件。
    for slot in [Slot::Tou, Slot::Yi, Slot::Yao] {
        select(&mut gear, slot, Source::Mingjian, Tier::Upgraded);
    }
    gear.choices
        .iter_mut()
        .find(|c| c.slot == Slot::Tou)
        .ok_or("缺头部")?
        .school = Some("bingxin".into());
    let out = catalog.compose(&gear)?;
    for id in ["weiwang-armor", "jingji-armor"] {
        assert_eq!(out.set_counts[id], 2);
        assert_eq!(
            out.active_bonuses
                .iter()
                .filter(|b| b.set == id && b.threshold == 2)
                .count(),
            1
        );
    }
    assert!(out.cooldowns.is_empty());
    // 对照组仅替换两套防具的奖励，保留非零属性以满足目录校验。
    for set in catalog.sets.iter_mut().filter(|s| s.kind == SetKind::Armor) {
        for tier in &mut set.tiers {
            tier.bonus2 = Stats {
                gongji: 1,
                ..Default::default()
            };
        }
    }
    let control = catalog.compose(&gear)?;
    assert_eq!(out.stats.huixin, control.stats.huixin + 102);
    assert_eq!(out.stats.pofang, control.stats.pofang + 102);
    Ok(())
}
