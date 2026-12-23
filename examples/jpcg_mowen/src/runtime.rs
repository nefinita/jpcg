//! 莫问机制宿主：应用层实现 combo 的通用运行时契约。

use crate::talents::Talents;
use jpcg_combo::runtime::MechanismRuntime;
use serde::{Serialize, de::DeserializeOwned};
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char};

thread_local! {
    static CURRENT: RefCell<Option<Talents>> = const { RefCell::new(None) };
}

fn decode<T: DeserializeOwned>(value: &str) -> Result<T, String> {
    serde_json::from_str(value).map_err(|e| e.to_string())
}

fn with<R: Serialize>(f: impl FnOnce(&mut Talents) -> Result<R, String>) -> Result<String, String> {
    CURRENT.with(|current| {
        let mut current = current.borrow_mut();
        let runtime = current
            .as_mut()
            .ok_or_else(|| "机制运行时必须先通过 new 初始化".to_string())?;
        let value = f(runtime)?;
        serde_json::to_string(&value).map_err(|e| e.to_string())
    })
}

fn dispatch(method: &str, input: &str) -> Result<String, String> {
    if method == "new" {
        let ids: Vec<String> = decode(input)?;
        CURRENT.with(|current| {
            *current.borrow_mut() = Some(Talents::new(ids.iter().map(String::as_str)));
        });
        return serde_json::to_string(&()).map_err(|e| e.to_string());
    }
    match method {
        "costs" => with(|r| Ok(r.costs(decode(input)?))),
        "restriction" => with(|r| {
            let (id, points, buffs): (u32, u8, Vec<String>) = decode(input)?;
            Ok(MechanismRuntime::restriction(r, id, points, buffs))
        }),
        "cross_form" => with(|r| {
            let (id, form): (u32, String) = decode(input)?;
            Ok(MechanismRuntime::cross_form(r, id, &form))
        }),
        "hit_bonus" => with(|r| {
            let (id, time): (u32, f32) = decode(input)?;
            Ok(r.hit_bonus(id, time))
        }),
        "switch_form" => with(|r| Ok(MechanismRuntime::switch_form(r, decode(input)?))),
        "ignore_defense_pct" => with(|r| Ok(MechanismRuntime::ignore_defense_pct(r))),
        "damage_pct" => with(|r| {
            let (form, time): (String, f32) = decode(input)?;
            Ok(r.damage_pct(&form, time))
        }),
        "uncapped_haste" => with(|r| Ok(r.uncapped_haste(decode(input)?))),
        "crit_damage_pct" => with(|r| Ok(r.crit_damage_pct(decode(input)?))),
        "gcd_reduction_frames" => with(|r| {
            let (id, start): (u32, f32) = decode(input)?;
            Ok(r.gcd_reduction_frames(id, start))
        }),
        "adjustment" => with(|r| {
            let (id, points): (u32, u8) = decode(input)?;
            Ok(r.adjustment(id, points))
        }),
        "channel_multiplier" => with(|r| {
            let (id, index): (u32, u32) = decode(input)?;
            Ok(r.channel_multiplier(id, index))
        }),
        "direct_hit_times" => with(|r| {
            let (id, start, hit, hits): (u32, f32, f32, u32) = decode(input)?;
            Ok(r.direct_hit_times(id, start, hit, hits))
        }),
        "on_direct_hit" => with(|r| Ok(MechanismRuntime::on_direct_hit(r, decode(input)?))),
        "needs_hit_order" => with(|r| Ok(r.needs_hit_order())),
        "pulse" => with(|r| {
            let (time, inside): (f32, Option<bool>) = decode(input)?;
            Ok(MechanismRuntime::pulse(r, time, inside))
        }),
        "effects" => with(|r| Ok(MechanismRuntime::effects(r, decode(input)?))),
        _ => Err(format!("未知机制方法 {method}")),
    }
}

/// # Safety
/// 入参为调用期间有效的 NUL 结尾 UTF-8；返回串由 `free` 释放。
pub unsafe extern "C" fn call(method: *const c_char, input: *const c_char) -> *mut c_char {
    std::panic::catch_unwind(|| {
        if method.is_null() || input.is_null() {
            return std::ptr::null_mut();
        }
        // SAFETY: 调用契约保证指针有效。
        let (method, input) = unsafe { (CStr::from_ptr(method), CStr::from_ptr(input)) };
        let (Ok(method), Ok(input)) = (method.to_str(), input.to_str()) else {
            return std::ptr::null_mut();
        };
        dispatch(method, input)
            .ok()
            .and_then(|json| CString::new(json).ok())
            .map_or(std::ptr::null_mut(), CString::into_raw)
    })
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// 只接受本模块 `call` 返回且尚未释放的指针或空指针。
pub unsafe extern "C" fn free(value: *mut c_char) {
    if !value.is_null() {
        // SAFETY: 调用方归还本模块分配的唯一所有权。
        drop(unsafe { CString::from_raw(value) });
    }
}
