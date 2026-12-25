# JPCG 神经配装实验（v2.3）

独立原型，不接入 GPUI/Tauri，不替换 `jpcg_gear`、`jpcg_combo` 或 `jpcg_compute`。第一阶段仅研究莫问、固定附魔与五彩石、12 部位离散装备选择；默认 smoke 数据使用单技能期望伤害，便于在真实小空间内完整穷举。

**当前主线已迁移到 `experiments/neural_gear_burn/`：Burn 0.22 + WGPU 负责训练与 Rust 原生推理，第一套莫问时间轴使用独立连招指纹和质量感知损失。** 具体命令见 `experiments/neural_gear_burn/README.md`。本目录的 PyTorch 代码保留为早期对照实现；`generate-rotation` 与 `prepare` 仍负责可复现的数据扰动和数组编码，但不实现配装规则或伤害公式。

## 边界

- 教师 `gear-teacher export` 复用正式候选构建、属性合成和目标评分器，只关闭装饰枚举轴。`complete=true` 且 `stop_reason=exhausted` 才接受为最优教师。
- `gear-opt optimize/joint` 的输入、搜索空间、结果和正式前端均未改。新增接口只用于实验导出与单候选评分。
- Top-K 按 `(score, tie_break_damage)` 排序；评分缓存命中不会丢弃等价装备组合。`engine_evaluations` 只计真实评分器调用，区别于合法候选数。
- Python 不实现套装、属性约束或伤害公式。模型输出必须经 `gear-teacher evaluate`；非法配装不评分。
- `dataset.npz` 中 `numeric=[N,12,K_max,D]`、`pool_mask=[N,12,K_max]`、`solutions=[N,TopK,12]`。条件向量来自请求配置、敌方属性、增益、目标与约束；锁装/禁装通过实际候选池表达。
- 先按 `problem_id` 划分 train/valid/test，再展开 Top-K。归一化统计、套装词表和条件词表只由训练问题拟合。

## 环境与命令

在仓库根目录执行：

```sh
uv venv experiments/neural_gear/.venv
uv pip install --python experiments/neural_gear/.venv/bin/python \
  -r experiments/neural_gear/requirements.txt

export PYTHONPATH="$PWD/experiments/neural_gear"
PY=experiments/neural_gear/.venv/bin/python

# 1. 真实 Rust 教师：完整问题实例 + 候选池 + Top-K + 元数据
$PY -m neural_gear generate \
  --output experiments/neural_gear/data/smoke \
  --instances 12 --top-k 16 --seed 42

# 2. 实例级划分与编码
$PY -m neural_gear prepare \
  --input experiments/neural_gear/data/smoke --seed 123

# 3. 相同数据分别训练单次 Transformer、自回归 Transformer、Masked Diffusion
$PY -m neural_gear train \
  --data experiments/neural_gear/data/smoke/dataset.npz \
  --output experiments/neural_gear/checkpoints/smoke \
  --model all --epochs 30 --seed 2025 --device cpu

# 4. 真实引擎评分；benchmark 额外列出穷举教师 A
$PY -m neural_gear benchmark \
  --data experiments/neural_gear/data/smoke/dataset.npz \
  --checkpoints experiments/neural_gear/checkpoints/smoke \
  --output experiments/neural_gear/results/smoke \
  --diffusion-steps 4 8 16 --candidates 16 \
  --diffusion-sampler d3pm --device cpu

# 只比较神经模型，不重复教师汇总
$PY -m neural_gear evaluate \
  --data experiments/neural_gear/data/smoke/dataset.npz \
  --checkpoints experiments/neural_gear/checkpoints/smoke \
  --output experiments/neural_gear/results/smoke-models \
  --diffusion-steps 4 8 16 --candidates 16 \
  --diffusion-sampler d3pm --device cpu
```

测试：

```sh
cargo test -p jpcg_gear --locked
$PY -m unittest discover -s experiments/neural_gear/tests -v
```

## 模型

三种模型共享候选特征编码、部位嵌入、条件编码和候选 padding mask：

- `direct`：所有部位均为 MASK，一次前向同时预测 12 个分类分布。
- `autoregressive`：训练时把每个严格前缀展开成独立序列，预测下一部位；推理从左到右，当前与未来目标不可见。
- `diffusion`：离散 masked diffusion。按时间步以 `t/T` 的概率独立遮盖真实配装，损失先逐实例平均遮盖位置再对 batch 取均值；推理从全 MASK 开始，使用线性吸收态的跳步后验随机恢复类别，最后 `s=0` 恢复全部剩余部位。支持 4/8/16 步，不做索引高斯扩散，也不把模型输出当作已验证解。

候选生成统一支持 `--candidates M`：direct 与自回归在多候选模式下从类别分布采样，扩散默认使用 `d3pm` 概率采样；`--diffusion-sampler confidence` 保留早期按置信度确定性揭示的消融路径。重复配装只验证和评分一次，合法候选按 `(score, tie_break_damage)` 选择，完整候选明细保留在结果中。

候选特征包含原始装备属性、固定镶嵌属性、来源、升级档、饰品 variant、绿字、套装、跨门派标记和部位嵌入。装分不进入特征。

## 对照口径

`results/*/benchmark.json` 同时保留逐问题明细与汇总：

- 最优值命中率：合法解经正式评分后与教师最佳目标值在数值容差内一致；另列完全配装一致率。
- 相对最优差距：单列合法解均值；`invalid_as_1` 是显式的非法解惩罚口径，不混作原始差距。
- 合法配装率、真实评分器调用数、生成/去重/合法候选数、模型推理平均/P50/P95、含全部候选 Rust 评分总耗时平均/P50/P95。
- 参数量、检查点大小和评估进程峰值 RSS。教师进程内存不在当前原型中伪造估算，保留为空缺项。

教师耗时包含完整搜索与导出；神经方法总耗时包含每次独立 Rust 进程的规则验证和评分。若要比较纯内核搜索速度，必须另做常驻服务基准，不能用当前端到端数字冒充。

## 后续实验门槛

1. 当前第一套时间轴正式集覆盖 256 个独立问题、50,000 样本、固定及独立 MC seed，但每题只有六个自由部位；必须继续验证全解锁十二部位、更多装备池和多种数据划分。
2. 每套连招使用独立 checkpoint 与指纹。新增连招、技能或机制版本后必须重新校准、生成教师并训练，不能沿用旧连招的目标值或模型。
3. Burn + WGPU 训练与 Rust 原生推理已在独立实验程序实现；正式 GPUI 集成、手机端性能、附魔与五彩石联合优化、其他职业仍属后续扩展。
