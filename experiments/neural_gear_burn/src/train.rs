use crate::{
    batch::{HostBatch, Mode, training_entries, training_rows},
    data::Dataset,
    engine::Engine,
    model::{GearModel, GearModelConfig},
    sampler::{generate_candidates, scalar},
};
use anyhow::{Context, Result, bail};
use burn::{
    module::Module,
    optim::{AdamWConfig, GradientsParams, grad_clipping::GradientClippingConfig},
    prelude::Device,
};
use rand::{SeedableRng, seq::SliceRandom};
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::Instant,
};

#[derive(Debug, Clone)]
pub struct TrainOptions {
    pub mode: Mode,
    pub epochs: usize,
    pub batch_size: usize,
    pub learning_rate: f64,
    pub hidden_dim: usize,
    pub layers: usize,
    pub heads: usize,
    pub diffusion_steps: usize,
    pub seed: u64,
    pub validation_interval: usize,
    pub validation_candidates: usize,
    pub steps_per_epoch: usize,
    pub max_validation_rows: usize,
    pub ranking_weight: f32,
}

#[derive(Debug, Serialize)]
struct EpochRecord {
    epoch: usize,
    train_loss: f32,
    valid_loss: f32,
    validation_gap: Option<f64>,
    validation_legal_rate: Option<f64>,
}

#[derive(Debug, Serialize)]
struct TrainingReport {
    schema: u32,
    mode: String,
    backend: String,
    seed: u64,
    best_epoch: usize,
    best_validation_gap: f64,
    elapsed_seconds: f64,
    parameter_count: usize,
    history: Vec<EpochRecord>,
}

#[derive(Debug, Serialize, Deserialize)]
struct CheckpointMetadata {
    schema: u32,
    mode: String,
    numeric_dim: usize,
    dynamic_dim: usize,
    condition_dim: usize,
    hidden_dim: usize,
    layers: usize,
    heads: usize,
    diffusion_steps: usize,
    slots: usize,
    seed: u64,
    best_epoch: usize,
    best_validation_gap: f64,
    rotation_fingerprint: String,
    objective: String,
    ranking_weight: f32,
    quality_weighting: String,
}

fn metadata_path(output: &Path, mode: Mode) -> PathBuf {
    output.join(format!("{}-config.json", mode.name()))
}

fn model_path(output: &Path, mode: Mode) -> PathBuf {
    output.join(format!("{}.burnpack", mode.name()))
}

fn save_contract(dataset: &Dataset, output: &Path) -> Result<()> {
    fs::create_dir_all(output)?;
    let raw_root = dataset
        .root
        .parent()
        .ok_or_else(|| anyhow::anyhow!("Burn 数据目录缺少原始数据根目录"))?;
    let preprocessing = raw_root.join("preprocess.json");
    fs::copy(&preprocessing, output.join("preprocess.json"))
        .with_context(|| format!("复制预处理契约 {}", preprocessing.display()))?;
    let source_path = raw_root.join("manifest.json");
    let source: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(&source_path)
            .with_context(|| format!("读取 {}", source_path.display()))?,
    )?;
    let base_request = source
        .get("base_request")
        .and_then(serde_json::Value::as_str)
        .ok_or_else(|| anyhow::anyhow!("教师清单缺少 base_request"))?;
    fs::copy(base_request, output.join("rotation-request.json"))
        .with_context(|| format!("复制冻结连招请求 {base_request}"))?;
    fs::write(
        output.join("data-contract.json"),
        serde_json::to_string_pretty(&serde_json::json!({
            "schema": 1,
            "rotation_fingerprint": dataset.manifest.rotation_fingerprint,
            "objective": dataset.manifest.objective,
            "objective_samples": dataset.manifest.objective_samples,
            "objective_seed": dataset.manifest.objective_seed,
            "split_unit": dataset.manifest.split_unit,
            "split_seed": dataset.manifest.split_seed,
        }))?,
    )?;
    Ok(())
}

