//! JPCG 神经配装实验的 Burn 原生训练与推理接口。
//!
//! 调用方必须提供与 checkpoint 相同连招指纹的数据，并将生成候选交给正式
//! `jpcg_gear` 规则验证和评分；本库不承诺近似模型产生全局最优解。

#[path = "../../../examples/jpcg_mowen/src/runtime.rs"]
pub mod mowen_runtime;
#[path = "../../../examples/jpcg_mowen/src/skills.rs"]
pub mod skills;
#[path = "../../../examples/jpcg_mowen/src/talents.rs"]
pub mod talents;

pub mod batch;
pub mod benchmark;
pub mod data;
pub mod engine;
pub mod model;
pub mod rotation;
pub mod sampler;
pub mod train;

pub use batch::Mode;
pub use data::Dataset;
pub use engine::Engine;
pub use model::{GearModel, GearModelConfig};
pub use sampler::generate_candidates;
pub use train::{TrainOptions, load_model, train};
