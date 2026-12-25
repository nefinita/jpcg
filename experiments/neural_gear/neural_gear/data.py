from __future__ import annotations

import copy
import json
from pathlib import Path
import random
from typing import Any

import numpy as np

from .engine import read_json, write_json

STATS = [
    "zhushuxing", "tizhi", "liliang", "shenfa", "gengu", "yuanqi",
    "gongji", "qixue", "qixue_additional", "huixin", "huixiao", "pofang",
    "jiasu", "yujin", "huajin", "wuqi_shanghai",
]
SOURCES = ["mingjian", "weiwang", "baowu"]
TIERS = ["base", "upgraded"]
GREENS = ["pofang", "huixin", "jiasu", "yujin"]
SLOT_ORDER = ["tou", "yi", "yao", "shou", "ku", "xie", "wuqi", "anqi", "xianglian", "yaozhui", "jie1", "jie2"]


def _choice_key(choice: dict[str, Any], own_school: str, template_school: str | None = None) -> tuple[Any, ...]:
    return (
        choice["slot"], choice["source"], choice["tier"], int(choice.get("variant", 0)),
        template_school or choice.get("school") or own_school,
    )


def _condition_view(request: dict[str, Any]) -> dict[str, Any]:
    loadout = {key: value for key, value in request["loadout"].items() if key != "choices"}
    constraints = {
        key: value for key, value in request.get("constraints", {}).items()
        if key not in {"locked", "banned"}
    }
    config = copy.deepcopy(request["config"])
    # player 是当前配装的派生面板，不是独立条件；装备池与 fixed_stats 已表达它。
    config.pop("player", None)
    objective = request["objective"]
    if objective.get("kind") == "timeline":
        # 专属连招由 fingerprint 和 checkpoint 守卫，不把整套技能快照展开成条件列。
        objective = {
            "kind": "timeline",
            "metric": objective["metric"],
            "samples": objective["request"]["samples"],
        }
    return {
        "config": config,
        "objective": objective,
        "loadout": loadout,
        "constraints": constraints,
    }


def _flatten_leaves(value: Any, prefix: str = "") -> list[tuple[str, Any]]:
    if isinstance(value, dict):
        return [item for key, child in value.items() for item in _flatten_leaves(child, f"{prefix}.{key}" if prefix else key)]
    if isinstance(value, list):
        return [item for index, child in enumerate(value) for item in _flatten_leaves(child, f"{prefix}.{index}")]
    return [(prefix, value)]


class ConditionEncoder:
    def __init__(self, requests: list[dict[str, Any]]):
        numeric_paths: set[str] = set()
        categorical_values: set[str] = set()
        for request in requests:
            for path, value in _flatten_leaves(_condition_view(request)):
                if isinstance(value, bool):
                    numeric_paths.add(path)
                elif isinstance(value, (int, float)):
                    numeric_paths.add(path)
                elif isinstance(value, str):
                    categorical_values.add(f"{path}={value}")
        self.numeric_paths = sorted(numeric_paths)
        self.categorical_values = sorted(categorical_values)
        self.mean = np.zeros(len(self.numeric_paths), dtype=np.float64)
        self.std = np.ones(len(self.numeric_paths), dtype=np.float64)

    def raw(self, request: dict[str, Any]) -> np.ndarray:
        leaves = dict(_flatten_leaves(_condition_view(request)))
        numeric = []
        for path in self.numeric_paths:
            value = leaves.get(path, 0)
            numeric.append(float(value) if isinstance(value, (bool, int, float)) else 0.0)
        categorical = [1.0 if item in {f"{path}={value}" for path, value in leaves.items()} else 0.0 for item in self.categorical_values]
        return np.asarray(numeric + categorical, dtype=np.float32)

    def fit_transform(self, requests: list[dict[str, Any]]) -> np.ndarray:
        raw = np.stack([self.raw(request) for request in requests])
        width = len(self.numeric_paths)
        if width:
            self.mean = raw[:, :width].mean(axis=0, dtype=np.float64)
            self.std = raw[:, :width].std(axis=0, dtype=np.float64)
            self.std[self.std < 1e-6] = 1.0
        return raw

    def transform(self, raw: np.ndarray) -> np.ndarray:
        result = raw.copy()
        width = len(self.numeric_paths)
        if width:
            result[:, :width] = (result[:, :width] - self.mean) / self.std
        return np.clip(result, -20.0, 20.0).astype(np.float32)

    def to_dict(self) -> dict[str, Any]:
        return {
            "numeric_paths": self.numeric_paths,
            "categorical_values": self.categorical_values,
            "mean": self.mean.tolist(),
            "std": self.std.tolist(),
        }


