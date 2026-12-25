# Burn + WGPU 专属连招神经配装

这是 `experiments/neural_gear` 的 Rust 原生训练／推理主线。模型、训练、checkpoint 重载和候选生成均使用 Burn 0.22；默认设备为 WGPU。它不替换 `jpcg_gear`、`jpcg_combo`、`jpcg_compute`，也不接入正式前端。

## 当前范围

- 只使用莫问第一套已冻结时间轴；每套连招必须拥有独立 checkpoint 和 `rotation_fingerprint`。
- 固定附魔与五彩石，只生成 12 个装备部位的离散候选索引。
- 数据按完整 `problem_id` 划分训练、验证和测试，禁止同一问题的 Top-K 解跨集合。
- 教师与模型复算均为 50,000 MC 样本；固定 seed 为 12345，独立复算 seed 默认 54321。
- 目标严格按 `(kill_probability, total_damage)` 字典序比较。100% 只表示该次固定样本全部击杀，之后仍比较总伤。
- 锁装、候选池、加速阈值和套装要求由规则与动态可行掩码约束；最终解仍由正式 JPCG 合成器、规则验证器和时间轴评分器裁决。

## 目录

- `src/model.rs`：候选 Token Transformer、Masked CE 与教师偏好排名损失。
- `src/batch.rs`：Direct／自回归／扩散训练状态、两级质量权重、锁装和动态约束。
- `src/sampler.rs`：多候选生成及 D3PM 4／8／16 步跳步后验。
- `src/rotation.rs`：复用莫问技能与机制宿主、冻结请求、连招指纹、教师导出和校准。
- `src/engine.rs`：真实候选评分、严格两级选择与独立 seed 复算。
- `src/train.rs`：WGPU 训练、真实验证目标选模和 Burnpack 保存。
- `src/benchmark.rs`：逐题推理耗时、候选评分、回退、内存及独立 seed 报告。

## 可复现命令

在仓库根目录执行。Python 只负责数据扰动和数组编码，不实现任何伤害或配装规则。

```sh
# 构建 Rust 原生训练／推理程序
cargo build --release --manifest-path experiments/neural_gear_burn/Cargo.toml

# 将当前应用导出的草稿补全为自包含时间轴请求；已冻结请求不会被重载覆盖
experiments/neural_gear_burn/target/release/neural-gear-burn prepare-rotation \
  --request experiments/neural_gear/requests/rotation-1.json \
  --output experiments/neural_gear/requests/rotation-1-complete.json

# 用请求内当前配装校准界面数值
JPCG_DATA_DIR="$PWD/examples/jpcg_mowen/data" \
experiments/neural_gear_burn/target/release/neural-gear-burn evaluate \
  --catalog examples/jpcg_mowen/data/mowen/gear \
  --request experiments/neural_gear/requests/rotation-1-complete.json

# 生成并编码 256 个独立问题；每题六个自由部位，64 或 144 个组合完整穷举
PYTHONPATH="$PWD/experiments/neural_gear" \
experiments/neural_gear/.venv/bin/python -m neural_gear generate-rotation \
  --base-request experiments/neural_gear/requests/rotation-1-complete.json \
  --output experiments/neural_gear/data/rotation-1-full \
  --instances 256 --top-k 64 --seed 42

PYTHONPATH="$PWD/experiments/neural_gear" \
experiments/neural_gear/.venv/bin/python -m neural_gear prepare \
  --input experiments/neural_gear/data/rotation-1-full --seed 123

# 三架构使用同一数据、参数量级和真实验证目标；按验证集最佳 epoch 保存
JPCG_DATA_DIR="$PWD/examples/jpcg_mowen/data" \
experiments/neural_gear_burn/target/release/neural-gear-burn train \
  --data experiments/neural_gear/data/rotation-1-full/burn \
  --output experiments/neural_gear_burn/checkpoints/rotation-1-quality \
  --model all --epochs 50 --batch-size 32 --learning-rate 0.0005 \
  --hidden-dim 128 --layers 3 --heads 8 --diffusion-steps 32 \
  --seed 2025 --validation-interval 5 --validation-candidates 16 \
  --max-validation-rows 512 --ranking-weight 0.25

# Direct、AR、D3PM 4/8/16 步统一测试；每题最多 16 个生成候选
JPCG_DATA_DIR="$PWD/examples/jpcg_mowen/data" \
experiments/neural_gear_burn/target/release/neural-gear-burn benchmark \
  --data experiments/neural_gear/data/rotation-1-full/burn \
  --checkpoints experiments/neural_gear_burn/checkpoints/rotation-1-quality \
  --output experiments/neural_gear_burn/results/rotation-1-quality \
  --candidates 16 --diffusion-steps 4 8 16 --verification-seed 54321
```

