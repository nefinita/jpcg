from __future__ import annotations

import math
from pathlib import Path
import resource
import sys
import time
from typing import Any

import numpy as np
import torch

from .data import load_prepared, predicted_loadout
from .engine import TeacherEngine, read_json, write_json
from .models import GearTransformer, generate_candidates


def _percentile(values: list[float], percentile: float) -> float:
    return float(np.percentile(np.asarray(values, dtype=np.float64), percentile)) if values else 0.0


def _peak_rss_mb() -> float:
    value = float(resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
    return value / (1024.0 * 1024.0) if sys.platform == "darwin" else value / 1024.0


def _summary(rows: list[dict[str, Any]], inference_key: str, total_key: str) -> dict[str, Any]:
    count = len(rows)
    legal = [row for row in rows if row["legal"]]
    best = [row["best_score"] for row in rows]
    gaps = []
    for row in rows:
        if row["legal"]:
            denominator = max(abs(row["best_score"]), 1e-12)
            gaps.append((row["best_score"] - row["score"]) / denominator)
    return {
        "instances": count,
        "optimal_value_hit_rate": sum(row["legal"] and math.isclose(row["score"], row["best_score"], rel_tol=1e-9, abs_tol=1e-9) for row in rows) / count,
        "exact_best_loadout_rate": sum(bool(row["exact_best"]) for row in rows) / count,
        "legal_loadout_rate": len(legal) / count,
        "mean_relative_gap_legal": float(np.mean(gaps)) if gaps else None,
        "mean_relative_gap_invalid_as_1": float(np.mean(gaps + [1.0] * (count - len(legal)))),
        "engine_calls": sum(int(row["engine_calls"]) for row in rows),
        "mean_generated_candidates": float(np.mean([row.get("generated_candidates", 1) for row in rows])),
        "mean_unique_candidates": float(np.mean([row.get("unique_candidates", 1) for row in rows])),
        "mean_legal_candidates": float(np.mean([row.get("legal_candidates", int(row["legal"])) for row in rows])),
        "mean_inference_ms": float(np.mean([row[inference_key] for row in rows])),
        "p50_inference_ms": _percentile([row[inference_key] for row in rows], 50),
        "p95_inference_ms": _percentile([row[inference_key] for row in rows], 95),
        "mean_total_ms": float(np.mean([row[total_key] for row in rows])),
        "p50_total_ms": _percentile([row[total_key] for row in rows], 50),
        "p95_total_ms": _percentile([row[total_key] for row in rows], 95),
        "best_score_min": min(best),
        "best_score_max": max(best),
    }


def _load_model(path: Path, device: torch.device) -> tuple[GearTransformer, dict[str, Any]]:
    checkpoint = torch.load(path, map_location="cpu", weights_only=False)
    model = GearTransformer(**checkpoint["model_config"])
    model.load_state_dict(checkpoint["model_state"])
    model.to(device).eval()
    return model, checkpoint


def benchmark(
    dataset_path: Path,
    checkpoints: Path,
    output: Path,
    repo_root: Path,
    catalog: Path,
    diffusion_steps: list[int],
    device_name: str,
    include_teacher: bool,
    binary: Path | None = None,
    candidate_samples: int = 16,
    diffusion_sampler: str = "d3pm",
) -> dict[str, Any]:
    data, preprocessing, manifest = load_prepared(dataset_path)
    test = np.flatnonzero(data["splits"] == 2).tolist()
    if not test:
        raise ValueError("测试集为空")
    instances = {problem: read_json(Path(path)) for problem, path in zip(manifest["problem_ids"], manifest["instances"])}
    device = torch.device(device_name)
    torch.set_num_threads(1)
    engine = TeacherEngine(repo_root, catalog, binary)
    engine.build()
    methods: list[tuple[str, Path, int]] = [
        ("direct", checkpoints / "direct.pt", 1),
        ("autoregressive", checkpoints / "autoregressive.pt", 1),
    ] + [(f"diffusion-{steps}", checkpoints / "diffusion.pt", steps) for steps in diffusion_steps]
    reports: dict[str, Any] = {}
    for name, checkpoint_path, steps in methods:
        if not checkpoint_path.exists():
            raise FileNotFoundError(f"缺少检查点：{checkpoint_path}")
        model, checkpoint = _load_model(checkpoint_path, device)
        if checkpoint["preprocessing"] != preprocessing:
            raise ValueError(f"{name} 的预处理器与测试数据不一致")
        rows = []
        for problem in test:
            problem_id = manifest["problem_ids"][problem]
            numeric = torch.from_numpy(data["numeric"][problem:problem + 1]).to(device)
            pool = torch.from_numpy(data["pool_mask"][problem:problem + 1]).to(device)
            condition = torch.from_numpy(data["condition"][problem:problem + 1]).to(device)
            generation_seed = int(checkpoint.get("seed", 0)) + problem * 1009 + steps
            torch.manual_seed(generation_seed)
            started = time.perf_counter()
            predictions = generate_candidates(
                model,
                numeric,
                pool,
                condition,
                samples=candidate_samples,
                steps=steps,
                sampler=diffusion_sampler,
            )[0].cpu().numpy()
            inference_ms = (time.perf_counter() - started) * 1000.0
            instance = instances[problem_id]
            loadout_dir = output / "loadouts" / name
            candidate_rows = []
            seen = set()
            for candidate_index, prediction in enumerate(predictions):
                key = tuple(int(value) for value in prediction)
                if key in seen:
                    continue
                seen.add(key)
                loadout = predicted_loadout(instance, prediction)
                loadout_path = loadout_dir / f"{problem_id}-{candidate_index:02d}.json"
                write_json(loadout_path, loadout)
                evaluated, engine_ms = engine.evaluate(Path(manifest["requests"][problem]), loadout_path)
                legal = bool(evaluated["feasible"])
                scored = evaluated["candidate"] if legal else None
                candidate_rows.append({
                    "candidate_index": candidate_index,
                    "prediction": list(key),
                    "legal": legal,
                    "score": scored["score"] if scored else None,
                    "tie_break_damage": scored["tie_break_damage"] if scored else None,
                    "engine_ms": engine_ms,
                    "loadout": str(loadout_path),
                })
            legal_rows = [row for row in candidate_rows if row["legal"]]
            selected = max(
                legal_rows,
                key=lambda row: (row["score"], row["tie_break_damage"]),
            ) if legal_rows else candidate_rows[0]
            prediction = np.asarray(selected["prediction"], dtype=np.int64)
            legal = bool(selected["legal"])
            score = selected["score"] if legal else None
            exact_best = bool(np.array_equal(prediction, data["best_solutions"][problem]))
            if exact_best and legal and not math.isclose(score, float(data["best_scores"][problem]), rel_tol=1e-9, abs_tol=1e-9):
                raise RuntimeError(f"{problem_id} 配装一致但目标值不一致，停止生成误导性指标")
            engine_ms = sum(row["engine_ms"] for row in candidate_rows)
            rows.append({
                "problem_id": problem_id,
                "generation_seed": generation_seed,
                "prediction": prediction.tolist(),
                "legal": legal,
                "score": score,
                "best_score": float(data["best_scores"][problem]),
                "exact_best": exact_best,
                "generated_candidates": candidate_samples,
                "unique_candidates": len(candidate_rows),
                "legal_candidates": len(legal_rows),
                "engine_calls": len(legal_rows),
                "inference_ms": inference_ms,
                "engine_ms": engine_ms,
                "total_ms": inference_ms + engine_ms,
                "loadout": selected["loadout"],
                "candidates": candidate_rows,
            })
        summary = _summary(rows, "inference_ms", "total_ms")
        summary.update({
            "diffusion_steps": steps if name.startswith("diffusion") else None,
            "parameter_count": sum(parameter.numel() for parameter in model.parameters()),
            "checkpoint_bytes": checkpoint_path.stat().st_size,
            "process_peak_rss_mb": _peak_rss_mb(),
        })
        reports[name] = {"summary": summary, "instances": rows}
        print(f"{name}: 命中率={summary['optimal_value_hit_rate']:.3f} 合法率={summary['legal_loadout_rate']:.3f} P95={summary['p95_total_ms']:.2f}ms")
        del model

    if include_teacher:
        rows = []
        for problem in test:
            problem_id = manifest["problem_ids"][problem]
            instance = instances[problem_id]
            best = instance["result"]["best"]
            rows.append({
                "problem_id": problem_id,
                "legal": True,
                "score": best["score"],
                "best_score": float(data["best_scores"][problem]),
                "exact_best": True,
                "engine_calls": int(instance["engine_evaluations"]),
                "generated_candidates": int(instance["result"]["progress"]["visited"]),
                "unique_candidates": int(instance["result"]["progress"]["visited"]),
                "legal_candidates": int(instance["result"]["progress"]["evaluated"]),
                "inference_ms": 0.0,
                "total_ms": float(instance["teacher_elapsed_ms"]),
            })
        reports["exhaustive"] = {
            "summary": _summary(rows, "inference_ms", "total_ms"),
            "instances": rows,
            "note": "教师计时含完整候选导出；engine_calls 为正式评分器调用，缓存命中不重复计数。",
        }
    report = {
        "schema": 1,
        "dataset": str(dataset_path.resolve()),
        "split_unit": "problem_id",
        "test_problem_ids": [manifest["problem_ids"][index] for index in test],
        "device": device_name,
        "candidate_samples": candidate_samples,
        "diffusion_sampler": diffusion_sampler,
        "fixed_seed_mc_note": "本原型 expected 目标不涉及 MC；击杀率评估必须另行固定 seed 与 50000 样本。",
        "invalid_gap_convention": "mean_relative_gap_invalid_as_1 将非法解差距记为 1；同时单列合法解均值。",
        "methods": reports,
    }
    write_json(output / "benchmark.json", report)
    return report
