use crate::{
    batch::{Entry, HostBatch, Mode, SLOTS},
    data::Dataset,
    model::GearModel,
};
use anyhow::{Result, bail};
use burn::prelude::{Device, Tensor};
use rand::Rng;

fn logits_for(
    model: &GearModel,
    dataset: &Dataset,
    entries: &[Entry],
    device: &Device,
) -> Result<Vec<f32>> {
    let host = HostBatch::build(dataset, entries)?;
    let batch = host.batch;
    let slots = host.slots;
    let candidates = host.candidates;
    let input = host.tensors(device);
    let logits = model.forward(
        input.numeric,
        input.dynamic,
        input.condition,
        input.pool,
        input.state_ids,
        input.slot_ids,
        input.timestep,
    );
    let values = logits.into_data().try_to_vec::<f32>()?;
    if values.len() != batch * slots * candidates || values.iter().any(|value| value.is_nan()) {
        bail!("模型输出长度异常或包含 NaN");
    }
    Ok(values)
}

fn draw(logits: &[f32], rng: &mut impl Rng, sample: bool) -> Result<i64> {
    let mut best = None;
    let mut maximum = f32::NEG_INFINITY;
    for (index, value) in logits.iter().copied().enumerate() {
        if value > -1.0e8 && value.is_finite() && (maximum == f32::NEG_INFINITY || value > maximum)
        {
            maximum = value;
            best = Some(index);
        }
    }
    let best = best.ok_or_else(|| anyhow::anyhow!("部位没有可用候选"))?;
    if !sample {
        return Ok(best as i64);
    }
    let mut sum = 0.0f32;
    let weights: Vec<f32> = logits
        .iter()
        .map(|value| {
            if *value > -1.0e8 && value.is_finite() {
                let weight = (*value - maximum).exp();
                sum += weight;
                weight
            } else {
                0.0
            }
        })
        .collect();
    if !sum.is_finite() || sum <= 0.0 {
        bail!("类别分布无效");
    }
    let mut cursor = rng.random::<f32>() * sum;
    for (index, weight) in weights.iter().enumerate() {
        cursor -= *weight;
        if cursor <= 0.0 {
            return Ok(index as i64);
        }
    }
    Ok(best as i64)
}

fn entries(
    dataset: &Dataset,
    problems: &[usize],
    samples: usize,
    states: &[Vec<Vec<i64>>],
    visible: &[Vec<Vec<bool>>],
    timestep: i64,
) -> Result<Vec<Entry>> {
    let fixed = dataset.array("fixed_solutions")?.i64("fixed_solutions")?;
    let mut result = Vec::with_capacity(problems.len() * samples);
    for (row, problem) in problems.iter().copied().enumerate() {
        for sample in 0..samples {
            let state = &states[row][sample];
            let shown = &visible[row][sample];
            result.push(Entry {
                problem,
                target: state.clone(),
                state: state.clone(),
                visible: shown.clone(),
                timestep,
                loss_mask: vec![false; SLOTS],
                weight: 1.0,
                preference_target: state.clone(),
                preference_direction: 0.0,
            });
            for slot in 0..SLOTS {
                if dataset.array("fixed_mask")?.u8("fixed_mask")?[problem * SLOTS + slot] != 0
                    && (!shown[slot] || state[slot] != fixed[problem * SLOTS + slot])
                {
                    bail!("生成状态破坏锁定部位");
                }
            }
        }
    }
    Ok(result)
}

pub fn diffusion_schedule(total_steps: usize, steps: usize) -> Result<Vec<(usize, usize)>> {
    if steps == 0 || steps > total_steps {
        bail!("扩散步数必须为 1..={total_steps}");
    }
    let current: Vec<usize> = (0..steps)
        .map(|step| total_steps - step * total_steps / steps)
        .collect();
    Ok(current
        .iter()
        .copied()
        .enumerate()
        .map(|(index, t)| {
            (
                t,
                if index + 1 < current.len() {
                    current[index + 1]
                } else {
                    0
                },
            )
        })
        .collect())
}

pub fn recovery_probability(timestep: usize, previous: usize, total_steps: usize) -> Result<f32> {
    if previous >= timestep || timestep > total_steps {
        bail!("非法扩散跳步 {timestep} -> {previous}");
    }
    let alpha_current = 1.0 - timestep as f32 / total_steps as f32;
    let alpha_previous = 1.0 - previous as f32 / total_steps as f32;
    Ok((alpha_previous - alpha_current) / (1.0 - alpha_current))
}

