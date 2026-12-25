use anyhow::{Context, Result, bail};
use jpcg_gear::{Catalog, Loadout, Objective, TeacherExport, TimelineMetric};
use serde::Serialize;
use std::{collections::BTreeSet, fs, path::Path, time::Instant};

#[derive(Debug)]
pub struct Engine {
    catalog: Catalog,
}

#[derive(Debug, Serialize, Clone)]
pub struct CandidateResult {
    pub prediction: Vec<i64>,
    pub legal: bool,
    pub score: Option<f64>,
    pub tie_break_damage: Option<f64>,
}

#[derive(Debug, Serialize, Clone)]
pub struct SeedVerification {
    pub problem_id: String,
    pub seed: u64,
    pub samples: u32,
    pub teacher_score: f64,
    pub teacher_tie_break_damage: f64,
    pub model_score: f64,
    pub model_tie_break_damage: f64,
    pub model_minus_teacher_probability_points: f64,
    pub model_minus_teacher_damage: f64,
    pub model_not_worse: bool,
}

#[derive(Debug, Serialize)]
pub struct ProblemEvaluation {
    pub problem_id: String,
    pub prediction: Vec<i64>,
    pub legal: bool,
    pub score: Option<f64>,
    pub best_score: f64,
    pub best_tie_break_damage: f64,
    pub tie_break_damage: Option<f64>,
    pub relative_gap: f64,
    pub tie_break_damage_gap: f64,
    /// 选模口径：击杀率差距优先，击杀率相同再加入总伤差距。
    pub selection_gap: f64,
    pub optimal_value_hit: bool,
    pub optimal_objective_hit: bool,
    pub exact_best_loadout: bool,
    pub generated_candidates: usize,
    pub unique_candidates: usize,
    pub legal_candidates: usize,
    pub engine_calls: usize,
    pub fallback_used: bool,
    pub engine_ms: f64,
    pub candidates: Vec<CandidateResult>,
}

impl Engine {
    pub fn load(path: &Path) -> Result<Self> {
        let catalog = Catalog::load(path).map_err(|error| anyhow::anyhow!(error))?;
        Ok(Self { catalog })
    }

    fn instance(path: &Path) -> Result<TeacherExport> {
        let raw = fs::read_to_string(path).with_context(|| format!("读取 {}", path.display()))?;
        serde_json::from_str(&raw).with_context(|| format!("解析 {}", path.display()))
    }

    pub fn loadout(instance: &TeacherExport, prediction: &[i64]) -> Result<Loadout> {
        if prediction.len() != instance.candidates.len() {
            bail!("预测部位数与候选池不一致");
        }
        let mut loadout = instance.request.loadout.clone();
        loadout.choices.clear();
        for (slot, selected) in prediction.iter().copied().enumerate() {
            let index = usize::try_from(selected).map_err(|_| anyhow::anyhow!("负候选索引"))?;
            let template = instance.candidates[slot]
                .get(index)
                .ok_or_else(|| anyhow::anyhow!("候选索引越界"))?;
            loadout.choices.push(template.choice.clone());
        }
        Ok(loadout)
    }

