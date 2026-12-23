//! 时间轴机制的通用宿主接口。
//!
//! combo 只依赖这里的类型和调用契约，不识别门派。纯 Rust 调用方可以安装
//! 本进程实现；动态引擎通过宿主提供的 JSON callback 调用同一契约。

use serde::{Deserialize, Serialize};
use std::sync::RwLock;

pub type SkillKey = (u32, u32);

#[derive(Debug, Default, Clone, Copy, Serialize, Deserialize)]
pub struct Adjustment {
    pub lock_secs: f32,
    pub cast_time: Option<f32>,
    pub cooldown: Option<f32>,
    pub charges: Option<u8>,
    pub recharge: Option<f32>,
    pub cd_haste: Option<bool>,
    pub channel_ticks: Option<u8>,
    pub qifeng_cost: Option<u8>,
    pub qifeng_gain: Option<u8>,
}

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct Strike {
    pub time: f32,
    pub name: String,
    pub ratio: Option<f32>,
    pub refund: Option<(SkillKey, f32)>,
    /// 无法复用请求中现有技能时，由上层提供完整基础伤害定义。
    pub base: Option<(u32, u32, f32)>,
    /// 复用请求中哪个技能的伤害定义；缺省按 `name` 查找。
    pub source: Option<String>,
}

impl Strike {
    pub fn base(&self) -> Option<(u32, u32, f32)> {
        self.base
    }

