from __future__ import annotations

import math
from typing import Any

import torch
from torch import nn
from torch.nn import functional as F


class GearTransformer(nn.Module):
    """共享候选编码 + 条件/部分配装 token；离散分类输出，不对索引做高斯扩散。"""

    def __init__(
        self,
        numeric_dim: int,
        condition_dim: int,
        max_candidates: int,
        mode: str,
        hidden_dim: int = 64,
        layers: int = 2,
        heads: int = 4,
        diffusion_steps: int = 32,
        slots: int = 12,
    ):
        super().__init__()
        if mode not in {"direct", "autoregressive", "diffusion"}:
            raise ValueError(f"未知模型：{mode}")
        if hidden_dim % heads:
            raise ValueError("hidden_dim 必须能被 heads 整除")
        self.mode = mode
        self.slots = slots
        self.max_candidates = max_candidates
        self.diffusion_steps = diffusion_steps
        self.hidden_dim = hidden_dim
        self.candidate_encoder = nn.Sequential(
            nn.Linear(numeric_dim, hidden_dim),
            nn.GELU(),
            nn.Linear(hidden_dim, hidden_dim),
        )
        self.condition_encoder = nn.Sequential(
            nn.Linear(condition_dim, hidden_dim), nn.GELU(), nn.Linear(hidden_dim, hidden_dim)
        )
        self.slot_embedding = nn.Embedding(slots, hidden_dim)
        self.state_embedding = nn.Embedding(3, hidden_dim)
        self.time_embedding = nn.Embedding(diffusion_steps + 1, hidden_dim)
        layer = nn.TransformerEncoderLayer(
            d_model=hidden_dim,
            nhead=heads,
            dim_feedforward=hidden_dim * 4,
            dropout=0.1,
            activation="gelu",
            batch_first=True,
            norm_first=True,
        )
        self.encoder = nn.TransformerEncoder(layer, num_layers=layers, enable_nested_tensor=False)
        self.norm = nn.LayerNorm(hidden_dim)
        self.output = nn.Linear(hidden_dim, 1)

    def config(self) -> dict[str, Any]:
        return {
            "numeric_dim": self.candidate_encoder[0].in_features,
            "condition_dim": self.condition_encoder[0].in_features,
            "max_candidates": self.max_candidates,
            "mode": self.mode,
            "hidden_dim": self.hidden_dim,
            "layers": len(self.encoder.layers),
            "heads": self.encoder.layers[0].self_attn.num_heads,
            "diffusion_steps": self.diffusion_steps,
            "slots": self.slots,
        }

    def forward(
        self,
        numeric: torch.Tensor,
        pool_mask: torch.Tensor,
        condition: torch.Tensor,
        state: torch.Tensor,
        visible: torch.Tensor,
        timestep: torch.Tensor | None = None,
    ) -> torch.Tensor:
        batch, slots, candidates, _ = numeric.shape
        if slots != self.slots:
            raise ValueError(f"模型支持 {self.slots} 部位，输入为 {slots}")
        slot = self.slot_embedding.weight[:slots]
        candidate = self.candidate_encoder(numeric) + slot[None, :, None, :]
        candidate_ids = torch.arange(candidates, device=numeric.device).view(1, 1, candidates)
        selected = state.unsqueeze(-1) == candidate_ids
        state_ids = torch.where(visible.unsqueeze(-1), selected.long(), torch.full_like(selected, 2, dtype=torch.long))
        condition_token = self.condition_encoder(condition)
        if timestep is None:
            timestep = torch.zeros(batch, dtype=torch.long, device=numeric.device)
        candidate = (
            candidate
            + self.state_embedding(state_ids)
            + condition_token[:, None, None, :]
            + self.time_embedding(timestep)[:, None, None, :]
        )
        tokens = candidate.reshape(batch, slots * candidates, self.hidden_dim)
        encoded = self.encoder(tokens, src_key_padding_mask=~pool_mask.reshape(batch, slots * candidates))
        encoded = self.norm(encoded).view(batch, slots, candidates, self.hidden_dim)
        logits = self.output(encoded).squeeze(-1)
        return logits.masked_fill(~pool_mask, float("-inf"))


