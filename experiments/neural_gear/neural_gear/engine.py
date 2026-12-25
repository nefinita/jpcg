from __future__ import annotations

import copy
import hashlib
import json
import os
from pathlib import Path
import random
import subprocess
import time
import tomllib
from typing import Any


def read_json(path: Path) -> dict[str, Any]:
    with path.open(encoding="utf-8") as handle:
        value = json.load(handle)
    if not isinstance(value, dict):
        raise ValueError(f"预期 JSON 对象：{path}")
    return value


def read_structured(path: Path) -> dict[str, Any]:
    if path.suffix == ".toml":
        with path.open("rb") as handle:
            value = tomllib.load(handle)
        if not isinstance(value, dict):
            raise ValueError(f"预期 TOML 表：{path}")
        return value
    return read_json(path)


def write_json(path: Path, value: Any) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(path.suffix + ".tmp")
    with temporary.open("w", encoding="utf-8") as handle:
        json.dump(value, handle, ensure_ascii=False, indent=2, sort_keys=True)
        handle.write("\n")
    temporary.replace(path)


def sha256(path: Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for block in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(block)
    return digest.hexdigest()


class TeacherEngine:
    """只调用旁路 gear-teacher；不在 Python 重实现任何配装规则。"""

    def __init__(self, repo_root: Path, catalog: Path, binary: Path | None = None):
        self.repo_root = repo_root.resolve()
        self.catalog = catalog.resolve()
        self.binary = binary.resolve() if binary else self.repo_root / "target/debug/gear-teacher"
        target = os.environ.get("CARGO_TARGET_DIR")
        if binary is None and target:
            target_path = Path(target)
            if not target_path.is_absolute():
                target_path = self.repo_root / target_path
            self.binary = target_path / "debug/gear-teacher"
        self.data_dir = self.repo_root / "examples/jpcg_mowen/data"

    def build(self) -> None:
        subprocess.run(
            ["cargo", "build", "--locked", "-p", "jpcg_gear", "--bin", "gear-teacher"],
            cwd=self.repo_root,
            check=True,
        )

    def _run(self, arguments: list[str]) -> tuple[dict[str, Any], float]:
        if not self.binary.exists():
            self.build()
        env = os.environ.copy()
        env["JPCG_DATA_DIR"] = str(self.data_dir)
        started = time.perf_counter()
        completed = subprocess.run(
            [str(self.binary), "--catalog", str(self.catalog), *arguments],
            cwd=self.repo_root,
            env=env,
            check=True,
            capture_output=True,
            text=True,
        )
        elapsed_ms = (time.perf_counter() - started) * 1000.0
        return json.loads(completed.stdout), elapsed_ms

    def export(self, request_path: Path, top_k: int) -> tuple[dict[str, Any], float]:
        return self._run(["export", "--request", str(request_path), "--top-k", str(top_k)])

    def evaluate(self, request_path: Path, loadout_path: Path) -> tuple[dict[str, Any], float]:
        return self._run([
            "evaluate",
            "--request",
            str(request_path),
            "--loadout",
            str(loadout_path),
        ])


def _problem_request(base: dict[str, Any], index: int, rng: random.Random, profile: str = "expected") -> dict[str, Any]:
    """完整问题实例的确定性扰动；只改条件与约束，不改装备数值。"""
    request = copy.deepcopy(base)
    if profile == "kill":
        objective = request["objective"]
        if objective.get("kind") != "kill_probability":
            raise ValueError("kill profile 需要 kill_probability 旧连招请求")
        if objective.get("samples") != 50_000 or objective.get("seed") != 12345:
            raise ValueError("kill 教师必须显式使用 seed=12345、samples=50000")
        # 旧连招总伤约 2.6 万；血量围绕该量级扰动，避免教师退化为全 0 或全 1。
        hp = rng.choice([12_000, 16_000, 20_000, 24_000, 26_000, 28_000, 32_000, 40_000])
        request["config"]["hostile"]["target_hp"] = hp
        request["config"]["hostile"]["max_hp"] = hp
        request["config"]["hostile"]["current_hp"] = hp
        constraints = request.setdefault("constraints", {})
        constraints["locked"] = []
        # 保留 4 个防具与 2 个其他部位自由，64 个组合可完整执行 50k MC 教师。
        armor_slots = ["tou", "yi", "yao", "shou", "ku", "xie"]
        locked_armor = {armor_slots[index % 6], armor_slots[(index + 3) % 6]}
        accessory_slots = ["wuqi", "anqi", "xianglian", "yaozhui", "jie1", "jie2"]
        locked_accessory = {accessory_slots[index % 6], accessory_slots[(index + 1) % 6], accessory_slots[(index + 2) % 6], accessory_slots[(index + 3) % 6]}
        constraints["locked"] = [copy.deepcopy(choice) for choice in request["loadout"]["choices"] if choice["slot"] in locked_armor | locked_accessory]
        constraints["stats"]["jiasu"] = {"min": rng.choice([0, 600, 928])}
        constraints["required_sets"] = {}
        if index % 3 == 1:
            constraints["stats"]["jiasu"] = {"min": 0}
            constraints["required_sets"]["jingji-armor"] = 4
        elif index % 3 == 2:
            constraints["stats"]["jiasu"] = {"min": 0}
            constraints["required_sets"]["jingji-armor"] = 4
        request["max_combinations"] = 1_000_000
        return request
    hostile = request["config"]["hostile"]
    hostile["neigong_fangyu"] = max(0, int(hostile.get("neigong_fangyu", 0)) + rng.choice([-500, 0, 500, 1000]))
    hostile["target_hp"] = rng.choice([50_000, 100_000, 150_000, 200_000])
    hostile["max_hp"] = 0
    hostile["current_hp"] = 0

    constraints = request.setdefault("constraints", {})
    constraints.setdefault("stats", {})
    # 覆盖会真正改变最优解的加速阈值；固定附魔已有 126，不再使用无约束效果的 25/50。
    constraints["stats"]["jiasu"] = {"min": rng.choice([0, 600, 900, 928, 1100]), "max": None}
    constraints["locked"] = []
    constraints["banned"] = []
    constraints["required_sets"] = {}
    pattern = index % 12
    if pattern in {1, 7, 10}:
        constraints["locked"] = [copy.deepcopy(request["loadout"]["choices"][index % 12])]
    elif pattern == 5:
        constraints["locked"] = [
            copy.deepcopy(request["loadout"]["choices"][index % 12]),
            copy.deepcopy(request["loadout"]["choices"][(index + 5) % 12]),
        ]
    elif pattern in {2, 8}:
        choice = request["loadout"]["choices"][index % 12]
        constraints.setdefault("required_sources", {})[choice["slot"]] = choice["source"]
    if pattern in {3, 6, 10}:
        constraints["required_sets"]["jingji-armor"] = 4 if pattern != 6 else 2
    elif pattern in {4, 7}:
        constraints["required_sets"]["weiwang-armor"] = 4
    elif pattern == 9:
        constraints["required_sets"]["weiwang-accessory"] = 3
    if pattern == 11:
        constraints["allow_cross_source_2plus2"] = False
        # 固定一个非锁定部位，改变池形状但不引入混档大空间。
        slot = (index + 3) % 12
        choice = request["loadout"]["choices"][slot]
        constraints["banned"] = [copy.deepcopy(choice)]
    request["max_combinations"] = 1_000_000
    return request


def generate_dataset(
    repo_root: Path,
    catalog: Path,
    base_request_path: Path,
    output: Path,
    instances: int,
    top_k: int,
    seed: int,
    binary: Path | None = None,
    profile: str = "expected",
) -> None:
    if instances < 3:
        raise ValueError("至少需要 3 个问题实例才能划分 train/valid/test")
    base = read_structured(base_request_path)
    if profile == "expected" and base.get("objective", {}).get("kind") != "expected":
        raise ValueError("expected profile 仅接受 expected；击杀率使用 --profile kill 并固定 seed/样本")
    if profile not in {"expected", "kill"}:
        raise ValueError(f"未知数据 profile: {profile}")
    rng = random.Random(seed)
    engine = TeacherEngine(repo_root, catalog, binary)
    engine.build()
    output.mkdir(parents=True, exist_ok=True)
    records = []
    for index in range(instances):
        problem_id = f"mowen-{seed}-{index:04d}"
        request = _problem_request(base, index, rng, profile)
        request_path = output / "requests" / f"{problem_id}.json"
        write_json(request_path, request)
        exported, elapsed_ms = engine.export(request_path, top_k)
        result = exported["result"]
        if not result["complete"] or result["stop_reason"] != "exhausted":
            raise RuntimeError(f"{problem_id} 未完整穷举，不作为最优教师")
        if not exported["top_k"]:
            raise RuntimeError(f"{problem_id} 无可行教师解：{request_path}")
        exported.update({
            "problem_id": problem_id,
            "data_version": "neural-gear-v2",
            "generation_seed": seed,
            "teacher_elapsed_ms": elapsed_ms,
            "objective_samples": request["objective"].get("samples", request["objective"].get("request", {}).get("samples", 0)),
            "objective_seed": request["objective"].get("seed", request["objective"].get("request", {}).get("seed")),
        })
        instance_path = output / "instances" / f"{problem_id}.json"
        write_json(instance_path, exported)
        records.append({
            "problem_id": problem_id,
            "path": str(instance_path.relative_to(output)),
            "request": str(request_path.relative_to(output)),
            "sha256": sha256(instance_path),
            "combinations": result["progress"]["combinations"],
            "engine_evaluations": exported["engine_evaluations"],
        })
        print(f"[{index + 1}/{instances}] {problem_id}: {result['progress']['combinations']} 组合，Top-{len(exported['top_k'])}")
    commit = subprocess.run(
        ["git", "rev-parse", "HEAD"], cwd=repo_root, check=True, capture_output=True, text=True
    ).stdout.strip()
    write_json(output / "manifest.json", {
        "schema": 1,
        "data_version": "neural-gear-v1",
        "git_commit": commit,
        "base_request": str(base_request_path.resolve()),
        "catalog": str(catalog.resolve()),
        "seed": seed,
        "top_k": top_k,
        "fixed_decorations": True,
        "instances": records,
    })
