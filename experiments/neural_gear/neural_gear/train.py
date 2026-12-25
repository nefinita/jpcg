from __future__ import annotations

import copy
import json
from pathlib import Path
import random
import time
from typing import Any

import numpy as np
import torch

from .data import load_prepared
from .engine import write_json
from .models import GearTransformer, training_loss


def examples(data: dict[str, np.ndarray], split: int) -> list[tuple[int, int]]:
    result = []
    for problem in np.flatnonzero(data["splits"] == split):
        for solution in np.flatnonzero(data["solution_mask"][problem]):
            result.append((int(problem), int(solution)))
    if not result:
        raise ValueError(f"数据划分 {split} 没有样本")
    return result


def _batch(data: dict[str, np.ndarray], rows: list[tuple[int, int]], device: torch.device) -> dict[str, torch.Tensor]:
    problems = np.asarray([row[0] for row in rows], dtype=np.int64)
    targets = np.stack([data["solutions"][problem, solution] for problem, solution in rows])
    return {
        "numeric": torch.from_numpy(data["numeric"][problems]).to(device),
        "pool_mask": torch.from_numpy(data["pool_mask"][problems]).to(device),
        "condition": torch.from_numpy(data["condition"][problems]).to(device),
        "target": torch.from_numpy(targets).to(device),
    }


def _epoch(
    model: GearTransformer,
    data: dict[str, np.ndarray],
    rows: list[tuple[int, int]],
    device: torch.device,
    batch_size: int,
    optimizer: torch.optim.Optimizer | None,
    rng: random.Random,
) -> float:
    model.train(optimizer is not None)
    order = rows.copy()
    if optimizer is not None:
        rng.shuffle(order)
    total = 0.0
    count = 0
    for start in range(0, len(order), batch_size):
        selected = order[start:start + batch_size]
        batch = _batch(data, selected, device)
        if optimizer is not None:
            optimizer.zero_grad(set_to_none=True)
        loss = training_loss(model, batch)
        if optimizer is not None:
            loss.backward()
            torch.nn.utils.clip_grad_norm_(model.parameters(), 1.0)
            optimizer.step()
        total += float(loss.detach().cpu()) * len(selected)
        count += len(selected)
    return total / count


def train_one(
    data: dict[str, np.ndarray],
    preprocessing: dict[str, Any],
    mode: str,
    output: Path,
    epochs: int,
    batch_size: int,
    learning_rate: float,
    hidden_dim: int,
    layers: int,
    heads: int,
    diffusion_steps: int,
    seed: int,
    device_name: str,
) -> Path:
    torch.manual_seed(seed)
    np.random.seed(seed)
    torch.set_num_threads(1)
    device = torch.device(device_name)
    train_rows = examples(data, 0)
    valid_rows = examples(data, 1)
    model = GearTransformer(
        numeric_dim=int(data["numeric"].shape[-1]),
        condition_dim=int(data["condition"].shape[-1]),
        max_candidates=int(data["pool_mask"].shape[-1]),
        mode=mode,
        hidden_dim=hidden_dim,
        layers=layers,
        heads=heads,
        diffusion_steps=diffusion_steps,
    ).to(device)
    optimizer = torch.optim.AdamW(model.parameters(), lr=learning_rate, weight_decay=1e-4)
    rng = random.Random(seed)
    best_loss = float("inf")
    best_state = None
    best_epoch = 0
    history = []
    started = time.perf_counter()
    for epoch in range(1, epochs + 1):
        train_loss = _epoch(model, data, train_rows, device, batch_size, optimizer, rng)
        # 每个 epoch 的扩散验证使用相同起始随机状态，减少模型选择噪声。
        torch.manual_seed(seed + 100_000)
        with torch.no_grad():
            valid_loss = _epoch(model, data, valid_rows, device, batch_size, None, rng)
        history.append({"epoch": epoch, "train_loss": train_loss, "valid_loss": valid_loss})
        if valid_loss < best_loss:
            best_loss = valid_loss
            best_state = copy.deepcopy(model.state_dict())
            best_epoch = epoch
        print(f"{mode} epoch {epoch:03d}: train={train_loss:.5f} valid={valid_loss:.5f}")
    if best_state is None:
        raise RuntimeError("训练没有产生检查点")
    output.mkdir(parents=True, exist_ok=True)
    checkpoint_path = output / f"{mode}.pt"
    temporary = output / f".{mode}.pt.tmp"
    torch.save({
        "schema": 1,
        "model_config": model.config(),
        "model_state": best_state,
        "preprocessing": preprocessing,
        "best_epoch": best_epoch,
        "best_valid_loss": best_loss,
        "seed": seed,
        "diffusion_training_steps": diffusion_steps,
    }, temporary)
    temporary.replace(checkpoint_path)
    write_json(output / f"{mode}-training.json", {
        "mode": mode,
        "seed": seed,
        "epochs": epochs,
        "best_epoch": best_epoch,
        "best_valid_loss": best_loss,
        "elapsed_seconds": time.perf_counter() - started,
        "history": history,
    })
    return checkpoint_path


def train_all(dataset_path: Path, output: Path, modes: list[str], **kwargs: Any) -> list[Path]:
    data, preprocessing, _ = load_prepared(dataset_path)
    paths = []
    base_seed = kwargs["seed"]
    parameters = {key: value for key, value in kwargs.items() if key != "seed"}
    for offset, mode in enumerate(modes):
        paths.append(train_one(data, preprocessing, mode, output, seed=base_seed + offset, **parameters))
    return paths
