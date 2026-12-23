//! GPUI 计算入口。进程内仅传 UTF-8 JSON，任务和计算资源由同一个模块持有。
use serde::{Serialize, de::DeserializeOwned};
use std::ffi::{CStr, CString, c_char};

fn decode<T: DeserializeOwned>(s: &str) -> Result<T, String> {
    serde_json::from_str(s).map_err(|e| e.to_string())
}
fn encode<T: Serialize>(v: T) -> Result<String, String> {
    serde_json::to_string(&v).map_err(|e| e.to_string())
}
pub fn dispatch(method: &str, input: &str) -> Result<String, String> {
    use jpcg_combo::timeline_host;
    use jpcg_core::host::calc;
    match method {
        "calculate" => encode(calc::calculate(decode(input)?)?),
        "panel" => encode(calc::panel_stats(decode(input)?)),
        "derivatives" => encode(calc::compute_derivatives(decode(input)?)?),
        "timeline" => {
            let request = decode(input)?;
            encode(timeline_host::calculate_timeline(request)?)
        }
        "catalog"
        | "prepare_loadout"
        | "compose"
        | "import"
        | "export"
        | "compute_backends"
        | "optimize_joint_start"
        | "optimize_joint_poll"
        | "optimize_joint_cancel"
        | "optimize_joint_release" => encode(jpcg_gear::host::call(method, input)?),
        _ => Err(format!("未知计算引擎方法 {method}")),
    }
}

/// # Safety
/// callback 与 free 必须属于同一宿主，并在引擎使用期间保持有效。
#[unsafe(no_mangle)]
pub extern "C" fn jpcg_engine_set_mechanism(
    call: jpcg_api::MechanismCall,
    free: jpcg_api::MechanismFree,
) {
    jpcg_combo::runtime::install_json_handler(call, free);
}

#[unsafe(no_mangle)]
pub extern "C" fn jpcg_engine_abi_version() -> u32 {
    jpcg_api::ENGINE_ABI
}

/// # Safety
/// 两个参数都是在调用期间有效的 NUL 结尾字符串。返回值由本库 free 释放。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_engine_call(
    method: *const c_char,
    input: *const c_char,
) -> *mut c_char {
    std::panic::catch_unwind(|| {
        if method.is_null() || input.is_null() {
            return std::ptr::null_mut();
        }
        // SAFETY: 非空参数的有效性由调用契约保证。
        let (method, input) = unsafe { (CStr::from_ptr(method), CStr::from_ptr(input)) };
        let result = match (method.to_str(), input.to_str()) {
            (Ok(m), Ok(s)) => dispatch(m, s),
            _ => Err("请求编码无效".into()),
        };
        // 首字节为状态，成功时后面直接跟 DTO，避免再次转义大型排轴。
        let response = match result {
            Ok(json) => format!("0{json}"),
            Err(e) => format!("1{e}"),
        };
        CString::new(response).map_or(std::ptr::null_mut(), CString::into_raw)
    })
    .unwrap_or(std::ptr::null_mut())
}

/// # Safety
/// 只接受本模块 call 返回且尚未释放的指针或空指针。
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_engine_free(ptr: *mut c_char) {
    if !ptr.is_null() {
        // SAFETY: 调用方归还唯一所有权。
        drop(unsafe { CString::from_raw(ptr) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_input_returns_owned_error_or_null() {
        // SAFETY: 字符串常量在整个测试内有效，非空响应仅归还一次。
        unsafe {
            assert!(jpcg_engine_call(std::ptr::null(), c"{}".as_ptr()).is_null());
            jpcg_engine_free(std::ptr::null_mut());
            for method in [c"calculate", c"unknown"] {
                let ptr = jpcg_engine_call(method.as_ptr(), c"invalid".as_ptr());
                assert!(!ptr.is_null());
                let response = CStr::from_ptr(ptr).to_bytes().to_owned();
                jpcg_engine_free(ptr);
                assert_eq!(response.first(), Some(&b'1'));
            }
        }
    }
}