测试：

```sh
cargo test --manifest-path experiments/neural_gear_burn/Cargo.toml
cargo test -p jpcg_gear --locked
cargo test -p jpcg_core -- golden
PYTHONPATH="$PWD/experiments/neural_gear" \
experiments/neural_gear/.venv/bin/python -m unittest discover \
  -s experiments/neural_gear/tests -v
```

## 第一套连招实测（2026-12-25）

256 个完整问题按 179／38／39 划分训练、验证和测试；测试集 39 题此前未参与训练或选模。三种架构均为 652,161 参数、50 轮训练，每题最多生成 16 套候选，去重后由正式 JPCG 规则与时间轴引擎复算。以下结果来自 `results/rotation-1-quality/benchmark.json` 的最终复跑。

| 方法 | 最佳击杀率命中 | 完整两级目标命中 | 原始合法率 | 平均总耗时 | P95 总耗时 | 测试集评分调用 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 穷举教师 | 100% | 100% | 100% | 171.24 ms | 427.44 ms | 2,042 |
| Direct | 97.44% | 84.62% | 100% | 32.89 ms | 67.94 ms | 268 |
| 自回归 | 89.74% | 79.49% | 100% | 74.25 ms | 98.91 ms | 344 |
| D3PM 4 步 | 97.44% | 92.31% | 100% | 43.08 ms | 63.82 ms | 313 |
| **D3PM 8 步** | **100%** | **92.31%** | **100%** | **59.87 ms** | **83.62 ms** | **332** |
| D3PM 16 步 | 97.44% | 84.62% | 100% | 87.11 ms | 116.22 ms | 346 |

本轮按“击杀率优先、总伤打破并列”选择 **D3PM 8 步**：39／39 题命中最佳击杀率，36／39 题同时命中最佳总伤；平均总耗时为穷举的约 1／2.86，P95 为约 1／5.11，真实评分调用减少约 83.7%。Direct 更快，但完整目标命中只有 33／39，因此不作为质量优先配置。

独立 seed 54321、每套配装 50,000 样本复算中，D3PM 8 步相对固定 seed 教师最佳配装的平均击杀率差为 0 个百分点，P95 绝对差为 0 个百分点，平均总伤差为 -57.90；36／39 题不劣于教师配装。这里的教师配装只在固定 seed 12345 下完成穷举，独立 seed 复算不重新声明全局最优。

模型文件为 `checkpoints/rotation-1-quality/diffusion.burnpack`，大小 2,614,532 字节（约 2.49 MiB）；同目录包含配置、预处理、冻结连招和数据契约。模型总耗时是预热后的 WGPU 推理加真实候选评分，不含离线训练、教师数据生成或独立 seed 验证；穷举耗时来自教师导出记录。所有方法原始合法率均为 100%，未触发穷举回退。

同一 release 二进制连续复跑两次，候选、质量、合法率、调用数和独立 seed 结果逐字段一致；耗时与进程峰值内存属于运行测量，不作为逐位复现字段。

## 质量感知损失

每个 Top-K 教师解保留 `(score, tie_break_damage)`。Masked CE 的样本权重由它相对本题最佳解的质量决定，不再使用“最佳解权重 2、其余全部为 1”。此外，在同一个随机遮盖状态下比较当前教师解与最佳解的 masked log-probability：

```text
L = L_masked_CE + λ · softplus(-(logp(best) - logp(current)))
```

只有两侧候选在当前动态约束下都合法的遮盖位置才产生排名项；等价解与无可比较位置的条目不产生排名梯度。默认 `λ=0.25`。严格顺序始终是击杀率优先，击杀率相同才比较总伤。

## 集成边界

checkpoint 元数据包含模型结构、参数量所需维度、训练 seed、最佳 epoch、目标类型、质量损失版本和连招指纹。加载时指纹不一致会直接报错，不能把一套连招的模型用于另一套连招。

模型目录还包含 `preprocess.json`（特征归一化、条件词表和套装词表）、`rotation-request.json`（完整冻结连招）与 `data-contract.json`（目标、样本、seed 和划分协议）。`src/lib.rs` 公开 `Dataset`、`load_model`、`generate_candidates`、`Engine` 等 Rust 接口，正式调用方无需启动 Python；候选仍必须交给 `Engine` 或等价正式 JPCG 规则链复算。

当前交付是 Rust 原生实验程序和 Burnpack，不修改 GPUI 正式配装流程。全解锁十二部位、其他装备池、其他连招、附魔／五彩石联合优化以及手机端性能，都需要各自重新生成教师并验证；本数据集不能替代这些验证。
