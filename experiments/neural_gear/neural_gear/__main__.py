from __future__ import annotations

import argparse
import json
from pathlib import Path

from .data import prepare_dataset
from .engine import generate_dataset
from .evaluate import benchmark
from .rotation import generate_rotation_dataset
from .train import train_all


def _paths(args: argparse.Namespace) -> tuple[Path, Path]:
    root = args.repo_root.resolve()
    catalog = args.catalog.resolve() if args.catalog else root / "examples/jpcg_mowen/data/mowen/gear"
    return root, catalog


def parser() -> argparse.ArgumentParser:
    result = argparse.ArgumentParser(prog="python -m neural_gear", description="JPCG v2.3 独立神经配装实验")
    result.add_argument("--repo-root", type=Path, default=Path.cwd())
    subcommands = result.add_subparsers(dest="command", required=True)

    generate = subcommands.add_parser("generate", help="用 Rust 穷举教师生成完整问题实例")
    generate.add_argument("--catalog", type=Path)
    generate.add_argument("--base-request", type=Path, default=Path("examples/jpcg_mowen/data/mowen/gear/sample-request.toml"))
    generate.add_argument("--output", type=Path, required=True)
    generate.add_argument("--instances", type=int, default=12)
    generate.add_argument("--top-k", type=int, default=16)
    generate.add_argument("--seed", type=int, default=42)
    generate.add_argument("--teacher-bin", type=Path)
    generate.add_argument("--profile", choices=["expected", "kill"], default="expected")

    rotation = subcommands.add_parser("generate-rotation", help="生成当前莫问时间轴的专属连招教师数据")
    rotation.add_argument("--catalog", type=Path)
    rotation.add_argument("--base-request", type=Path, required=True)
    rotation.add_argument("--output", type=Path, required=True)
    rotation.add_argument("--instances", type=int, default=96)
    rotation.add_argument("--top-k", type=int, default=64)
    rotation.add_argument("--seed", type=int, default=42)
    rotation.add_argument("--teacher-bin", type=Path)

    prepare = subcommands.add_parser("prepare", help="按问题实例划分并编码数据")
    prepare.add_argument("--input", type=Path, required=True)
    prepare.add_argument("--output", type=Path)
    prepare.add_argument("--seed", type=int, default=123)

    train = subcommands.add_parser("train", help="训练 direct / autoregressive / diffusion")
    train.add_argument("--data", type=Path, required=True)
    train.add_argument("--output", type=Path, required=True)
    train.add_argument("--model", choices=["direct", "autoregressive", "diffusion", "all"], default="all")
    train.add_argument("--epochs", type=int, default=30)
    train.add_argument("--batch-size", type=int, default=16)
    train.add_argument("--learning-rate", type=float, default=1e-3)
    train.add_argument("--hidden-dim", type=int, default=64)
    train.add_argument("--layers", type=int, default=2)
    train.add_argument("--heads", type=int, default=4)
    train.add_argument("--diffusion-steps", type=int, default=32)
    train.add_argument("--seed", type=int, default=2025)
    train.add_argument("--device", default="cpu")

    for name in ["evaluate", "benchmark"]:
        evaluate = subcommands.add_parser(name, help="真实规则验证与统一测试集对照")
        evaluate.add_argument("--catalog", type=Path)
        evaluate.add_argument("--data", type=Path, required=True)
        evaluate.add_argument("--checkpoints", type=Path, required=True)
        evaluate.add_argument("--output", type=Path, required=True)
        evaluate.add_argument("--diffusion-steps", type=int, nargs="+", default=[4, 8, 16])
        evaluate.add_argument("--candidates", type=int, default=16, help="每种方法每题生成的候选数")
        evaluate.add_argument("--diffusion-sampler", choices=["d3pm", "confidence"], default="d3pm")
        evaluate.add_argument("--device", default="cpu")
        evaluate.add_argument("--teacher-bin", type=Path)
    return result


def main() -> None:
    args = parser().parse_args()
    root, catalog = _paths(args) if hasattr(args, "catalog") else (args.repo_root.resolve(), Path())
    if args.command == "generate-rotation":
        generate_rotation_dataset(
            root, catalog, args.base_request.resolve(), args.output, args.instances,
            args.top_k, args.seed, args.teacher_bin,
        )
        return
    if args.command == "generate":
        generate_dataset(
            root, catalog, args.base_request, args.output, args.instances, args.top_k, args.seed, args.teacher_bin, args.profile
        )
        return
    if args.command == "prepare":
        path = prepare_dataset(args.input, args.seed, args.output)
        print(path)
        return
    if args.command == "train":
        modes = ["direct", "autoregressive", "diffusion"] if args.model == "all" else [args.model]
        paths = train_all(
            args.data,
            args.output,
            modes,
            epochs=args.epochs,
            batch_size=args.batch_size,
            learning_rate=args.learning_rate,
            hidden_dim=args.hidden_dim,
            layers=args.layers,
            heads=args.heads,
            diffusion_steps=args.diffusion_steps,
            seed=args.seed,
            device_name=args.device,
        )
        for path in paths:
            print(path)
        return
    report = benchmark(
        args.data,
        args.checkpoints,
        args.output,
        root,
        catalog,
        args.diffusion_steps,
        args.device,
        include_teacher=args.command == "benchmark",
        binary=args.teacher_bin,
        candidate_samples=args.candidates,
        diffusion_sampler=args.diffusion_sampler,
    )
    print(json.dumps({name: value["summary"] for name, value in report["methods"].items()}, ensure_ascii=False, indent=2))


if __name__ == "__main__":
    main()