def masked_cross_entropy(
    logits: torch.Tensor,
    target: torch.Tensor,
    masked: torch.Tensor,
) -> torch.Tensor:
    """式（12）：先逐实例平均遮盖位置，再对 batch 取期望。"""
    losses = F.cross_entropy(
        logits.reshape(-1, logits.shape[-1]),
        target.reshape(-1),
        reduction="none",
    ).view(target.shape)
    per_example = (losses * masked).sum(dim=1) / masked.sum(dim=1).clamp_min(1)
    return per_example.mean()


def training_loss(model: GearTransformer, batch: dict[str, torch.Tensor]) -> torch.Tensor:
    numeric = batch["numeric"]
    pool_mask = batch["pool_mask"]
    condition = batch["condition"]
    target = batch["target"]
    batch_size, slots = target.shape
    if model.mode == "direct":
        visible = torch.zeros_like(target, dtype=torch.bool)
        logits = model(numeric, pool_mask, condition, target, visible)
        return F.cross_entropy(logits.reshape(-1, logits.shape[-1]), target.reshape(-1))
    if model.mode == "autoregressive":
        # 每个输出位置只看严格前缀；通过展开为独立序列避免当前/未来目标泄漏。
        visible = torch.tril(torch.ones(slots, slots, dtype=torch.bool, device=target.device), diagonal=-1)
        visible = visible.unsqueeze(0).expand(batch_size, slots, slots).reshape(batch_size * slots, slots)
        repeated_numeric = numeric.unsqueeze(1).expand(batch_size, slots, *numeric.shape[1:]).reshape(batch_size * slots, *numeric.shape[1:])
        repeated_pool = pool_mask.unsqueeze(1).expand(batch_size, slots, *pool_mask.shape[1:]).reshape(batch_size * slots, *pool_mask.shape[1:])
        repeated_condition = condition.unsqueeze(1).expand(batch_size, slots, condition.shape[-1]).reshape(batch_size * slots, condition.shape[-1])
        repeated_target = target.unsqueeze(1).expand(batch_size, slots, slots).reshape(batch_size * slots, slots)
        logits = model(repeated_numeric, repeated_pool, repeated_condition, repeated_target, visible)
        position = torch.arange(slots, device=target.device).repeat(batch_size)
        next_logits = logits[torch.arange(batch_size * slots, device=target.device), position]
        return F.cross_entropy(next_logits, target.reshape(-1))
    timestep = torch.randint(1, model.diffusion_steps + 1, (batch_size,), device=target.device)
    probability = timestep.float().div(model.diffusion_steps).view(batch_size, 1)
    masked = torch.rand(target.shape, device=target.device) < probability
    logits = model(numeric, pool_mask, condition, target, ~masked, timestep)
    return masked_cross_entropy(logits, target, masked)


def _draw(logits: torch.Tensor, sample: bool) -> torch.Tensor:
    if not sample:
        return logits.argmax(dim=-1)
    probabilities = F.softmax(logits, dim=-1)
    return torch.multinomial(probabilities.reshape(-1, probabilities.shape[-1]), 1).view(logits.shape[:-1])


