use burn::{
    module::Module,
    nn::{Embedding, EmbeddingConfig, LayerNorm, LayerNormConfig, Linear, LinearConfig},
    prelude::{Config, Tensor},
    tensor::{Bool, Int, activation::gelu},
};

#[derive(Config, Debug)]
pub struct GearModelConfig {
    pub numeric_dim: usize,
    pub dynamic_dim: usize,
    pub condition_dim: usize,
    pub hidden_dim: usize,
    pub layers: usize,
    pub heads: usize,
    pub diffusion_steps: usize,
    pub slots: usize,
}

#[derive(Module, Debug)]
struct Mlp {
    input: Linear,
    output: Linear,
}

impl Mlp {
    fn forward<const D: usize>(&self, input: Tensor<D>) -> Tensor<D> {
        self.output.forward(gelu(self.input.forward(input)))
    }
}

#[derive(Module, Debug)]
struct Attention {
    query: Linear,
    key: Linear,
    value: Linear,
    output: Linear,
    heads: usize,
    head_dim: usize,
}

impl Attention {
    fn forward(&self, input: Tensor<3>, pool: Tensor<2, Bool>) -> Tensor<3> {
        let [batch, length, hidden] = input.dims();
        let project = |layer: &Linear| {
            layer
                .forward(input.clone())
                .reshape([batch, length, self.heads, self.head_dim])
                .swap_dims(1, 2)
        };
        let query = project(&self.query);
        let key = project(&self.key);
        let value = project(&self.value);
        let scale = (self.head_dim as f32).sqrt();
        let scores = query.matmul(key.swap_dims(2, 3)) / scale;
        let mask = pool
            .reshape([batch, 1, 1, length])
            .bool_not()
            .expand([batch, self.heads, length, length]);
        let attention = burn::tensor::activation::softmax(scores.mask_fill(mask, -1.0e9), 3);
        let context = attention
            .matmul(value)
            .swap_dims(1, 2)
            .reshape([batch, length, hidden]);
        self.output.forward(context)
    }
}

#[derive(Module, Debug)]
struct Block {
    attention_norm: LayerNorm,
    attention: Attention,
    feedforward_norm: LayerNorm,
    feedforward: Mlp,
}

impl Block {
    fn forward(&self, input: Tensor<3>, pool: Tensor<2, Bool>) -> Tensor<3> {
        let input = input.clone()
            + self
                .attention
                .forward(self.attention_norm.forward(input), pool);
        input.clone()
            + self
                .feedforward
                .forward(self.feedforward_norm.forward(input))
    }
}

/// PDF 式（7）—（10）：每个候选都是 Token，最终由共享标量分类头输出候选 logit。
/// 装备索引只作为离散类别，不进入高斯扩散。
#[derive(Module, Debug)]
pub struct GearModel {
    candidate_input: Linear,
    candidate_output: Linear,
    condition_input: Linear,
    condition_output: Linear,
    slots: Embedding,
    states: Embedding,
    times: Embedding,
    blocks: Vec<Block>,
    norm: LayerNorm,
    output: Linear,
}

impl GearModelConfig {
    pub fn init(&self, device: &burn::prelude::Device) -> GearModel {
        assert!(
            self.heads > 0 && self.hidden_dim % self.heads == 0,
            "hidden_dim 必须能被 heads 整除"
        );
        let mlp = |input, hidden, output| Mlp {
            input: LinearConfig::new(input, hidden).init(device),
            output: LinearConfig::new(hidden, output).init(device),
        };
        let blocks = (0..self.layers)
            .map(|_| Block {
                attention_norm: LayerNormConfig::new(self.hidden_dim).init(device),
                attention: Attention {
                    query: LinearConfig::new(self.hidden_dim, self.hidden_dim).init(device),
                    key: LinearConfig::new(self.hidden_dim, self.hidden_dim).init(device),
                    value: LinearConfig::new(self.hidden_dim, self.hidden_dim).init(device),
                    output: LinearConfig::new(self.hidden_dim, self.hidden_dim).init(device),
                    heads: self.heads,
                    head_dim: self.hidden_dim / self.heads,
                },
                feedforward_norm: LayerNormConfig::new(self.hidden_dim).init(device),
                feedforward: mlp(self.hidden_dim, self.hidden_dim * 4, self.hidden_dim),
            })
            .collect();
        GearModel {
            candidate_input: LinearConfig::new(
                self.numeric_dim + self.dynamic_dim,
                self.hidden_dim,
            )
            .init(device),
            candidate_output: LinearConfig::new(self.hidden_dim, self.hidden_dim).init(device),
            condition_input: LinearConfig::new(self.condition_dim, self.hidden_dim).init(device),
            condition_output: LinearConfig::new(self.hidden_dim, self.hidden_dim).init(device),
            slots: EmbeddingConfig::new(self.slots, self.hidden_dim).init(device),
            states: EmbeddingConfig::new(3, self.hidden_dim).init(device),
            times: EmbeddingConfig::new(self.diffusion_steps + 1, self.hidden_dim).init(device),
            blocks,
            norm: LayerNormConfig::new(self.hidden_dim).init(device),
            output: LinearConfig::new(self.hidden_dim, 1).init(device),
        }
    }
}

