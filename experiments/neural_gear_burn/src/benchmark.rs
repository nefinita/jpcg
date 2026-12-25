use crate::{
    batch::Mode,
    data::Dataset,
    engine::{Engine, ProblemEvaluation, SeedVerification},
    sampler::generate_candidates,
    train::load_model,
};
use anyhow::Result;
use burn::{module::Module, prelude::Device};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::Serialize;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Debug, Serialize)]
pub struct MethodSummary {
    pub instances: usize,
    pub optimal_value_hit_rate: f64,
    pub optimal_objective_hit_rate: f64,
    pub exact_best_loadout_rate: f64,
    pub raw_legal_loadout_rate: f64,
    pub fallback_rate: f64,
    pub mean_relative_gap: f64,
    pub mean_selection_gap: f64,
    pub mean_tie_break_damage_gap: f64,
    pub engine_calls: usize,
    pub mean_inference_ms: f64,
    pub p95_inference_ms: f64,
    pub mean_total_ms: f64,
    pub p95_total_ms: f64,
    pub mean_unique_candidates: f64,
    pub mean_legal_candidates: f64,
    pub parameter_count: usize,
    pub checkpoint_bytes: u64,
    pub process_peak_rss_mb: f64,
}

#[derive(Debug, Serialize)]
pub struct BenchmarkInstance {
    pub inference_ms: f64,
    pub total_ms: f64,
    #[serde(flatten)]
    pub evaluation: ProblemEvaluation,
    pub independent_seed: Option<SeedVerification>,
}

#[derive(Debug, Serialize)]
pub struct VerificationSummary {
    pub seed: u64,
    pub samples: u32,
    pub instances: usize,
    pub mean_probability_delta_points: f64,
    pub p95_absolute_probability_delta_points: f64,
    pub mean_damage_delta: f64,
    pub model_not_worse_rate: f64,
}

#[derive(Debug, Serialize)]
pub struct MethodReport {
    pub summary: MethodSummary,
    pub independent_seed: Option<VerificationSummary>,
    pub instances: Vec<BenchmarkInstance>,
}

fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let position = ((sorted.len() - 1) as f64 * p).round() as usize;
    sorted[position]
}

fn peak_rss_mb() -> f64 {
    use std::mem::MaybeUninit;
    let mut usage = MaybeUninit::uninit();
    // getrusage 只读取进程统计，不修改全局计算状态。
    let status = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    if status != 0 {
        return 0.0;
    }
    // 上一行返回成功后 usage 已由操作系统初始化。
    let usage = unsafe { usage.assume_init() };
    #[cfg(target_os = "macos")]
    {
        usage.ru_maxrss as f64 / (1024.0 * 1024.0)
    }
    #[cfg(not(target_os = "macos"))]
    {
        usage.ru_maxrss as f64 / 1024.0
    }
}

fn summarize(
    instances: &[BenchmarkInstance],
    parameter_count: usize,
    checkpoint_bytes: u64,
) -> MethodSummary {
    let n = instances.len().max(1) as f64;
    let inference: Vec<f64> = instances.iter().map(|row| row.inference_ms).collect();
    let total: Vec<f64> = instances.iter().map(|row| row.total_ms).collect();
    MethodSummary {
        instances: instances.len(),
        optimal_value_hit_rate: instances
            .iter()
            .filter(|row| row.evaluation.optimal_value_hit)
            .count() as f64
            / n,
        optimal_objective_hit_rate: instances
            .iter()
            .filter(|row| row.evaluation.optimal_objective_hit)
            .count() as f64
            / n,
        exact_best_loadout_rate: instances
            .iter()
            .filter(|row| row.evaluation.exact_best_loadout)
            .count() as f64
            / n,
        raw_legal_loadout_rate: instances
            .iter()
            .filter(|row| row.evaluation.legal && !row.evaluation.fallback_used)
            .count() as f64
            / n,
        fallback_rate: instances
            .iter()
            .filter(|row| row.evaluation.fallback_used)
            .count() as f64
            / n,
        mean_relative_gap: instances
            .iter()
            .map(|row| row.evaluation.relative_gap)
            .sum::<f64>()
            / n,
        mean_selection_gap: instances
            .iter()
            .map(|row| row.evaluation.selection_gap)
            .sum::<f64>()
            / n,
        mean_tie_break_damage_gap: instances
            .iter()
            .map(|row| row.evaluation.tie_break_damage_gap)
            .sum::<f64>()
            / n,
        engine_calls: instances
            .iter()
            .map(|row| row.evaluation.engine_calls)
            .sum(),
        mean_inference_ms: inference.iter().sum::<f64>() / n,
        p95_inference_ms: percentile(&inference, 0.95),
        mean_total_ms: total.iter().sum::<f64>() / n,
        p95_total_ms: percentile(&total, 0.95),
        mean_unique_candidates: instances
            .iter()
            .map(|row| row.evaluation.unique_candidates as f64)
            .sum::<f64>()
            / n,
        mean_legal_candidates: instances
            .iter()
            .map(|row| row.evaluation.legal_candidates as f64)
            .sum::<f64>()
            / n,
        parameter_count,
        checkpoint_bytes,
        process_peak_rss_mb: peak_rss_mb(),
    }
}