def diffusion_schedule(total_steps: int, steps: int) -> list[tuple[int, int]]:
    """把 T→0 分成若干跳步；(t, s) 分别表示当前和前一时间点。"""
    if steps <= 0:
        raise ValueError("扩散步数必须大于 0")
    if steps > total_steps:
        raise ValueError(f"扩散步数 {steps} 不能超过训练时间步 {total_steps}")
    current = [total_steps - step * total_steps // steps for step in range(steps)]
    return [(t, current[index + 1] if index + 1 < len(current) else 0) for index, t in enumerate(current)]


def recovery_probability(timestep: int, previous: int, total_steps: int) -> float:
    """线性遮盖日程下 q(x_s=x_0 | x_t=MASK, x_0) 的跳步后验。"""
    if not 0 <= previous < timestep <= total_steps:
        raise ValueError("扩散时间点必须满足 0 <= previous < timestep <= total_steps")
    alpha_current = 1.0 - timestep / total_steps
    alpha_previous = 1.0 - previous / total_steps
    return (alpha_previous - alpha_current) / (1.0 - alpha_current)


@torch.inference_mode()
def generate(
    model: GearTransformer,
    numeric: torch.Tensor,
    pool_mask: torch.Tensor,
    condition: torch.Tensor,
    steps: int = 8,
    sampler: str = "d3pm",
    sample: bool = False,
) -> torch.Tensor:
    model.eval()
    batch, slots, candidates, _ = numeric.shape
    state = torch.zeros(batch, slots, dtype=torch.long, device=numeric.device)
    if model.mode == "direct":
        visible = torch.zeros_like(state, dtype=torch.bool)
        return _draw(model(numeric, pool_mask, condition, state, visible), sample)
    if model.mode == "autoregressive":
        visible = torch.zeros_like(state, dtype=torch.bool)
        for slot in range(slots):
            logits = model(numeric, pool_mask, condition, state, visible)
            state[:, slot] = _draw(logits[:, slot], sample)
            visible[:, slot] = True
        return state
    if sampler not in {"d3pm", "confidence"}:
        raise ValueError(f"未知扩散采样器：{sampler}")
    visible = torch.zeros_like(state, dtype=torch.bool)
    schedule = diffusion_schedule(model.diffusion_steps, steps)
    for step, (timestep, previous) in enumerate(schedule):
        time = torch.full((batch,), timestep, dtype=torch.long, device=numeric.device)
        logits = model(numeric, pool_mask, condition, state, visible, time)
        if sampler == "d3pm":
            proposal = _draw(logits, True)
            if previous == 0:
                restore = ~visible
            else:
                probability = recovery_probability(timestep, previous, model.diffusion_steps)
                restore = (torch.rand(state.shape, device=state.device) < probability) & ~visible
            state = torch.where(restore, proposal, state)
            visible |= restore
            continue

        # 保留原型解码作消融：按置信度揭示，不重新遮盖已恢复位置。
        proposal = logits.argmax(dim=-1)
        confidence = F.log_softmax(logits, dim=-1).max(dim=-1).values
        confidence = confidence.masked_fill(visible, float("-inf"))
        remaining_steps = steps - step
        for row in range(batch):
            remaining = int((~visible[row]).sum().item())
            if remaining == 0:
                continue
            count = math.ceil(remaining / remaining_steps)
            selected = confidence[row].topk(count).indices
            state[row, selected] = proposal[row, selected]
            visible[row, selected] = True
    if not bool(visible.all()):
        raise RuntimeError("扩散采样结束时仍存在 MASK 部位")
    return state


@torch.inference_mode()
def generate_candidates(
    model: GearTransformer,
    numeric: torch.Tensor,
    pool_mask: torch.Tensor,
    condition: torch.Tensor,
    samples: int,
    steps: int = 8,
    sampler: str = "d3pm",
) -> torch.Tensor:
    """在候选维批量生成；direct/AR 多候选使用类别采样，扩散使用指定采样器。"""
    if samples <= 0:
        raise ValueError("候选数必须大于 0")
    batch = numeric.shape[0]
    repeated_numeric = numeric.repeat_interleave(samples, dim=0)
    repeated_pool = pool_mask.repeat_interleave(samples, dim=0)
    repeated_condition = condition.repeat_interleave(samples, dim=0)
    predictions = generate(
        model,
        repeated_numeric,
        repeated_pool,
        repeated_condition,
        steps=steps,
        sampler=sampler,
        sample=samples > 1,
    )
    return predictions.view(batch, samples, model.slots)