/// 返回 [problem, sample, slot]。Direct/AR 多候选使用类别采样；扩散使用式（15）—（16）的恢复后验。
pub fn generate_candidates(
    model: &GearModel,
    dataset: &Dataset,
    problems: &[usize],
    samples: usize,
    mode: Mode,
    diffusion_steps: usize,
    steps: usize,
    device: &Device,
    rng: &mut impl Rng,
) -> Result<Vec<Vec<Vec<i64>>>> {
    if problems.is_empty() || samples == 0 {
        bail!("生成问题与候选数不能为空");
    }
    let fixed = dataset.array("fixed_solutions")?.i64("fixed_solutions")?;
    let fixed_mask = dataset.array("fixed_mask")?.u8("fixed_mask")?;
    let mut states = Vec::with_capacity(problems.len());
    let mut visible = Vec::with_capacity(problems.len());
    for problem in problems.iter().copied() {
        let mut state = vec![vec![0; SLOTS]; samples];
        let mut shown = vec![vec![false; SLOTS]; samples];
        for sample in 0..samples {
            for slot in 0..SLOTS {
                if fixed_mask[problem * SLOTS + slot] != 0 {
                    state[sample][slot] = fixed[problem * SLOTS + slot];
                    shown[sample][slot] = true;
                }
            }
        }
        states.push(state);
        visible.push(shown);
    }
    match mode {
        Mode::Direct => {
            let input = entries(dataset, problems, samples, &states, &visible, 0)?;
            let logits = logits_for(model, dataset, &input, device)?;
            for row in 0..problems.len() * samples {
                let candidates = dataset.array("numeric")?.shape[2];
                for slot in 0..SLOTS {
                    if visible[row / samples][row % samples][slot] {
                        continue;
                    }
                    let offset = (row * SLOTS + slot) * candidates;
                    states[row / samples][row % samples][slot] =
                        draw(&logits[offset..offset + candidates], rng, samples > 1)?;
                    visible[row / samples][row % samples][slot] = true;
                }
            }
        }
        Mode::Autoregressive => {
            for slot in 0..SLOTS {
                let input = entries(dataset, problems, samples, &states, &visible, 0)?;
                let logits = logits_for(model, dataset, &input, device)?;
                let candidates = dataset.array("numeric")?.shape[2];
                for row in 0..problems.len() * samples {
                    if visible[row / samples][row % samples][slot] {
                        continue;
                    }
                    let offset = (row * SLOTS + slot) * candidates;
                    states[row / samples][row % samples][slot] =
                        draw(&logits[offset..offset + candidates], rng, samples > 1)?;
                    visible[row / samples][row % samples][slot] = true;
                }
            }
        }
        Mode::Diffusion => {
            for (timestep, previous) in diffusion_schedule(diffusion_steps, steps)? {
                let input = entries(
                    dataset,
                    problems,
                    samples,
                    &states,
                    &visible,
                    timestep as i64,
                )?;
                let logits = logits_for(model, dataset, &input, device)?;
                let candidates = dataset.array("numeric")?.shape[2];
                let probability = if previous == 0 {
                    1.0
                } else {
                    recovery_probability(timestep, previous, diffusion_steps)?
                };
                for row in 0..problems.len() * samples {
                    for slot in 0..SLOTS {
                        if visible[row / samples][row % samples][slot] {
                            continue;
                        }
                        let offset = (row * SLOTS + slot) * candidates;
                        let proposal = draw(&logits[offset..offset + candidates], rng, true)?;
                        if previous == 0 || rng.random::<f32>() < probability {
                            states[row / samples][row % samples][slot] = proposal;
                            visible[row / samples][row % samples][slot] = true;
                        }
                    }
                }
            }
        }
    }
    for problem in states.iter().flat_map(|state| state.iter()) {
        if problem.iter().any(|value| *value < 0) {
            bail!("生成结果含负候选索引");
        }
    }
    Ok(states)
}

pub fn scalar(value: Tensor<1>) -> Result<f32> {
    Ok(value.into_scalar::<f32>())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedules_match_absorbing_posterior() -> Result<()> {
        assert_eq!(
            diffusion_schedule(32, 4)?,
            vec![(32, 24), (24, 16), (16, 8), (8, 0)]
        );
        let p = recovery_probability(32, 24, 32)?;
        assert!((p - 0.25).abs() < 1.0e-6);
        assert!(diffusion_schedule(32, 0).is_err());
        Ok(())
    }
}