fn summarize_verification(
    instances: &[BenchmarkInstance],
    seed: u64,
) -> Option<VerificationSummary> {
    let rows: Vec<&SeedVerification> = instances
        .iter()
        .filter_map(|row| row.independent_seed.as_ref())
        .collect();
    let first = rows.first()?;
    let n = rows.len() as f64;
    let deltas: Vec<f64> = rows
        .iter()
        .map(|row| row.model_minus_teacher_probability_points.abs())
        .collect();
    Some(VerificationSummary {
        seed,
        samples: first.samples,
        instances: rows.len(),
        mean_probability_delta_points: rows
            .iter()
            .map(|row| row.model_minus_teacher_probability_points)
            .sum::<f64>()
            / n,
        p95_absolute_probability_delta_points: percentile(&deltas, 0.95),
        mean_damage_delta: rows
            .iter()
            .map(|row| row.model_minus_teacher_damage)
            .sum::<f64>()
            / n,
        model_not_worse_rate: rows.iter().filter(|row| row.model_not_worse).count() as f64 / n,
    })
}

pub fn benchmark(
    dataset: &Dataset,
    engine: &Engine,
    checkpoints: &Path,
    output: &Path,
    candidates: usize,
    diffusion_steps: &[usize],
    device: &Device,
    verification_seed: u64,
) -> Result<()> {
    let problems = dataset.indices(2)?;
    let best = dataset.array("best_solutions")?.i64("best_solutions")?;
    let mut methods = vec![
        (Mode::Direct, "direct".to_owned(), 1usize),
        (Mode::Autoregressive, "autoregressive".to_owned(), 1),
    ];
    for steps in diffusion_steps {
        methods.push((Mode::Diffusion, format!("diffusion-{steps}"), *steps));
    }
    let mut reports = BTreeMap::new();
    let best_scores = dataset.array("best_scores")?.f64("best_scores")?;
    let best_damages = dataset
        .array("best_tie_break_damages")?
        .f64("best_tie_break_damages")?;
    for (mode, name, steps) in methods {
        let (model, trained_steps, seed) = load_model(
            checkpoints,
            mode,
            device,
            &dataset.manifest.rotation_fingerprint,
        )?;
        let mut rng = ChaCha8Rng::seed_from_u64(seed + steps as u64 * 1009);
        // 预热 WGPU shader；正式计时测量常驻模型的稳态推理，不把首个方法的编译成本算给它。
        let warmup_problem = problems
            .first()
            .copied()
            .ok_or_else(|| anyhow::anyhow!("测试集为空"))?;
        let _warmup = generate_candidates(
            &model,
            dataset,
            &[warmup_problem],
            1,
            mode,
            trained_steps,
            steps,
            device,
            &mut rng,
        )?;
        let mut rng = ChaCha8Rng::seed_from_u64(seed + steps as u64 * 1009);
        let mut predictions = Vec::with_capacity(problems.len());
        let mut inference_times = Vec::with_capacity(problems.len());
        for problem in problems.iter().copied() {
            let started = Instant::now();
            let generated = generate_candidates(
                &model,
                dataset,
                &[problem],
                candidates,
                mode,
                trained_steps,
                steps,
                device,
                &mut rng,
            )?;
            inference_times.push(started.elapsed().as_secs_f64() * 1000.0);
            predictions.push(
                generated
                    .into_iter()
                    .next()
                    .ok_or_else(|| anyhow::anyhow!("单题生成没有返回候选"))?,
            );
        }
        let mut instances = Vec::new();
        for (row, problem) in problems.iter().copied().enumerate() {
            let evaluation = engine.evaluate(
                &dataset.manifest.problem_ids[problem],
                &dataset.manifest.instances[problem],
                &predictions[row],
                &best[problem * 12..(problem + 1) * 12],
                true,
            )?;
            let independent_seed = engine.verify_seed(
                &dataset.manifest.problem_ids[problem],
                &dataset.manifest.instances[problem],
                &evaluation.prediction,
                &best[problem * 12..(problem + 1) * 12],
                verification_seed,
            )?;
            let total_ms = inference_times[row] + evaluation.engine_ms;
            instances.push(BenchmarkInstance {
                inference_ms: inference_times[row],
                total_ms,
                evaluation,
                independent_seed: Some(independent_seed),
            });
        }
        let checkpoint: PathBuf = checkpoints.join(format!("{}.burnpack", mode.name()));
        let summary = summarize(
            &instances,
            model.num_params(),
            fs::metadata(checkpoint)?.len(),
        );
        let independent_seed = summarize_verification(&instances, verification_seed);
        println!(
            "{name}: hit={:.3} objective_hit={:.3} legal={:.3} selection_gap={:.6}% P95={:.2}ms",
            summary.optimal_value_hit_rate,
            summary.optimal_objective_hit_rate,
            summary.raw_legal_loadout_rate,
            summary.mean_selection_gap * 100.0,
            summary.p95_total_ms
        );
        reports.insert(
            name,
            MethodReport {
                summary,
                independent_seed,
                instances,
            },
        );
    }
    let mut exhaustive_rows = Vec::new();
    for problem in problems.iter().copied() {
        let raw = fs::read_to_string(&dataset.manifest.instances[problem])?;
        let instance: serde_json::Value = serde_json::from_str(&raw)?;
        let elapsed = instance
            .get("teacher_elapsed_ms")
            .and_then(serde_json::Value::as_f64)
            .unwrap_or(0.0);
        let engine_calls = instance
            .get("engine_evaluations")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as usize;
        let visited = instance
            .pointer("/result/progress/visited")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as usize;
        let evaluated = instance
            .pointer("/result/progress/evaluated")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as usize;
        let evaluation = ProblemEvaluation {
            problem_id: dataset.manifest.problem_ids[problem].clone(),
            prediction: best[problem * 12..(problem + 1) * 12].to_vec(),
            legal: true,
            score: Some(best_scores[problem]),
            best_score: best_scores[problem],
            best_tie_break_damage: best_damages[problem],
            tie_break_damage: Some(best_damages[problem]),
            relative_gap: 0.0,
            tie_break_damage_gap: 0.0,
            selection_gap: 0.0,
            optimal_value_hit: true,
            optimal_objective_hit: true,
            exact_best_loadout: true,
            generated_candidates: visited,
            unique_candidates: visited,
            legal_candidates: evaluated,
            engine_calls,
            fallback_used: false,
            engine_ms: elapsed,
            candidates: Vec::new(),
        };
        exhaustive_rows.push(BenchmarkInstance {
            inference_ms: 0.0,
            total_ms: elapsed,
            evaluation,
            independent_seed: None,
        });
    }
    let exhaustive_summary = summarize(&exhaustive_rows, 0, 0);
    reports.insert(
        "exhaustive".to_owned(),
        MethodReport {
            summary: exhaustive_summary,
            independent_seed: None,
            instances: exhaustive_rows,
        },
    );
    fs::create_dir_all(output)?;
    let report = serde_json::json!({
        "schema": 1,
        "backend": "burn-0.22/wgpu",
        "split_unit": "problem_id",
        "rotation_fingerprint": dataset.manifest.rotation_fingerprint,
        "independent_seed_protocol": "对固定 seed 教师最佳配装与模型选中配装使用同一独立 seed、50000 样本复算；不重新声称该 seed 下已穷举全局最优。",
        "test_problem_ids": problems.iter().map(|problem| dataset.manifest.problem_ids[*problem].clone()).collect::<Vec<_>>(),
        "candidate_samples": candidates,
        "fallback": "所有模型候选均非法时重新调用真实固定装饰穷举；raw_legal_loadout_rate 不包含回退成功。",
        "methods": reports,
    });
    fs::write(
        output.join("benchmark.json"),
        serde_json::to_string_pretty(&report)?,
    )?;
    Ok(())
}
