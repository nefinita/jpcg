use clap::{Parser, Subcommand};
use jpcg_gear::{Catalog, Loadout, OptimizeRequest};
use std::path::PathBuf;

#[derive(Parser)]
#[command(about = "JPCG 神经网络实验教师：固定装饰的 Top-K 导出与规则评分")]
struct Args {
    #[arg(long, default_value = "examples/jpcg_mowen/data/mowen/gear")]
    catalog: PathBuf,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Export {
        #[arg(long)]
        request: PathBuf,
        #[arg(long, default_value_t = 16)]
        top_k: usize,
    },
    Evaluate {
        #[arg(long)]
        request: PathBuf,
        #[arg(long)]
        loadout: PathBuf,
    },
}

fn read<T: serde::de::DeserializeOwned>(path: &PathBuf) -> Result<T, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&raw)
        .or_else(|_| serde_json::from_str(&raw))
        .map_err(|e| format!("{}: {e}", path.display()))
}

fn run() -> Result<(), String> {
    let args = Args::parse();
    let catalog = Catalog::load(&args.catalog)?;
    let output = match args.command {
        Command::Export { request, top_k } => {
            let request: OptimizeRequest = read(&request)?;
            serde_json::to_value(jpcg_gear::export_teacher(&catalog, &request, top_k)?)
                .map_err(|e| e.to_string())?
        }
        Command::Evaluate { request, loadout } => {
            let request: OptimizeRequest = read(&request)?;
            let loadout: Loadout = read(&loadout)?;
            serde_json::to_value(jpcg_gear::evaluate_teacher_candidate(
                &catalog, &request, &loadout,
            )?)
            .map_err(|e| e.to_string())?
        }
    };
    println!(
        "{}",
        serde_json::to_string(&output).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