impl GearModel {
    #[allow(clippy::too_many_arguments)]
    pub fn forward(
        &self,
        numeric: Tensor<4>,
        dynamic: Tensor<4>,
        condition: Tensor<2>,
        pool: Tensor<3, Bool>,
        state_ids: Tensor<3, Int>,
        slot_ids: Tensor<2, Int>,
        timestep: Tensor<1, Int>,
    ) -> Tensor<3> {
        let [batch, slots, candidates, _] = numeric.dims();
        let hidden = self.condition_output.weight.dims()[0];
        let features = Tensor::cat(vec![numeric, dynamic], 3);
        let mut tokens = self
            .candidate_output
            .forward(gelu(self.candidate_input.forward(features)));
        let slot = self
            .slots
            .forward(slot_ids)
            .unsqueeze_dim::<4>(2)
            .expand([batch, slots, candidates, hidden]);
        let states = self
            .states
            .forward(state_ids.reshape([batch, slots * candidates]))
            .reshape([batch, slots, candidates, hidden]);
        let condition = self
            .condition_output
            .forward(gelu(self.condition_input.forward(condition)))
            .reshape([batch, 1, 1, hidden])
            .expand([batch, slots, candidates, hidden]);
        let time = self
            .times
            .forward(timestep.reshape([batch, 1]))
            .reshape([batch, 1, 1, hidden])
            .expand([batch, slots, candidates, hidden]);
        tokens = tokens + slot + states + condition + time;
        let pool_flat = pool.clone().reshape([batch, slots * candidates]);
        let mut encoded = tokens.reshape([batch, slots * candidates, hidden]);
        for block in &self.blocks {
            encoded = block.forward(encoded, pool_flat.clone());
        }
        let logits = self
            .output
            .forward(self.norm.forward(encoded))
            .reshape([batch, slots, candidates]);
        logits.mask_fill(pool.bool_not(), -1.0e9)
    }
}

/// PDF 式（12）：先逐实例平均被遮盖部位，再对 batch 取均值；锁装不进入分母。
pub fn masked_cross_entropy(
    logits: Tensor<3>,
    target: Tensor<2, Int>,
    masked: Tensor<2, Bool>,
    example_weights: Tensor<1>,
) -> Tensor<1> {
    masked_cross_entropy_from_log_prob(
        burn::tensor::activation::log_softmax(logits, 2),
        target,
        masked,
        example_weights,
    )
}

pub fn masked_cross_entropy_from_log_prob(
    log_prob: Tensor<3>,
    target: Tensor<2, Int>,
    masked: Tensor<2, Bool>,
    example_weights: Tensor<1>,
) -> Tensor<1> {
    let [batch, slots, _] = log_prob.dims();
    let losses = -log_prob
        .gather(2, target.unsqueeze_dim::<3>(2))
        .reshape([batch, slots]);
    let weights = masked.float();
    let per_example = ((losses * weights.clone()).sum_dim(1) / weights.sum_dim(1).clamp_min(1.0))
        .reshape([batch]);
    (per_example * example_weights.clone()).sum() / example_weights.sum().clamp_min(1.0e-6)
}

/// 同一部分配装下比较当前教师解与最佳解；等价项 direction=0，不产生排名梯度。
pub fn masked_preference_loss(
    log_prob: Tensor<3>,
    target: Tensor<2, Int>,
    preference_target: Tensor<2, Int>,
    masked: Tensor<2, Bool>,
    preference_direction: Tensor<1>,
) -> Tensor<1> {
    let [batch, slots, _] = log_prob.dims();
    let current = log_prob
        .clone()
        .gather(2, target.unsqueeze_dim::<3>(2))
        .reshape([batch, slots]);
    let preferred = log_prob
        .gather(2, preference_target.unsqueeze_dim::<3>(2))
        .reshape([batch, slots]);
    let mask = masked.float();
    let counts = mask.clone().sum_dim(1);
    let active = counts.clone().reshape([batch]).greater_elem(0.0).float();
    let advantage = ((preferred - current) * mask.clone()).sum_dim(1) / counts.clamp_min(1.0);
    let margin = advantage.reshape([batch]) * preference_direction.clone();
    let losses = burn::tensor::activation::softplus(-margin, 1.0);
    (losses * preference_direction.abs() * active).sum() / batch as f32
}