    pub fn source(&self) -> &str {
        self.source.as_deref().unwrap_or(&self.name)
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Effects {
    pub strikes: Vec<Strike>,
    pub pulses: Vec<f32>,
    pub buffs: Vec<(String, u8)>,
    pub refunds: Vec<(SkillKey, f32)>,
    pub restore_charge: bool,
    pub delayed: Option<Strike>,
    pub resets: Vec<SkillKey>,
    pub dots: Vec<SkillKey>,
    pub refresh_dots: Vec<SkillKey>,
}

/// 门派／场景机制的运行时契约。默认实现无效果，适用于无额外机制的请求。
pub trait MechanismRuntime {
    fn costs(&self, _id: u32) -> Vec<SkillKey> {
        Vec::new()
    }
    fn restriction(&self, _id: u32, _points: u8, _buffs: Vec<String>) -> Option<String> {
        None
    }
    fn cross_form(&self, _id: u32, _form: &str) -> bool {
        false
    }
    fn hit_bonus(&self, _id: u32, _time: f32) -> u32 {
        0
    }
    fn switch_form(&self, _id: u32) -> Option<String> {
        None
    }
    fn ignore_defense_pct(&self) -> f32 {
        0.0
    }
    fn damage_pct(&self, _form: &str, _time: f32) -> f32 {
        0.0
    }
    fn uncapped_haste(&self, _time: f32) -> f32 {
        0.0
    }
    fn crit_damage_pct(&self, _points: u8) -> f32 {
        0.0
    }
    fn gcd_reduction_frames(&self, _id: u32, _start: f32) -> u32 {
        0
    }
    fn adjustment(&self, _id: u32, _points: u8) -> Adjustment {
        Adjustment::default()
    }
    fn channel_multiplier(&self, _id: u32, _index: u32) -> f32 {
        1.0
    }
    fn direct_hit_times(&self, _id: u32, _start: f32, _hit: f32, _hits: u32) -> Vec<f32> {
        Vec::new()
    }
    fn on_direct_hit(&mut self, _time: f32) -> Option<(Strike, String, u8)> {
        None
    }
    fn needs_hit_order(&self) -> bool {
        false
    }
    fn pulse(&mut self, _time: f32, _inside: Option<bool>) -> Vec<Strike> {
        Vec::new()
    }
    #[allow(clippy::too_many_arguments)]
    fn effects(&mut self, _request: EffectRequest) -> Effects {
        Effects::default()
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EffectRequest {
    pub id: u32,
    pub skill_name: String,
    pub instrument: String,
    pub start: f32,
    pub hit: f32,
    pub hits: u32,
    pub inside: Option<bool>,
    pub points: u8,
    pub spent: u8,
    pub curves_ready: bool,
    pub target_max_hp: u32,
}

#[derive(Default)]
struct NoopRuntime;
impl MechanismRuntime for NoopRuntime {}

pub type JsonCall = jpcg_api::MechanismCall;
pub type JsonFree = jpcg_api::MechanismFree;

type Handler = (JsonCall, JsonFree);
static HANDLER: RwLock<Option<Handler>> = RwLock::new(None);
thread_local! {
    static ERROR: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub fn clear_error() {
    ERROR.with(|error| *error.borrow_mut() = None);
}

pub fn take_error() -> Option<String> {
    ERROR.with(|error| error.borrow_mut().take())
}

fn record_error(message: String) {
    ERROR.with(|error| *error.borrow_mut() = Some(message));
}

/// 安装当前进程／动态库的通用机制 callback；同时只能有一个宿主实现。
pub fn install_json_handler(call: JsonCall, free: JsonFree) {
    if let Ok(mut handler) = HANDLER.write() {
        *handler = Some((call, free));
    }
}

pub fn create(ids: &[String]) -> Box<dyn MechanismRuntime> {
    let handler = HANDLER.read().ok().and_then(|handler| *handler);
    match handler {
        Some((call, free)) => Box::new(CallbackRuntime::new(call, free, ids)),
        None => {
            if !ids.is_empty() {
                record_error("请求包含被动机制，但应用未安装机制宿主".into());
            }
            Box::<NoopRuntime>::default()
        }
    }
}

struct CallbackRuntime {
    call: JsonCall,
    free: JsonFree,
}

impl CallbackRuntime {
    fn new(call: JsonCall, free: JsonFree, ids: &[String]) -> Self {
        let this = Self { call, free };
        this.invoke::<_, serde_json::Value>("new", ids);
        this
    }

    fn invoke<I: Serialize + ?Sized, O: for<'de> Deserialize<'de> + Default>(
        &self,
        method: &str,
        input: &I,
    ) -> O {
        let input = match serde_json::to_vec(input)
            .map_err(|error| error.to_string())
            .and_then(|json| std::ffi::CString::new(json).map_err(|error| error.to_string()))
        {
            Ok(input) => input,
            Err(error) => {
                record_error(format!("机制请求编码失败：{method}: {error}"));
                return O::default();
            }
        };
        let method_name = match std::ffi::CString::new(method) {
            Ok(method) => method,
            Err(error) => {
                record_error(format!("机制方法名无效：{error}"));
                return O::default();
            }
        };
        // SAFETY: 字符串在本次调用期间有效，宿主返回的字符串由配套 free 释放。
        let response = unsafe { (self.call)(method_name.as_ptr(), input.as_ptr()) };
        if response.is_null() {
            record_error(format!("机制宿主未返回响应：{method}"));
            return O::default();
        }
        // SAFETY: callback 契约保证返回 NUL 结尾 UTF-8；复制后立即归还宿主。
        let bytes = unsafe { std::ffi::CStr::from_ptr(response) }
            .to_bytes()
            .to_vec();
        // SAFETY: response 由同一宿主分配，且只释放一次。
        unsafe { (self.free)(response) };
        serde_json::from_slice(&bytes).unwrap_or_else(|error| {
            record_error(format!(
                "机制宿主响应无效：{method}: {error}; {}",
                String::from_utf8_lossy(&bytes)
            ));
            O::default()
        })
    }
}

impl MechanismRuntime for CallbackRuntime {
    fn costs(&self, id: u32) -> Vec<SkillKey> {
        self.invoke("costs", &id)
    }
    fn restriction(&self, id: u32, points: u8, buffs: Vec<String>) -> Option<String> {
        self.invoke("restriction", &(id, points, buffs))
    }
    fn cross_form(&self, id: u32, form: &str) -> bool {
        self.invoke("cross_form", &(id, form))
    }
    fn hit_bonus(&self, id: u32, time: f32) -> u32 {
        self.invoke("hit_bonus", &(id, time))
    }
    fn switch_form(&self, id: u32) -> Option<String> {
        self.invoke("switch_form", &id)
    }
    fn ignore_defense_pct(&self) -> f32 {
        self.invoke("ignore_defense_pct", &())
    }
    fn damage_pct(&self, form: &str, time: f32) -> f32 {
        self.invoke("damage_pct", &(form, time))
    }
    fn uncapped_haste(&self, time: f32) -> f32 {
        self.invoke("uncapped_haste", &time)
    }
    fn crit_damage_pct(&self, points: u8) -> f32 {
        self.invoke("crit_damage_pct", &points)
    }
    fn gcd_reduction_frames(&self, id: u32, start: f32) -> u32 {
        self.invoke("gcd_reduction_frames", &(id, start))
    }
    fn adjustment(&self, id: u32, points: u8) -> Adjustment {
        self.invoke("adjustment", &(id, points))
    }
    fn channel_multiplier(&self, id: u32, index: u32) -> f32 {
        self.invoke("channel_multiplier", &(id, index))
    }
    fn direct_hit_times(&self, id: u32, start: f32, hit: f32, hits: u32) -> Vec<f32> {
        self.invoke("direct_hit_times", &(id, start, hit, hits))
    }
    fn on_direct_hit(&mut self, time: f32) -> Option<(Strike, String, u8)> {
        self.invoke("on_direct_hit", &time)
    }
    fn needs_hit_order(&self) -> bool {
        self.invoke("needs_hit_order", &())
    }
    fn pulse(&mut self, time: f32, inside: Option<bool>) -> Vec<Strike> {
        self.invoke("pulse", &(time, inside))
    }
    fn effects(&mut self, request: EffectRequest) -> Effects {
        self.invoke("effects", &request)
    }
}