fn save(
    model: &GearModel,
    output: &Path,
    mode: Mode,
    config: &GearModelConfig,
    options: &TrainOptions,
    dataset: &Dataset,
    best_epoch: usize,
    best_gap: f64,
) -> Result<()> {
    fs::create_dir_all(output)?;
    let final_path = model_path(output, mode);
    let temporary = output.join(format!("{}.tmp.burnpack", mode.name()));
    let _saved = model.clone().valid().save_file(&temporary);
    fs::rename(&temporary, &final_path)?;
    let metadata = CheckpointMetadata {
        schema: 2,
        mode: mode.name().to_owned(),
        numeric_dim: config.numeric_dim,
        dynamic_dim: config.dynamic_dim,
        condition_dim: config.condition_dim,
        hidden_dim: config.hidden_dim,
        layers: config.layers,
        heads: config.heads,
        diffusion_steps: config.diffusion_steps,
        slots: config.slots,
        seed: options.seed,
        best_epoch,
        best_validation_gap: best_gap,
        rotation_fingerprint: dataset.manifest.rotation_fingerprint.clone(),
        objective: dataset.manifest.objective.clone(),
        ranking_weight: options.ranking_weight,
        quality_weighting: "lexicographic-score-damage-v1".to_owned(),
    };
    let text = serde_json::to_string_pretty(&metadata)?;
    let temporary = output.join(format!("{}.tmp.json", mode.name()));
    fs::write(&temporary, text)?;
    fs::rename(temporary, metadata_path(output, mode))?;
    Ok(())
}

pub fn load_model(
    output: &Path,
    mode: Mode,
    device: &Device,
    rotation_fingerprint: &str,
) -> Result<(GearModel, usize, u64)> {
    let path = metadata_path(output, mode);
    let raw = fs::read_to_string(&path).with_context(|| format!("读取 {}", path.display()))?;
    let metadata: CheckpointMetadata = serde_json::from_str(&raw)?;
    if metadata.schema != 2 || metadata.mode != mode.name() {
        bail!("检查点元数据不匹配");
    }
    if metadata.rotation_fingerprint != rotation_fingerprint {
        bail!(
            "连招指纹不匹配：模型属于 {}，数据属于 {rotation_fingerprint}",
            metadata.rotation_fingerprint
        );
    }
    let config = GearModelConfig::new(
        metadata.numeric_dim,
        metadata.dynamic_dim,
        metadata.condition_dim,
        metadata.hidden_dim,
        metadata.layers,
        metadata.heads,
        metadata.diffusion_steps,
        metadata.slots,
    );
    let model = config.init(device).load_file(model_path(output, mode));
    Ok((model, metadata.diffusion_steps, metadata.seed))
}

fn validate_loss(
    model: &GearModel,
    dataset: &Dataset,
    rows: &[crate::batch::TrainingRow],
    options: &TrainOptions,
    device: &Device,
    rng: &mut ChaCha8Rng,
) -> Result<f32> {
    let mut total = 0.0;
    let mut count = 0usize;
    for selected in rows.chunks(options.batch_size) {
        let entries = training_entries(
            dataset,
            selected,
            options.mode,
            options.diffusion_steps,
            rng,
        )?;
        let size = entries.len();
        let loss = HostBatch::build(dataset, &entries)?
            .tensors(device)
            .loss(model, options.ranking_weight);
        total += scalar(loss)? * size as f32;
        count += size;
    }
    Ok(total / count.max(1) as f32)
}

fn validate_engine(
    model: &GearModel,
    dataset: &Dataset,
    engine: &Engine,
    options: &TrainOptions,
    device: &Device,
    rng: &mut ChaCha8Rng,
) -> Result<(f64, f64)> {
    let problems = dataset.indices(1)?;
    let steps = if options.mode == Mode::Diffusion {
        8.min(options.diffusion_steps)
    } else {
        1
    };
    let predictions = generate_candidates(
        model,
        dataset,
        &problems,
        options.validation_candidates,
        options.mode,
        options.diffusion_steps,
        steps,
        device,
        rng,
    )?;
    let best = dataset.array("best_solutions")?.i64("best_solutions")?;
    let mut gap = 0.0;
    let mut legal = 0usize;
    for (row, problem) in problems.iter().copied().enumerate() {
        let result = engine.evaluate(
            &dataset.manifest.problem_ids[problem],
            &dataset.manifest.instances[problem],
            &predictions[row],
            &best[problem * 12..(problem + 1) * 12],
            false,
        )?;
        gap += result.selection_gap;
        legal += usize::from(result.legal);
    }
    Ok((
        gap / problems.len() as f64,
        legal as f64 / problems.len() as f64,
    ))
}

