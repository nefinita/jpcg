from __future__ import annotations

import copy
import os
from pathlib import Path
import random
import subprocess

from .engine import read_json, sha256, write_json


HP_VALUES = [65_000, 70_000, 73_014, 76_000, 80_000, 85_000, 90_000, 100_000]
ARMOR_SLOTS = ["tou", "yi", "yao", "shou", "ku", "xie"]
OTHER_SLOTS = ["wuqi", "anqi", "xianglian", "yaozhui", "jie1", "jie2"]


def problem_request(base: dict, index: int, rng: random.Random) -> dict:
    """固定一套时间轴，只改变问题条件和六个自由部位；每题保持可完整穷举。"""
    request = copy.deepcopy(base)
    objective = request.get("objective", {})
    timeline = objective.get("request", {})
    if objective.get("kind") != "timeline" or objective.get("metric") != "kill_probability":
        raise ValueError("timeline-kill 只接受时间轴击杀率请求")
    if not timeline.get("skills") or not timeline.get("combat"):
        raise ValueError("先用 prepare-rotation 冻结技能与 combat")
    if timeline.get("samples") != 50_000 or timeline.get("seed") != 12_345:
        raise ValueError("时间轴教师必须固定 samples=50000、seed=12345")

    hp = rng.choice(HP_VALUES)
    defense = max(0, int(request["config"]["hostile"]["neigong_fangyu"]) + rng.choice([-400, 0, 400]))
    for hostile in [request["config"]["hostile"], timeline["hostile"]]:
        hostile["neigong_fangyu"] = defense
        hostile["target_hp"] = hp
        hostile["max_hp"] = hp
        hostile["current_hp"] = hp

    constraints = request.setdefault("constraints", {})
    constraints["locked"] = []
    constraints["banned"] = []
    constraints["required_sources"] = {}
    constraints["banned_sources"] = {}
    constraints["required_sets"] = {}
    constraints["stats"] = {"jiasu": {"min": rng.choice([0, 600, 928])}}
    if index % 3 != 2:
        constraints["required_sets"]["jingji-armor"] = 4

    # 与旧 kill smoke 相同的六自由部位空间，但锁装组合逐题轮替，避免只学固定部位。
    locked_armor = {ARMOR_SLOTS[index % 6], ARMOR_SLOTS[(index + 3) % 6]}
    locked_other = {
        OTHER_SLOTS[index % 6], OTHER_SLOTS[(index + 1) % 6],
        OTHER_SLOTS[(index + 2) % 6], OTHER_SLOTS[(index + 3) % 6],
    }
    constraints["locked"] = [
        copy.deepcopy(choice) for choice in request["loadout"]["choices"]
        if choice["slot"] in locked_armor | locked_other
    ]
    request["max_combinations"] = 1_000_000
    request["compute"] = "cpu"
    return request


def generate_rotation_dataset(
    repo_root: Path,
    catalog: Path,
    base_request_path: Path,
    output: Path,
    instances: int,
    top_k: int,
    seed: int,
    binary: Path | None,
) -> None:
    if instances < 12:
        raise ValueError("专属连招训练至少需要 12 个独立问题")
    if top_k < 1:
        raise ValueError("top_k 必须大于 0")
    if (output / "manifest.json").exists():
        raise ValueError(f"输出目录已有数据，拒绝混合覆盖：{output}")
    base = read_json(base_request_path)
    rng = random.Random(seed)
    binary = binary or repo_root / "experiments/neural_gear_burn/target/release/neural-gear-burn"
    # 始终增量构建，避免把旧 CLI 二进制误当成本次代码的结果。
    subprocess.run(
        ["cargo", "build", "--release", "--manifest-path", "experiments/neural_gear_burn/Cargo.toml"],
        cwd=repo_root,
        check=True,
    )
    env = os.environ.copy()
    env["JPCG_DATA_DIR"] = str(repo_root / "examples/jpcg_mowen/data")
    output.mkdir(parents=True, exist_ok=True)
    records = []
    fingerprints = set()
    for index in range(instances):
        problem_id = f"mowen-rotation1-{seed}-{index:04d}"
        request = problem_request(base, index, rng)
        request_path = output / "requests" / f"{problem_id}.json"
        instance_path = output / "instances" / f"{problem_id}.json"
        write_json(request_path, request)
        completed = subprocess.run(
            [
                str(binary), "export", "--catalog", str(catalog),
                "--request", str(request_path), "--output", str(instance_path),
                "--top-k", str(top_k),
            ],
            cwd=repo_root,
            env=env,
            check=True,
            capture_output=True,
            text=True,
        )
        exported = read_json(instance_path)
        result = exported["result"]
        if not result["complete"] or result["stop_reason"] != "exhausted" or not exported["top_k"]:
            raise RuntimeError(f"{problem_id} 不是具有合法解的完整穷举教师")
        fingerprints.add(exported["rotation_fingerprint"])
        exported.update({
            "problem_id": problem_id,
            "data_version": "mowen-rotation1-v1",
            "generation_seed": seed,
            "objective_samples": 50_000,
            "objective_seed": 12_345,
        })
        write_json(instance_path, exported)
        records.append({
            "problem_id": problem_id,
            "path": str(instance_path.relative_to(output)),
            "request": str(request_path.relative_to(output)),
            "sha256": sha256(instance_path),
            "combinations": result["progress"]["combinations"],
            "engine_evaluations": exported["engine_evaluations"],
            "teacher_elapsed_ms": exported["teacher_elapsed_ms"],
        })
        print(
            f"[{index + 1}/{instances}] {problem_id}: "
            f"{result['progress']['combinations']} 组合，Top-{len(exported['top_k'])}，"
            f"p={result['best']['score']:.6f}，damage={result['best']['tie_break_damage']:.1f}，"
            f"{exported['teacher_elapsed_ms']:.1f} ms",
            flush=True,
        )
        if completed.stdout.strip():
            print(completed.stdout.strip())
    if len(fingerprints) != 1:
        raise RuntimeError("教师导出出现多个连招指纹")
    commit = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=repo_root, check=True, capture_output=True, text=True,
    ).stdout.strip()
    write_json(output / "manifest.json", {
        "schema": 1,
        "data_version": "mowen-rotation1-v1",
        "git_commit": commit,
        "base_request": str(base_request_path.resolve()),
        "catalog": str(catalog.resolve()),
        "seed": seed,
        "top_k": top_k,
        "fixed_decorations": True,
        "rotation_fingerprint": next(iter(fingerprints)),
        "objective_samples": 50_000,
        "objective_seed": 12_345,
        "search_space": "每题六个自由部位；锁装轮替；只验证该分布的完整穷举，不声称全解锁空间已验证",
        "instances": records,
    })
