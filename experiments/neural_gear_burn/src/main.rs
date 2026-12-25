use neural_gear_burn::{batch, benchmark, data, engine, rotation, train};

use anyhow::Result;
use burn::prelude::Device;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "JPCG Burn + WGPU 离散扩散配装实验")]
struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    PrepareRotation {
        #[arg(long)]
        request: PathBuf,
        #[arg(long)]
        output: PathBuf,
    },
    Export {
        #[arg(long)]
        request: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = "examples/jpcg_mowen/data/mowen/gear")]
        catalog: PathBuf,
        #[arg(long, default_value_t = 64)]
        top_k: usize,
    },
    Evaluate {
        #[arg(long)]
        request: PathBuf,
        #[arg(long)]
        loadout: Option<PathBuf>,
        #[arg(long, default_value = "examples/jpcg_mowen/data/mowen/gear")]
        catalog: PathBuf,
    },
    Inspect {
        #[arg(long)]
        data: PathBuf,
    },
    Benchmark {
        #[arg(long)]
        data: PathBuf,
        #[arg(long)]
        checkpoints: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = "examples/jpcg_mowen/data/mowen/gear")]
        catalog: PathBuf,
        #[arg(long, default_value_t = 16)]
        candidates: usize,
        #[arg(long, num_args = 1.., default_values_t = [4, 8, 16])]
        diffusion_steps: Vec<usize>,
        #[arg(long, default_value_t = 54_321)]
        verification_seed: u64,
    },
    Train {
        #[arg(long)]
        data: PathBuf,
        #[arg(long)]
        output: PathBuf,
        #[arg(long, default_value = "examples/jpcg_mowen/data/mowen/gear")]
        catalog: PathBuf,
        #[arg(long, default_value = "all")]
        model: String,
        #[arg(long, default_value_t = 30)]
        epochs: usize,
        #[arg(long, default_value_t = 16)]
        batch_size: usize,
        #[arg(long, default_value_t = 0.001)]
        learning_rate: f64,
        #[arg(long, default_value_t = 64)]
        hidden_dim: usize,
        #[arg(long, default_value_t = 2)]
        layers: usize,
        #[arg(long, default_value_t = 4)]
        heads: usize,
        #[arg(long, default_value_t = 32)]
        diffusion_steps: usize,
        #[arg(long, default_value_t = 2025)]
        seed: u64,
        #[arg(long, default_value_t = 5)]
        validation_interval: usize,
        #[arg(long, default_value_t = 8)]
        validation_candidates: usize,
        #[arg(long, default_value_t = 0, help = "0 表示遍历全部训练行")]
        steps_per_epoch: usize,
        #[arg(long, default_value_t = 512)]
        max_validation_rows: usize,
        #[arg(long, default_value_t = 0.25)]
        ranking_weight: f32,
    },
}

fn main() -> Result<()> {
    rotation::install();
    let args = Args::parse();
    match args.command {
        Command::PrepareRotation { request, output } => {
            rotation::prepare(&request, &output)?;
        }
        Command::Export {
            request,
            output,
            catalog,
            top_k,
        } => {
            rotation::export(&catalog, &request, &output, top_k)?;
        }
        Command::Evaluate {
            request,
            loadout,
            catalog,
        } => {
            rotation::evaluate(&catalog, &request, loadout.as_deref())?;
        }
        Command::Benchmark {
            data,
            checkpoints,
            output,
            catalog,
            candidates,
            diffusion_steps,
            verification_seed,
        } => {
            let dataset = data::Dataset::load(&data)?;
            let engine = engine::Engine::load(&catalog)?;
            let device = Device::wgpu(Default::default());
            benchmark::benchmark(
                &dataset,
                &engine,
                &checkpoints,
                &output,
                candidates,
                &diffusion_steps,
                &device,
                verification_seed,
            )?;
        }
        Command::Inspect { data } => {
            let dataset = data::Dataset::load(&data)?;
            let device = Device::wgpu(Default::default());
            println!(
                "loaded={} train={} valid={} test={} device={device:?}",
                dataset.manifest.problem_ids.len(),
                dataset.indices(0)?.len(),
                dataset.indices(1)?.len(),
                dataset.indices(2)?.len()
            );
        }
        Command::Train {
            data,
            output,
            catalog,
            model,
            epochs,
            batch_size,
            learning_rate,
            hidden_dim,
            layers,
            heads,
            diffusion_steps,
            seed,
            validation_interval,
            validation_candidates,
            steps_per_epoch,
            max_validation_rows,
            ranking_weight,
        } => {
            let dataset = data::Dataset::load(&data)?;
            let engine = engine::Engine::load(&catalog)?;
            let device = Device::wgpu(Default::default());
            let modes = if model == "all" {
                vec![
                    batch::Mode::Direct,
                    batch::Mode::Autoregressive,
                    batch::Mode::Diffusion,
                ]
            } else {
                vec![batch::Mode::parse(&model)?]
            };
            for (offset, mode) in modes.into_iter().enumerate() {
                let options = train::TrainOptions {
                    mode,
                    epochs,
                    batch_size,
                    learning_rate,
                    hidden_dim,
                    layers,
                    heads,
                    diffusion_steps,
                    seed: seed + offset as u64,
                    validation_interval,
                    validation_candidates,
                    steps_per_epoch,
                    max_validation_rows,
                    ranking_weight,
                };
                let path = train::train(&dataset, &engine, &output, options, &device)?;
                println!("checkpoint={}", path.display());
            }
        }
    }
    Ok(())
}