pub fn train(
    dataset: &Dataset,
    engine: &Engine,
    output: &Path,
    options: TrainOptions,
    device: &Device,
) -> Result<PathBuf> {
    if options.epochs == 0
        || options.batch_size == 0
        || options.hidden_dim == 0
        || options.hidden_dim % options.heads != 0
        || options.heads == 0
        || options.diffusion_steps < 8
        || !options.ranking_weight.is_finite()
        || options.ranking_weight < 0.0
    {
        bail!("训练超参数无效；diffusion_steps 至少为 8，heads 必须整除 hidden_dim");
    }
    if dataset.manifest.rotation_fingerprint.is_empty()
        || dataset.manifest.objective != "timeline:kill_probability"
    {
        bail!("质量感知训练只接受带专属连招指纹的 timeline:kill_probability 数据");
    }
    if dataset.manifest.objective_samples != 50_000
        || dataset.manifest.objective_seed != Some(12_345)
    {
        bail!("训练数据的击杀率协议必须为 samples=50000、seed=12345");
    }
    let train_rows = training_rows(dataset, 0)?;
    let valid_rows = training_rows(dataset, 1)?;
    save_contract(dataset, output)?;
    let numeric = dataset.array("numeric")?;
    let dynamic_dim = 3 + dataset.array("set_membership")?.shape[3] * 3;
    let config = GearModelConfig::new(
        numeric.shape[3],
        dynamic_dim,
        dataset.array("condition")?.shape[1],
        options.hidden_dim,
        options.layers,
        options.heads,
        options.diffusion_steps,
        12,
    );
    device.seed(options.seed);
    let training_device = device.clone().autodiff();
    let mut model = config.init(&training_device).train();
    let mut optimizer = AdamWConfig::new()
        .with_weight_decay(1.0e-4)
        .with_grad_clipping(Some(GradientClippingConfig::Norm(1.0)))
        .init();
    let mut rng = ChaCha8Rng::seed_from_u64(options.seed);
    let started = Instant::now();
    let mut history = Vec::new();
    let mut best_gap = f64::INFINITY;
    let mut best_epoch = 0;
    let mut limited_valid_rows = valid_rows.clone();
    limited_valid_rows.shuffle(&mut rng);
    if options.max_validation_rows > 0 {
        limited_valid_rows.truncate(options.max_validation_rows);
    }
    for epoch in 1..=options.epochs {
        let mut order = train_rows.clone();
        order.shuffle(&mut rng);
        if options.steps_per_epoch > 0 {
            order.truncate(options.steps_per_epoch * options.batch_size);
        }
        let mut total = 0.0;
        let mut count = 0usize;
        for selected in order.chunks(options.batch_size) {
            let entries = training_entries(
                dataset,
                selected,
                options.mode,
                options.diffusion_steps,
                &mut rng,
            )?;
            let size = entries.len();
            let loss = HostBatch::build(dataset, &entries)?
                .tensors(&training_device)
                .loss(&model, options.ranking_weight);
            let value = scalar(loss.clone())?;
            if !value.is_finite() {
                bail!("epoch {epoch} 出现非有限训练损失");
            }
            let gradients = GradientsParams::from_grads(loss.backward(), &model);
            model = optimizer.step(options.learning_rate, model, gradients);
            total += value * size as f32;
            count += size;
        }
        let valid_model = model.clone().valid();
        let valid_loss = validate_loss(
            &valid_model,
            dataset,
            &limited_valid_rows,
            &options,
            device,
            &mut rng,
        )?;
        let should_validate =
            epoch == 1 || epoch % options.validation_interval == 0 || epoch == options.epochs;
        let mut validation_gap = None;
        let mut validation_legal = None;
        if should_validate {
            let (gap, legal) =
                validate_engine(&valid_model, dataset, engine, &options, device, &mut rng)?;
            validation_gap = Some(gap);
            validation_legal = Some(legal);
            if gap < best_gap {
                best_gap = gap;
                best_epoch = epoch;
                save(
                    &model,
                    output,
                    options.mode,
                    &config,
                    &options,
                    dataset,
                    best_epoch,
                    best_gap,
                )?;
            }
        }
        println!(
            "{} epoch {epoch:03}: train={:.6} valid={:.6} gap={:?} legal={:?}",
            options.mode.name(),
            total / count.max(1) as f32,
            valid_loss,
            validation_gap,
            validation_legal
        );
        history.push(EpochRecord {
            epoch,
            train_loss: total / count.max(1) as f32,
            valid_loss,
            validation_gap,
            validation_legal_rate: validation_legal,
        });
    }
    if best_epoch == 0 {
        bail!("训练未产生有效检查点");
    }
    let report = TrainingReport {
        schema: 1,
        mode: options.mode.name().to_owned(),
        backend: "burn-0.22/wgpu".to_owned(),
        seed: options.seed,
        best_epoch,
        best_validation_gap: best_gap,
        elapsed_seconds: started.elapsed().as_secs_f64(),
        parameter_count: model.num_params(),
        history,
    };
    fs::write(
        output.join(format!("{}-training.json", options.mode.name())),
        serde_json::to_string_pretty(&report)?,
    )?;
    Ok(model_path(output, options.mode))
}