def _candidate_features(template: dict[str, Any], own_school: str, set_vocabulary: list[str]) -> list[float]:
    stats = template.get("stats", {})
    sockets = template.get("sockets", [])
    combined = [float(stats.get(name, 0)) + sum(float(socket.get(name, 0)) for socket in sockets) for name in STATS]
    socket_only = [sum(float(socket.get(name, 0)) for socket in sockets) for name in STATS]
    choice = template["choice"]
    one_hot = [
        float(choice["source"] == value) for value in SOURCES
    ] + [
        float(choice["tier"] == value) for value in TIERS
    ] + [
        float(int(choice.get("variant", 0)) == value) for value in [0, 1, 2]
    ] + [
        float(template["green"] == value) for value in GREENS
    ] + [
        float(template.get("set") == value) for value in set_vocabulary
    ]
    return combined + socket_only + one_hot + [float(template.get("cross_school", False)), float(template["school"] == own_school)]


def prepare_dataset(raw_dir: Path, seed: int, output: Path | None = None) -> Path:
    manifest = read_json(raw_dir / "manifest.json")
    records = manifest["instances"]
    instances = [read_json(raw_dir / record["path"]) for record in records]
    if any(instance["schema"] != 1 for instance in instances):
        raise ValueError("不支持的教师 schema")
    objectives = {
        (instance["request"]["objective"].get("kind"), instance["request"]["objective"].get("metric"))
        for instance in instances
    }
    if len(objectives) != 1:
        raise ValueError("同一数据集不能混用优化目标")
    objective_kind, objective_metric = next(iter(objectives))
    objective_name = f"{objective_kind}:{objective_metric or 'plain'}"
    rotation_fingerprints = {instance.get("rotation_fingerprint") for instance in instances}
    if objective_kind == "timeline" and (len(rotation_fingerprints) != 1 or not next(iter(rotation_fingerprints))):
        raise ValueError("时间轴数据集必须使用一个非空的专属连招指纹")
    rotation_fingerprint = (next(iter(rotation_fingerprints)) or "") if len(rotation_fingerprints) == 1 else ""
    order = list(range(len(instances)))
    random.Random(seed).shuffle(order)
    train_count = max(1, int(len(order) * 0.7))
    valid_count = max(1, int(len(order) * 0.15))
    if train_count + valid_count >= len(order):
        valid_count = 1
        train_count = len(order) - 2
    splits = np.full(len(order), 2, dtype=np.int64)
    splits[order[:train_count]] = 0
    splits[order[train_count:train_count + valid_count]] = 1
    train_indices = np.flatnonzero(splits == 0).tolist()
    train_requests = [instances[index]["request"] for index in train_indices]
    encoder = ConditionEncoder(train_requests)
    encoder.fit_transform(train_requests)
    # raw() 不依赖归一化状态，训练外的实例只使用训练集词表与数值路径。
    raw_conditions = np.stack([encoder.raw(instance["request"]) for instance in instances])
    conditions = encoder.transform(raw_conditions)

    set_vocabulary = sorted({
        template["set"]
        for index in train_indices
        for axis in instances[index]["candidates"]
        for template in axis
        if template.get("set") is not None
    })
    max_candidates = max(len(axis) for instance in instances for axis in instance["candidates"])
    max_solutions = max(len(instance["top_k"]) for instance in instances)
    numeric_dim = 2 * len(STATS) + len(SOURCES) + len(TIERS) + 3 + len(GREENS) + len(set_vocabulary) + 2
    numeric = np.zeros((len(instances), 12, max_candidates, numeric_dim), dtype=np.float32)
    pool_mask = np.zeros((len(instances), 12, max_candidates), dtype=np.bool_)
    solutions = np.zeros((len(instances), max_solutions, 12), dtype=np.int64)
    solution_mask = np.zeros((len(instances), max_solutions), dtype=np.bool_)
    scores = np.zeros((len(instances), max_solutions), dtype=np.float64)
    tie_break_damages = np.zeros((len(instances), max_solutions), dtype=np.float64)
    best_scores = np.zeros(len(instances), dtype=np.float64)
    best_tie_break_damages = np.zeros(len(instances), dtype=np.float64)
    best_solutions = np.zeros((len(instances), 12), dtype=np.int64)
    fixed_solutions = np.zeros((len(instances), 12), dtype=np.int64)
    fixed_mask = np.zeros((len(instances), 12), dtype=np.bool_)
    raw_stats = np.zeros((len(instances), 12, max_candidates, len(STATS)), dtype=np.float32)
    set_membership = np.zeros((len(instances), 12, max_candidates, len(set_vocabulary)), dtype=np.float32)
    required_set_counts = np.zeros((len(instances), len(set_vocabulary)), dtype=np.float32)
    fixed_stats = np.zeros((len(instances), len(STATS)), dtype=np.float32)
    jiasu_min = np.zeros((len(instances), 1), dtype=np.float32)
    jiasu_is_additive = np.zeros(len(instances), dtype=np.bool_)

    for problem_index, instance in enumerate(instances):
        own_school = instance["request"]["loadout"]["school"]
        fixed = instance.get("fixed_stats")
        if fixed is None or "jiasu_is_additive" not in instance:
            raise ValueError(f"教师缺少约束元数据，请重新生成：{instance['problem_id']}")
        fixed_stats[problem_index] = [float(fixed.get(name, 0)) for name in STATS]
        jiasu_min[problem_index, 0] = float(instance["request"].get("constraints", {}).get("stats", {}).get("jiasu", {}).get("min") or 0)
        jiasu_is_additive[problem_index] = bool(instance["jiasu_is_additive"])
        for set_name, count in instance["request"].get("constraints", {}).get("required_sets", {}).items():
            if set_name not in set_vocabulary:
                raise ValueError(f"测试条件包含训练集未见套装：{set_name}")
            required_set_counts[problem_index, set_vocabulary.index(set_name)] = float(count)
        lookup: dict[tuple[Any, ...], tuple[int, int]] = {}
        for slot_index, axis in enumerate(instance["candidates"]):
            if axis[0]["choice"]["slot"] != SLOT_ORDER[slot_index]:
                raise ValueError(f"候选部位顺序异常：{instance['problem_id']}")
            for candidate_index, template in enumerate(axis):
                if template["school"] != own_school and template["choice"].get("school") != template["school"]:
                    raise ValueError(f"跨门派候选缺少 canonical school：{instance['problem_id']}")
                numeric[problem_index, slot_index, candidate_index] = _candidate_features(template, own_school, set_vocabulary)
                raw_stats[problem_index, slot_index, candidate_index] = [
                    float(template.get("stats", {}).get(name, 0))
                    + sum(float(socket.get(name, 0)) for socket in template.get("sockets", []))
                    for name in STATS
                ]
                if not template.get("cross_school", False) and template.get("set") in set_vocabulary:
                    set_membership[problem_index, slot_index, candidate_index, set_vocabulary.index(template["set"])] = 1.0
                pool_mask[problem_index, slot_index, candidate_index] = True
                lookup[_choice_key(template["choice"], own_school, template["school"])] = (slot_index, candidate_index)
        for locked in instance["request"].get("constraints", {}).get("locked", []):
            slot_index, candidate_index = lookup[_choice_key(locked, own_school)]
            fixed_mask[problem_index, slot_index] = True
            fixed_solutions[problem_index, slot_index] = candidate_index
        for solution_index, candidate in enumerate(instance["top_k"]):
            for choice in candidate["composed"]["loadout"]["choices"]:
                slot_index, candidate_index = lookup[_choice_key(choice, own_school)]
                solutions[problem_index, solution_index, slot_index] = candidate_index
            solution_mask[problem_index, solution_index] = True
            scores[problem_index, solution_index] = candidate["score"]
            tie_break_damages[problem_index, solution_index] = candidate.get("tie_break_damage", 0.0)
        best = instance["result"]["best"]
        if best is None:
            raise ValueError(f"教师没有最佳解：{instance['problem_id']}")
        best_scores[problem_index] = best["score"]
        best_tie_break_damages[problem_index] = best.get("tie_break_damage", 0.0)
        for choice in best["composed"]["loadout"]["choices"]:
            _, candidate_index = lookup[_choice_key(choice, own_school)]
            slot_index = SLOT_ORDER.index(choice["slot"])
            best_solutions[problem_index, slot_index] = candidate_index

    train_values = numeric[train_indices][pool_mask[train_indices]]
    feature_mean = train_values.mean(axis=0, dtype=np.float64)
    feature_std = train_values.std(axis=0, dtype=np.float64)
    feature_std[feature_std < 1e-6] = 1.0
    numeric = np.clip((numeric - feature_mean) / feature_std, -20.0, 20.0).astype(np.float32)
    numeric[~pool_mask] = 0.0

    output = output or raw_dir
    output.mkdir(parents=True, exist_ok=True)
    dataset_path = output / "dataset.npz"
    np.savez_compressed(
        dataset_path,
        numeric=numeric,
        pool_mask=pool_mask,
        condition=conditions,
        solutions=solutions,
        solution_mask=solution_mask,
        scores=scores,
        tie_break_damages=tie_break_damages,
        best_scores=best_scores,
        best_tie_break_damages=best_tie_break_damages,
        best_solutions=best_solutions,
        fixed_solutions=fixed_solutions,
        fixed_mask=fixed_mask,
        raw_stats=raw_stats,
        set_membership=set_membership,
        required_set_counts=required_set_counts,
        fixed_stats=fixed_stats,
        jiasu_min=jiasu_min,
        jiasu_is_additive=jiasu_is_additive,
        splits=splits,
    )
    preprocessing = {
        "stats": STATS,
        "set_vocabulary": set_vocabulary,
        "feature_mean": feature_mean.tolist(),
        "feature_std": feature_std.tolist(),
        "condition": encoder.to_dict(),
        "slot_order": SLOT_ORDER,
    }
    write_json(output / "preprocess.json", preprocessing)
    write_json(output / "prepared_manifest.json", {
        "schema": 1,
        "source_manifest": str((raw_dir / "manifest.json").resolve()),
        "split_seed": seed,
        "split_unit": "problem_id",
        "rotation_fingerprint": rotation_fingerprint,
        "objective": objective_name,
        "objective_samples": 50_000 if objective_name == "timeline:kill_probability" else 0,
        "objective_seed": 12_345 if objective_name == "timeline:kill_probability" else None,
        "problem_ids": [instance["problem_id"] for instance in instances],
        "splits": {name: [instances[index]["problem_id"] for index in np.flatnonzero(splits == value)] for name, value in [("train", 0), ("valid", 1), ("test", 2)]},
        "requests": [str((raw_dir / record["request"]).resolve()) for record in records],
        "instances": [str((raw_dir / record["path"]).resolve()) for record in records],
    })
    burn_dir = output / "burn"
    burn_dir.mkdir(parents=True, exist_ok=True)
    burn_arrays = {
        "numeric": numeric,
        "pool_mask": pool_mask.astype(np.uint8),
        "condition": conditions,
        "solutions": solutions,
        "solution_mask": solution_mask.astype(np.uint8),
        "scores": scores,
        "tie_break_damages": tie_break_damages,
        "best_scores": best_scores,
        "best_tie_break_damages": best_tie_break_damages,
        "best_solutions": best_solutions,
        "fixed_solutions": fixed_solutions,
        "fixed_mask": fixed_mask.astype(np.uint8),
        "raw_stats": raw_stats,
        "set_membership": set_membership,
        "required_set_counts": required_set_counts,
        "fixed_stats": fixed_stats,
        "jiasu_min": jiasu_min,
        "jiasu_is_additive": jiasu_is_additive.astype(np.uint8),
        "splits": splits,
    }
    burn_metadata = {}
    for name, array in burn_arrays.items():
        contiguous = np.ascontiguousarray(array)
        contiguous.tofile(burn_dir / f"{name}.bin")
        burn_metadata[name] = {
            "shape": list(contiguous.shape),
            "dtype": str(contiguous.dtype),
            "file": f"{name}.bin",
        }
    write_json(burn_dir / "dataset.json", {"schema": 1, "arrays": burn_metadata})
    return dataset_path


def load_prepared(dataset_path: Path) -> tuple[dict[str, np.ndarray], dict[str, Any], dict[str, Any]]:
    root = dataset_path.parent
    with np.load(dataset_path, allow_pickle=False) as arrays:
        data = {name: arrays[name] for name in arrays.files}
    return data, read_json(root / "preprocess.json"), read_json(root / "prepared_manifest.json")


def predicted_loadout(instance: dict[str, Any], prediction: np.ndarray) -> dict[str, Any]:
    request = copy.deepcopy(instance["request"])
    if prediction.shape != (12,):
        raise ValueError(f"预测形状必须为 [12]，实际为 {prediction.shape}")
    choices = []
    for slot, candidate_index in enumerate(prediction):
        axis = instance["candidates"][slot]
        if candidate_index < 0 or candidate_index >= len(axis):
            raise ValueError(f"部位 {slot} 的候选索引越界：{candidate_index}")
        choices.append(copy.deepcopy(axis[int(candidate_index)]["choice"]))
    request["loadout"]["choices"] = choices
    return request["loadout"]