    pub fn evaluate(
        &self,
        problem_id: &str,
        instance_path: &Path,
        predictions: &[Vec<i64>],
        best_solution: &[i64],
        fallback: bool,
    ) -> Result<ProblemEvaluation> {
        let instance = Self::instance(instance_path)?;
        let best = instance
            .result
            .best
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("教师没有最佳解"))?;
        if !instance.result.complete || instance.result.stop_reason != "exhausted" {
            bail!("教师不是完整穷举结果");
        }
        let started = Instant::now();
        let mut seen = BTreeSet::new();
        let mut candidates = Vec::new();
        let mut selected: Option<CandidateResult> = None;
        for prediction in predictions {
            if !seen.insert(prediction.clone()) {
                continue;
            }
            let loadout = Self::loadout(&instance, prediction)?;
            let evaluated =
                jpcg_gear::evaluate_teacher_candidate(&self.catalog, &instance.request, &loadout)
                    .map_err(|error| anyhow::anyhow!(error))?;
            let candidate = if let Some(scored) = evaluated.candidate {
                CandidateResult {
                    prediction: prediction.clone(),
                    legal: true,
                    score: Some(scored.score),
                    tie_break_damage: Some(scored.tie_break_damage),
                }
            } else {
                CandidateResult {
                    prediction: prediction.clone(),
                    legal: false,
                    score: None,
                    tie_break_damage: None,
                }
            };
            let better = match (&selected, candidate.score, candidate.tie_break_damage) {
                (None, Some(_), Some(_)) => true,
                (Some(current), Some(score), Some(damage)) => {
                    let current_score = current.score.unwrap_or(f64::NEG_INFINITY);
                    let current_damage = current.tie_break_damage.unwrap_or(f64::NEG_INFINITY);
                    score > current_score || (score == current_score && damage > current_damage)
                }
                _ => false,
            };
            if better {
                selected = Some(candidate.clone());
            }
            candidates.push(candidate);
        }
        let unique_candidates = candidates.len();
        let legal_candidates = candidates
            .iter()
            .filter(|candidate| candidate.legal)
            .count();
        let mut fallback_used = false;
        let mut engine_calls = legal_candidates;
        if selected.is_none() && fallback {
            fallback_used = true;
            let exported = jpcg_gear::export_teacher(&self.catalog, &instance.request, 1)
                .map_err(|error| anyhow::anyhow!(error))?;
            let fallback_best = exported
                .result
                .best
                .ok_or_else(|| anyhow::anyhow!("真实穷举回退没有合法解"))?;
            let prediction = best_solution.to_vec();
            selected = Some(CandidateResult {
                prediction,
                legal: true,
                score: Some(fallback_best.score),
                tie_break_damage: Some(fallback_best.tie_break_damage),
            });
            engine_calls += exported.engine_evaluations as usize;
        }
        let legal = selected.is_some();
        let score = selected.as_ref().and_then(|candidate| candidate.score);
        let damage = selected
            .as_ref()
            .and_then(|candidate| candidate.tie_break_damage);
        let relative_gap = score.map_or(1.0, |value| {
            (best.score - value) / best.score.abs().max(1.0e-12)
        });
        let optimal_value_hit = score
            .is_some_and(|value| (value - best.score).abs() <= 1.0e-9 * best.score.abs().max(1.0));
        let tie_break_damage_gap = damage.map_or(1.0, |value| {
            (best.tie_break_damage - value) / best.tie_break_damage.abs().max(1.0)
        });
        let optimal_objective_hit = optimal_value_hit
            && damage.is_some_and(|value| {
                (value - best.tie_break_damage).abs()
                    <= 1.0e-9 * best.tie_break_damage.abs().max(1.0)
            });
        let selection_gap = relative_gap
            + if optimal_value_hit {
                tie_break_damage_gap.max(0.0)
            } else {
                0.0
            };
        let exact_best_loadout = selected
            .as_ref()
            .is_some_and(|candidate| candidate.prediction == best_solution);
        Ok(ProblemEvaluation {
            problem_id: problem_id.to_owned(),
            prediction: selected
                .as_ref()
                .map(|candidate| candidate.prediction.clone())
                .unwrap_or_default(),
            legal,
            score,
            best_score: best.score,
            best_tie_break_damage: best.tie_break_damage,
            tie_break_damage: damage,
            relative_gap,
            tie_break_damage_gap,
            selection_gap,
            optimal_value_hit,
            optimal_objective_hit,
            exact_best_loadout,
            generated_candidates: predictions.len(),
            unique_candidates,
            legal_candidates,
            engine_calls,
            fallback_used,
            engine_ms: started.elapsed().as_secs_f64() * 1000.0,
            candidates,
        })
    }

    pub fn verify_seed(
        &self,
        problem_id: &str,
        instance_path: &Path,
        prediction: &[i64],
        teacher_solution: &[i64],
        seed: u64,
    ) -> Result<SeedVerification> {
        let mut instance = Self::instance(instance_path)?;
        let Objective::Timeline { request, metric } = &mut instance.request.objective else {
            bail!("独立 seed 复算只支持时间轴目标");
        };
        if *metric != TimelineMetric::KillProbability || request.samples != 50_000 {
            bail!("独立 seed 复算要求时间轴击杀率与 50000 样本");
        }
        request.seed = Some(seed);
        let samples = request.samples;
        let teacher_loadout = Self::loadout(&instance, teacher_solution)?;
        let model_loadout = Self::loadout(&instance, prediction)?;
        let teacher = jpcg_gear::evaluate_teacher_candidate(
            &self.catalog,
            &instance.request,
            &teacher_loadout,
        )
        .map_err(|error| anyhow::anyhow!(error))?
        .candidate
        .ok_or_else(|| anyhow::anyhow!("独立 seed 教师配装不合法"))?;
        let model =
            jpcg_gear::evaluate_teacher_candidate(&self.catalog, &instance.request, &model_loadout)
                .map_err(|error| anyhow::anyhow!(error))?
                .candidate
                .ok_or_else(|| anyhow::anyhow!("独立 seed 模型配装不合法"))?;
        let model_not_worse = model.score > teacher.score
            || (model.score == teacher.score && model.tie_break_damage >= teacher.tie_break_damage);
        Ok(SeedVerification {
            problem_id: problem_id.to_owned(),
            seed,
            samples,
            teacher_score: teacher.score,
            teacher_tie_break_damage: teacher.tie_break_damage,
            model_score: model.score,
            model_tie_break_damage: model.tie_break_damage,
            model_minus_teacher_probability_points: (model.score - teacher.score) * 100.0,
            model_minus_teacher_damage: model.tie_break_damage - teacher.tie_break_damage,
            model_not_worse,
        })
    }
}
