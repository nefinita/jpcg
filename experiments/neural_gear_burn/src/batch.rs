use crate::data::Dataset;
use anyhow::{Result, bail};
use burn::{
    prelude::{Device, Tensor},
    tensor::{Bool, Int, TensorData},
};
use rand::Rng;

pub const SLOTS: usize = 12;
pub const JIASU_STAT: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Direct,
    Autoregressive,
    Diffusion,
}

impl Mode {
    pub fn parse(value: &str) -> Result<Self> {
        match value {
            "direct" => Ok(Self::Direct),
            "autoregressive" => Ok(Self::Autoregressive),
            "diffusion" => Ok(Self::Diffusion),
            _ => bail!("未知模型: {value}"),
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Autoregressive => "autoregressive",
            Self::Diffusion => "diffusion",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Entry {
    pub problem: usize,
    pub target: Vec<i64>,
    pub state: Vec<i64>,
    pub visible: Vec<bool>,
    pub timestep: i64,
    pub loss_mask: Vec<bool>,
    pub weight: f32,
    /// 同一遮盖状态下的教师偏好：+1 表示 preference_target 优于当前 target。
    pub preference_target: Vec<i64>,
    pub preference_direction: f32,
}

pub struct HostBatch {
    pub batch: usize,
    pub slots: usize,
    pub candidates: usize,
    numeric: Vec<f32>,
    dynamic: Vec<f32>,
    condition: Vec<f32>,
    pool: Vec<bool>,
    state_ids: Vec<i64>,
    slot_ids: Vec<i64>,
    timestep: Vec<i64>,
    target: Vec<i64>,
    loss_mask: Vec<bool>,
    weights: Vec<f32>,
    preference_target: Vec<i64>,
    preference_direction: Vec<f32>,
    preference_mask: Vec<bool>,
}

pub struct TensorBatch {
    pub numeric: Tensor<4>,
    pub dynamic: Tensor<4>,
    pub condition: Tensor<2>,
    pub pool: Tensor<3, Bool>,
    pub state_ids: Tensor<3, Int>,
    pub slot_ids: Tensor<2, Int>,
    pub timestep: Tensor<1, Int>,
    pub target: Tensor<2, Int>,
    pub loss_mask: Tensor<2, Bool>,
    pub weights: Tensor<1>,
    pub preference_target: Tensor<2, Int>,
    pub preference_direction: Tensor<1>,
    pub preference_mask: Tensor<2, Bool>,
}

impl HostBatch {
    pub fn build(dataset: &Dataset, entries: &[Entry]) -> Result<Self> {
        if entries.is_empty() {
            bail!("空 batch");
        }
        let numeric = dataset.array("numeric")?;
        let condition = dataset.array("condition")?;
        let set_membership = dataset.array("set_membership")?;
        let required_sets = dataset.array("required_set_counts")?;
        let n = numeric.shape[0];
        let slots = numeric.shape[1];
        let candidates = numeric.shape[2];
        let numeric_dim = numeric.shape[3];
        let condition_dim = condition.shape[1];
        let sets = set_membership.shape[3];
        let dynamic_dim = 3 + sets * 3;
        if slots != SLOTS || required_sets.shape != vec![n, sets] {
            bail!("约束数组形状不一致");
        }
        let numeric_values = numeric.f32("numeric")?;
        let pool_values = dataset.array("pool_mask")?.u8("pool_mask")?;
        let condition_values = condition.f32("condition")?;
        let fixed = dataset.array("fixed_solutions")?.i64("fixed_solutions")?;
        let fixed_mask = dataset.array("fixed_mask")?.u8("fixed_mask")?;
        let raw_stats = dataset.array("raw_stats")?.f32("raw_stats")?;
        let fixed_stats = dataset.array("fixed_stats")?.f32("fixed_stats")?;
        let jiasu_min = dataset.array("jiasu_min")?.f32("jiasu_min")?;
        let additive = dataset
            .array("jiasu_is_additive")?
            .u8("jiasu_is_additive")?;
        let members = set_membership.f32("set_membership")?;
        let required = required_sets.f32("required_set_counts")?;
        let batch = entries.len();
        let mut output = Self {
            batch,
            slots,
            candidates,
            numeric: Vec::with_capacity(batch * slots * candidates * numeric_dim),
            dynamic: Vec::with_capacity(batch * slots * candidates * dynamic_dim),
            condition: Vec::with_capacity(batch * condition_dim),
            pool: Vec::with_capacity(batch * slots * candidates),
            state_ids: Vec::with_capacity(batch * slots * candidates),
            slot_ids: Vec::with_capacity(batch * slots),
            timestep: Vec::with_capacity(batch),
            target: Vec::with_capacity(batch * slots),
            loss_mask: Vec::with_capacity(batch * slots),
            weights: Vec::with_capacity(batch),
            preference_target: Vec::with_capacity(batch * slots),
            preference_direction: Vec::with_capacity(batch),
            preference_mask: Vec::with_capacity(batch * slots),
        };
        for entry in entries {
            let p = entry.problem;
            if p >= n
                || entry.target.len() != slots
                || entry.state.len() != slots
                || entry.visible.len() != slots
                || entry.loss_mask.len() != slots
            {
                bail!("训练条目形状或问题索引错误");
            }
            let numeric_base = p * slots * candidates * numeric_dim;
            output.numeric.extend_from_slice(
                &numeric_values[numeric_base..numeric_base + slots * candidates * numeric_dim],
            );
            let condition_base = p * condition_dim;
            output.condition.extend_from_slice(
                &condition_values[condition_base..condition_base + condition_dim],
            );
            output.weights.push(entry.weight);
            output.timestep.push(entry.timestep);
            output.target.extend_from_slice(&entry.target);
            output.loss_mask.extend_from_slice(&entry.loss_mask);
            if entry.preference_target.len() != slots {
                bail!("偏好目标形状错误");
            }
            output
                .preference_target
                .extend_from_slice(&entry.preference_target);
            output.preference_direction.push(entry.preference_direction);
            for slot in 0..slots {
                output.slot_ids.push(slot as i64);
                if fixed_mask[p * slots + slot] != 0 {
                    let locked = fixed[p * slots + slot];
                    if !entry.visible[slot] || entry.state[slot] != locked {
                        bail!("锁定部位在输入状态中不可见或被修改");
                    }
                }
            }
            let raw_base = p * slots * candidates * 16;
            let pool_base = p * slots * candidates;
            let member_base = p * slots * candidates * sets;
            let mut max_jiasu = vec![0.0f32; slots];
            let mut set_possible = vec![vec![false; sets]; slots];
            for slot in 0..slots {
                for candidate in 0..candidates {
                    let index = pool_base + slot * candidates + candidate;
                    if pool_values[index] == 0 {
                        continue;
                    }
                    let jiasu =
                        raw_stats[raw_base + (slot * candidates + candidate) * 16 + JIASU_STAT];
                    max_jiasu[slot] = max_jiasu[slot].max(jiasu);
                    for set in 0..sets {
                        set_possible[slot][set] |= members
                            [member_base + (slot * candidates + candidate) * sets + set]
                            > 0.5;
                    }
                }
            }
            let mut known_jiasu = fixed_stats[p * 16 + JIASU_STAT];
            let mut known_sets = vec![0.0f32; sets];
            for slot in 0..slots {
                if !entry.visible[slot] {
                    continue;
                }
                let selected = usize::try_from(entry.state[slot]).unwrap_or(candidates);
                if selected >= candidates
                    || pool_values[pool_base + slot * candidates + selected] == 0
                {
                    bail!("可见状态的候选索引越界或落在 padding");
                }
                known_jiasu +=
                    raw_stats[raw_base + (slot * candidates + selected) * 16 + JIASU_STAT];
                for set in 0..sets {
                    known_sets[set] +=
                        members[member_base + (slot * candidates + selected) * sets + set];
                }
            }
            let minimum = jiasu_min[p];
            for slot in 0..slots {
                let selected = usize::try_from(entry.state[slot]).unwrap_or(candidates);
                let selected_jiasu = if entry.visible[slot] && selected < candidates {
                    raw_stats[raw_base + (slot * candidates + selected) * 16 + JIASU_STAT]
                } else {
                    0.0
                };
                let unknown_jiasu: f32 = (0..slots)
                    .filter(|other| *other != slot && !entry.visible[*other])
                    .map(|other| max_jiasu[other])
                    .sum();
                for candidate in 0..candidates {
                    let flat = slot * candidates + candidate;
                    let real = pool_values[pool_base + flat] != 0;
                    let candidate_jiasu = raw_stats[raw_base + flat * 16 + JIASU_STAT];
                    let upper_jiasu =
                        known_jiasu - selected_jiasu + candidate_jiasu + unknown_jiasu;
                    let mut feasible = real;
                    if real && minimum > 0.0 {
                        if additive[p] == 0 {
                            bail!("套装奖励含加速，不能启用线性安全上界");
                        }
                        feasible &= upper_jiasu + 1.0e-4 >= minimum;
                    }
                    output
                        .dynamic
                        .push((minimum - known_jiasu).max(0.0) / 1024.0);
                    output.dynamic.push(candidate_jiasu / 1024.0);
                    output.dynamic.push((upper_jiasu - minimum) / 1024.0);
                    for set in 0..sets {
                        let selected_membership = if entry.visible[slot] && selected < candidates {
                            members[member_base + (slot * candidates + selected) * sets + set]
                        } else {
                            0.0
                        };
                        let candidate_membership = members[member_base + flat * sets + set];
                        let unknown = (0..slots)
                            .filter(|other| {
                                *other != slot
                                    && !entry.visible[*other]
                                    && set_possible[*other][set]
                            })
                            .count() as f32;
                        let upper =
                            known_sets[set] - selected_membership + candidate_membership + unknown;
                        let needed = required[p * sets + set];
                        if needed > 0.0 {
                            feasible &= upper + 1.0e-4 >= needed;
                        }
                        output
                            .dynamic
                            .push((needed - known_sets[set]).max(0.0) / 6.0);
                        output.dynamic.push(candidate_membership);
                        output.dynamic.push((upper - needed) / 6.0);
                    }
                    output.pool.push(feasible);
                    let state_id = if !entry.visible[slot] {
                        2
                    } else if selected == candidate {
                        1
                    } else {
                        0
                    };
                    output.state_ids.push(state_id);
                }
            }
            // 无法完成的中间状态不送入全屏蔽行；生成器会在真实验证和回退中处理。
            for slot in 0..slots {
                let range = output.pool.len() - slots * candidates + slot * candidates
                    ..output.pool.len() - slots * candidates + (slot + 1) * candidates;
                if !output.pool[range.clone()].iter().any(|value| *value) {
                    for candidate in 0..candidates {
                        let index = range.start + candidate;
                        output.pool[index] =
                            pool_values[pool_base + slot * candidates + candidate] != 0;
                    }
                }
            }
            let pool_start = output.pool.len() - slots * candidates;
            for slot in 0..slots {
                let target = usize::try_from(entry.target[slot]).unwrap_or(candidates);
                let preferred =
                    usize::try_from(entry.preference_target[slot]).unwrap_or(candidates);
                let target_valid =
                    target < candidates && output.pool[pool_start + slot * candidates + target];
                let preferred_valid = preferred < candidates
                    && output.pool[pool_start + slot * candidates + preferred];
                output
                    .preference_mask
                    .push(entry.loss_mask[slot] && target_valid && preferred_valid);
            }
        }
        Ok(output)
    }

    pub fn tensors(self, device: &Device) -> TensorBatch {
        let b = self.batch;
        let s = self.slots;
        let k = self.candidates;
        let d = self.numeric.len() / (b * s * k);
        let dynamic_dim = self.dynamic.len() / (b * s * k);
        let condition_dim = self.condition.len() / b;
        TensorBatch {
            numeric: Tensor::from_data(TensorData::new(self.numeric, [b, s, k, d]), device),
            dynamic: Tensor::from_data(
                TensorData::new(self.dynamic, [b, s, k, dynamic_dim]),
                device,
            ),
            condition: Tensor::from_data(
                TensorData::new(self.condition, [b, condition_dim]),
                device,
            ),
            pool: Tensor::from_data(TensorData::new(self.pool, [b, s, k]), device),
            state_ids: Tensor::from_data(TensorData::new(self.state_ids, [b, s, k]), device),
            slot_ids: Tensor::from_data(TensorData::new(self.slot_ids, [b, s]), device),
            timestep: Tensor::from_data(TensorData::new(self.timestep, [b]), device),
            target: Tensor::from_data(TensorData::new(self.target, [b, s]), device),
            loss_mask: Tensor::from_data(TensorData::new(self.loss_mask, [b, s]), device),
            weights: Tensor::from_data(TensorData::new(self.weights, [b]), device),
            preference_target: Tensor::from_data(
                TensorData::new(self.preference_target, [b, s]),
                device,
            ),
            preference_direction: Tensor::from_data(
                TensorData::new(self.preference_direction, [b]),
                device,
            ),
            preference_mask: Tensor::from_data(
                TensorData::new(self.preference_mask, [b, s]),
                device,
            ),
        }
    }
}

impl TensorBatch {
    pub fn loss(self, model: &crate::model::GearModel, ranking_weight: f32) -> Tensor<1> {
        let logits = model.forward(
            self.numeric,
            self.dynamic,
            self.condition,
            self.pool,
            self.state_ids,
            self.slot_ids,
            self.timestep,
        );
        let log_prob = burn::tensor::activation::log_softmax(logits, 2);
        let cross_entropy = crate::model::masked_cross_entropy_from_log_prob(
            log_prob.clone(),
            self.target.clone(),
            self.loss_mask.clone(),
            self.weights,
        );
        let preference = crate::model::masked_preference_loss(
            log_prob,
            self.target,
            self.preference_target,
            self.preference_mask,
            self.preference_direction,
        );
        cross_entropy + preference * ranking_weight
    }
}

#[derive(Debug, Clone)]
pub struct TrainingRow {
    pub problem: usize,
    pub solution: usize,
    /// 由两级目标相对最佳解的质量确定，不再统一采用 best=2、其他=1。
    pub weight: f32,
    pub preference_direction: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quality {
    pub score: f64,
    pub tie_break_damage: f64,
}

/// 严格两级目标：击杀率先比较；仅击杀率相同才比较期望总伤。
pub fn compare_quality(left: Quality, right: Quality) -> std::cmp::Ordering {
    left.score
        .total_cmp(&right.score)
        .then_with(|| left.tie_break_damage.total_cmp(&right.tie_break_damage))
}

fn quality_weight(current: Quality, best: Quality, kill_probability: bool) -> f32 {
    let primary_scale = if kill_probability {
        0.01
    } else {
        (best.score.abs() * 0.01).max(1.0e-6)
    };
    let regret = if current.score != best.score {
        ((best.score - current.score).max(0.0) / primary_scale).min(100.0)
    } else {
        let damage_scale = (best.tie_break_damage.abs() * 0.01).max(1.0);
        ((best.tie_break_damage - current.tie_break_damage).max(0.0) / damage_scale).min(100.0)
    };
    (-0.5 * regret).exp() as f32
}

pub fn training_rows(dataset: &Dataset, split: i64) -> Result<Vec<TrainingRow>> {
    let solutions = dataset.array("solutions")?;
    let top_k = solutions.shape[1];
    let masks = dataset.array("solution_mask")?.u8("solution_mask")?;
    let scores = dataset.array("scores")?.f64("scores")?;
    let damages = dataset
        .array("tie_break_damages")?
        .f64("tie_break_damages")?;
    let best_scores = dataset.array("best_scores")?.f64("best_scores")?;
    let best_damages = dataset
        .array("best_tie_break_damages")?
        .f64("best_tie_break_damages")?;
    let kill_probability = dataset.manifest.objective == "timeline:kill_probability";
    let mut rows = Vec::new();
    for problem in dataset.indices(split)? {
        let best = Quality {
            score: best_scores[problem],
            tie_break_damage: best_damages[problem],
        };
        for solution in 0..top_k {
            if masks[problem * top_k + solution] == 0 {
                continue;
            }
            let index = problem * top_k + solution;
            let current = Quality {
                score: scores[index],
                tie_break_damage: damages[index],
            };
            let ordering = compare_quality(current, best);
            if ordering == std::cmp::Ordering::Greater {
                bail!("Top-K 中存在优于教师最佳解的条目");
            }
            rows.push(TrainingRow {
                problem,
                solution,
                weight: quality_weight(current, best, kill_probability),
                preference_direction: if ordering == std::cmp::Ordering::Less {
                    1.0
                } else {
                    0.0
                },
            });
        }
    }
    if rows.is_empty() {
        bail!("数据划分 {split} 没有教师解");
    }
    Ok(rows)
}

pub fn training_entries(
    dataset: &Dataset,
    rows: &[TrainingRow],
    mode: Mode,
    diffusion_steps: usize,
    rng: &mut impl Rng,
) -> Result<Vec<Entry>> {
    let solutions = dataset.array("solutions")?;
    let values = solutions.i64("solutions")?;
    let top_k = solutions.shape[1];
    let fixed = dataset.array("fixed_solutions")?.i64("fixed_solutions")?;
    let fixed_mask = dataset.array("fixed_mask")?.u8("fixed_mask")?;
    let best = dataset.array("best_solutions")?.i64("best_solutions")?;
    let mut entries = Vec::new();
    for row in rows {
        let p = row.problem;
        let offset = (p * top_k + row.solution) * SLOTS;
        let target = values[offset..offset + SLOTS].to_vec();
        let preference_target = best[p * SLOTS..(p + 1) * SLOTS].to_vec();
        let preference_direction = row.preference_direction;
        let locked: Vec<bool> = (0..SLOTS)
            .map(|slot| fixed_mask[p * SLOTS + slot] != 0)
            .collect();
        match mode {
            Mode::Direct => {
                let visible = locked.clone();
                let state = (0..SLOTS)
                    .map(|slot| {
                        if visible[slot] {
                            fixed[p * SLOTS + slot]
                        } else {
                            0
                        }
                    })
                    .collect();
                let loss_mask = locked.iter().map(|value| !*value).collect();
                entries.push(Entry {
                    problem: p,
                    target,
                    state,
                    visible,
                    timestep: 0,
                    loss_mask,
                    weight: row.weight,
                    preference_target,
                    preference_direction,
                });
            }
            Mode::Diffusion => {
                let timestep = rng.random_range(1..=diffusion_steps);
                let probability = timestep as f32 / diffusion_steps as f32;
                let visible: Vec<bool> = (0..SLOTS)
                    .map(|slot| locked[slot] || rng.random::<f32>() >= probability)
                    .collect();
                let mut visible = visible;
                if visible.iter().all(|value| *value) && locked.iter().any(|value| !*value) {
                    let choices: Vec<usize> = (0..SLOTS).filter(|slot| !locked[*slot]).collect();
                    let position = rng.random_range(0..choices.len());
                    visible[choices[position]] = false;
                }
                let state = (0..SLOTS)
                    .map(|slot| if visible[slot] { target[slot] } else { 0 })
                    .collect();
                let loss_mask = (0..SLOTS).map(|slot| !visible[slot]).collect();
                entries.push(Entry {
                    problem: p,
                    target,
                    state,
                    visible,
                    timestep: timestep as i64,
                    loss_mask,
                    weight: row.weight,
                    preference_target,
                    preference_direction,
                });
            }
            Mode::Autoregressive => {
                for position in 0..SLOTS {
                    if locked[position] {
                        continue;
                    }
                    let visible: Vec<bool> = (0..SLOTS)
                        .map(|slot| locked[slot] || slot < position)
                        .collect();
                    let state = (0..SLOTS)
                        .map(|slot| if visible[slot] { target[slot] } else { 0 })
                        .collect();
                    let mut loss_mask = vec![false; SLOTS];
                    loss_mask[position] = true;
                    entries.push(Entry {
                        problem: p,
                        target: target.clone(),
                        state,
                        visible,
                        timestep: 0,
                        loss_mask,
                        weight: row.weight,
                        preference_target: preference_target.clone(),
                        preference_direction,
                    });
                }
            }
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kill_probability_is_strictly_lexicographic() {
        let high_damage = Quality {
            score: 1.0,
            tie_break_damage: 28_000.0,
        };
        let low_damage = Quality {
            score: 1.0,
            tie_break_damage: 26_000.0,
        };
        assert_eq!(
            compare_quality(high_damage, low_damage),
            std::cmp::Ordering::Greater
        );
        let nearly_certain = Quality {
            score: 0.9998,
            tie_break_damage: 100_000.0,
        };
        assert_eq!(
            compare_quality(low_damage, nearly_certain),
            std::cmp::Ordering::Greater
        );
        assert!(quality_weight(low_damage, high_damage, true) < 1.0);
        assert_eq!(quality_weight(high_damage, high_damage, true), 1.0);
    }
}
