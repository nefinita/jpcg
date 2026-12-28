// ============================================================================
// ffi — 跨语言 C ABI 接口（句柄 + JSON）
// 供外部程序（Python 等）与动态模式 Tauri 壳（dlopen libjpcg_core.dylib）调用。
// 协议约定：
//   - 所有输入输出均为 UTF-8 JSON 字符串（经 CString 传递，调用方释放）
//   - jpcg_handle_create: 用 JSON 配置创建会话句柄
//   - jpcg_handle_free:   释放句柄
//   - jpcg_call:          调用 host 业务函数（method = "calculate" / "combo" / ...）
//   - abi_version:        返回协议版本号，用于版本协商
//   - 实现通过 catch_unwind 防护，panic 不跨 FFI 边界
// ============================================================================

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int};

/// 当前 FFI 协议版本
pub const ABI_VERSION: u32 = 1;

// ============================================================================
// 宿主事件回调表（动态模式）
// Tauri 壳等附加组件通过 jpcg_set_host_events 注册 C 回调，
// core 在 update 编排（perform_update / perform_app_update）中调用。
// 静态模式下无需注册（Tauri 壳直接以 Rust trait 注入）。
// 表类型定义在 jpcg_api（跨端 C ABI 契约单源）。
// ============================================================================

pub use jpcg_api::HostEventsTable;

static HOST_EVENTS: std::sync::Mutex<Option<HostEventsTable>> = std::sync::Mutex::new(None);

/// 读取当前回调表（无则返回空表）
fn host_events_table() -> HostEventsTable {
    HOST_EVENTS
        .lock()
        .ok()
        .and_then(|g| *g)
        .unwrap_or(HostEventsTable {
            on_progress: None,
            request_exit: None,
            updater_path: None,
        })
}

/// 注册宿主事件回调表（动态模式专用；静态模式无需调用）
///
/// # Safety
/// - `table` 必须指向有效且存活期内不变的 HostEventsTable
/// - 传入 null 视为清除回调
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_set_host_events(table: *const HostEventsTable) -> c_int {
    if table.is_null() {
        if let Ok(mut guard) = HOST_EVENTS.lock() {
            *guard = None;
        }
        return 0;
    }
    let t = unsafe { *table };
    match HOST_EVENTS.lock() {
        Ok(mut guard) => {
            *guard = Some(t);
            0
        }
        Err(_) => -1,
    }
}

/// 基于回调表的 HostEvents 实现（供 update 编排在动态模式使用）
pub(crate) struct FfiHostEvents;

impl crate::host::update::HostEvents for FfiHostEvents {
    fn on_progress(&self, event: &jpcg_update::UpdateProgressEvent) {
        let table = host_events_table();
        if let Some(cb) = table.on_progress
            && let Ok(json) = serde_json::to_string(event)
            && let Ok(c) = CString::new(json)
        {
            unsafe {
                cb(c.as_ptr());
            }
        }
    }

    fn request_exit(&self) {
        let table = host_events_table();
        if let Some(cb) = table.request_exit {
            unsafe {
                cb();
            }
        }
    }

    fn updater_path(&self) -> Option<std::path::PathBuf> {
        let table = host_events_table();
        if let Some(cb) = table.updater_path {
            let ptr = unsafe { cb() };
            if ptr.is_null() {
                return None;
            }
            let s = unsafe { CStr::from_ptr(ptr) }.to_str().ok()?;
            Some(std::path::PathBuf::from(s))
        } else {
            None
        }
    }
}

// ============================================================================
// 句柄与 JSON 协议
// ============================================================================

static LAST_ERROR: std::sync::Mutex<Option<CString>> = std::sync::Mutex::new(None);

/// 会话句柄
pub struct JpcgHandle {
    /// 建句柄时传入的会话配置 JSON（兼容原始语义；业务输入在 jpcg_call 的 request 里）
    _session_config: String,
}

/// 构造 C 字符串（调用方需 jpcg_free_string 释放）
fn cstring_out(s: &str) -> *mut c_char {
    match CString::new(s) {
        Ok(c) => c.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

fn set_last_error(e: &str) {
    if let Ok(mut guard) = LAST_ERROR.lock() {
        *guard = CString::new(e).ok();
    }
}

unsafe fn cstr_to_string(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .ok()
        .map(|s| s.to_string())
}

/// 业务方法分发：method + request_json → response_json
fn dispatch(method: &str, request: &str) -> Result<String, String> {
    match method {
        "player_attribute_capabilities" => {
            Ok(crate::host::calc::player_attribute_capabilities().to_string())
        }
        "panel_stats" => {
            let req: jpcg_api::CalculateRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {e}"))?;
            serde_json::to_string(&crate::host::calc::panel_stats(req))
                .map_err(|e| format!("响应序列化失败: {e}"))
        }
        "calculate" => {
            let req: jpcg_api::CalculateRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::calc::calculate(req)?;
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "compute_derivatives" => {
            let req: jpcg_api::CalculateRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::calc::compute_derivatives(req)?;
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "save_config" => {
            #[derive(serde::Deserialize)]
            struct SaveConfigReq {
                player: jpcg_api::PlayerConfigDTO,
                hostile: jpcg_api::HostileConfigDTO,
                xinfa: jpcg_api::XinfaConfigDTO,
                #[serde(default)]
                buff: jpcg_api::BuffConfigDTO,
                #[serde(default)]
                coefficient: jpcg_api::CoefficientConfigDTO,
                #[serde(default)]
                value_set: Option<String>,
            }
            let req: SaveConfigReq =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            crate::host::config::save_config(
                req.player,
                req.hostile,
                req.xinfa,
                req.buff,
                req.coefficient,
                req.value_set,
            )?;
            serde_json::to_string(&serde_json::Value::Null)
                .map_err(|e| format!("响应序列化失败: {}", e))
        }
        "load_config" => {
            #[derive(Default, serde::Deserialize)]
            #[serde(default)]
            struct LoadConfigReq {
                profession: Option<String>,
            }
            let req: LoadConfigReq =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = match req.profession {
                Some(profession) => crate::host::config::load_config_for(&profession),
                None => crate::host::config::load_config(),
            };
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "list_professions" => {
            let out = crate::host::config::list_professions();
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "list_value_sets" => {
            let out = crate::host::values::list_value_sets();
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "resolve_value_set" => {
            #[derive(serde::Deserialize)]
            struct ResolveValueSetRequest {
                #[serde(default)]
                value_set: Option<String>,
            }
            let req: ResolveValueSetRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::values::resolve_value_set(req.value_set.as_deref());
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "load_skill_data" => {
            #[derive(serde::Deserialize)]
            struct ProfessionRequest {
                profession: String,
            }
            let req: ProfessionRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::skill::load_skill_data(req.profession)?;
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "save_skill_data" => {
            #[derive(serde::Deserialize)]
            struct SkillDataRequest {
                profession: String,
                data: jpcg_api::SkillEditorDataDTO,
            }
            let req: SkillDataRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            crate::host::skill::save_skill_data(req.profession, req.data)?;
            serde_json::to_string(&()).map_err(|e| format!("响应序列化失败: {}", e))
        }
        "load_skill_pool" => {
            #[derive(serde::Deserialize)]
            struct ProfessionRequest {
                profession: String,
            }
            let req: ProfessionRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::skill::load_skill_pool(req.profession);
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        #[cfg(feature = "net")]
        "update_check" => {
            #[derive(serde::Deserialize)]
            struct UpdateCheckRequest {
                beta: Option<bool>,
                force: Option<bool>,
                current_version: Option<String>,
            }
            let req: UpdateCheckRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::update::check_update(
                req.beta.unwrap_or(false),
                req.force.unwrap_or(false),
                req.current_version.as_deref(),
            )?;
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        #[cfg(feature = "net")]
        "update_perform" => {
            #[derive(serde::Deserialize)]
            struct UpdatePerformRequest {
                beta: Option<bool>,
                has_data_update: Option<bool>,
                latest_data_version: Option<String>,
                data_files_to_update: Option<Vec<String>>,
            }
            let req: UpdatePerformRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::update::perform_update(
                &FfiHostEvents,
                req.beta.unwrap_or(false),
                req.has_data_update.unwrap_or(false),
                req.latest_data_version,
                req.data_files_to_update.unwrap_or_default(),
            )?;
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        #[cfg(feature = "net")]
        "update_app" => {
            #[derive(serde::Deserialize)]
            struct UpdateAppRequest {
                beta: Option<bool>,
                current_version: Option<String>,
            }
            let req: UpdateAppRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::update::perform_app_update(
                &FfiHostEvents,
                req.beta.unwrap_or(false),
                req.current_version.as_deref(),
            )?;
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        #[cfg(feature = "net")]
        "update_modules" => {
            #[derive(serde::Deserialize)]
            struct UpdateModulesRequest {
                beta: Option<bool>,
                modules_version: Option<String>,
                modules_files_to_update: Vec<jpcg_update::modules::ModulesFileEntry>,
            }
            let req: UpdateModulesRequest =
                serde_json::from_str(request).map_err(|e| format!("请求解析失败: {}", e))?;
            let out = crate::host::update::perform_modules_update(
                &FfiHostEvents,
                req.beta.unwrap_or(false),
                req.modules_version,
                req.modules_files_to_update,
            )?;
            serde_json::to_string(&out).map_err(|e| format!("响应序列化失败: {}", e))
        }
        _ => Err(format!("未知方法: {}", method)),
    }
}

/// 调用业务方法（协议核心入口）
///
/// # Safety
/// - `handle` 必须来自 jpcg_handle_create 且未被释放
/// - `method` / `request` 必须为 null 结尾的 UTF-8 字符串
/// - 返回的 CString 必须由调用方通过 jpcg_free_string 释放
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_call(
    handle: *mut JpcgHandle,
    method: *const c_char,
    request: *const c_char,
) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        if handle.is_null() {
            return Err(String::from("句柄为空"));
        }
        let _h = unsafe { &*handle };
        let method_s = unsafe { cstr_to_string(method) }.unwrap_or_default();
        let request_s = unsafe { cstr_to_string(request) }.unwrap_or_default();
        dispatch(&method_s, &request_s)
    });
    match result {
        Ok(Ok(resp)) => cstring_out(&resp),
        Ok(Err(e)) => {
            set_last_error(&e);
            std::ptr::null_mut()
        }
        Err(_) => {
            set_last_error("内部 panic（已通过 catch_unwind 拦截）");
            std::ptr::null_mut()
        }
    }
}

/// 创建会话句柄（session_config 当前仅存储，业务输入在调用时传入）
///
/// # Safety
/// - `session_config` 必须为 null 结尾的 UTF-8 字符串
/// - 返回的句柄必须由 jpcg_handle_free 释放
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_handle_create(session_config: *const c_char) -> *mut JpcgHandle {
    let config = unsafe { cstr_to_string(session_config) }.unwrap_or_default();
    Box::into_raw(Box::new(JpcgHandle {
        _session_config: config,
    }))
}

/// 释放会话句柄（null 安全）
///
/// # Safety
/// - `handle` 必须来自 jpcg_handle_create 或为 null
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_handle_free(handle: *mut JpcgHandle) {
    if !handle.is_null() {
        unsafe {
            drop(Box::from_raw(handle));
        }
    }
}

/// 释放 core 返回的字符串（null 安全）
///
/// # Safety
/// - `s` 必须为 jpcg_call 返回的指针或为 null
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_free_string(s: *mut c_char) {
    if !s.is_null() {
        unsafe {
            drop(CString::from_raw(s));
        }
    }
}

/// 读取上次错误信息（jpcg_call 返回 null 后调用），返回字符串需 jpcg_free_string 释放
///
/// # Safety
/// - 返回指针需由 jpcg_free_string 释放（可为 null）
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_last_error() -> *mut c_char {
    let s = match LAST_ERROR.lock() {
        Ok(guard) => guard.clone(),
        Err(_) => None,
    };
    match s {
        Some(c) => c.into_raw(),
        None => std::ptr::null_mut(),
    }
}

/// 返回 FFI 协议版本号（版本协商用）
#[unsafe(no_mangle)]
pub extern "C" fn jpcg_abi_version() -> u32 {
    ABI_VERSION
}

/// 返回本 core 模块库版本号（如 "2.1.0"），返回字符串需 jpcg_free_string 释放
/// 供宿主 UI 展示各 dll 版本。
///
/// # Safety
/// - 返回指针需由 jpcg_free_string 释放
#[unsafe(no_mangle)]
pub unsafe extern "C" fn jpcg_core_version() -> *mut c_char {
    cstring_out(crate::CORE_VERSION)
}

// ============================================================================
// FFI 协议冒烟测试（无需数据文件）
// 数值一致性由 engine 层金标准锁定；此处验证句柄生命周期、JSON 往返、
// 错误路径与版本协商。
// ============================================================================

#[cfg(test)]
mod ffi_tests {
    use super::*;
    use serde_json::Value;
    use std::sync::Mutex;

    /// FFI 错误经全局 last_error 传递；测试并行执行会相互覆盖 → 串行化
    static FFI_LOCK: Mutex<()> = Mutex::new(());

    fn ffi_guard() -> std::sync::MutexGuard<'static, ()> {
        FFI_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    unsafe fn call_owned(method: &str, req: &str) -> Result<String, String> {
        let handle = unsafe { jpcg_handle_create(cstring("{}").as_ptr()) };
        assert!(!handle.is_null());
        let method_c = cstring(method);
        let req_c = cstring(req);
        let resp = unsafe { jpcg_call(handle, method_c.as_ptr(), req_c.as_ptr()) };
        unsafe { jpcg_handle_free(handle) };
        if resp.is_null() {
            let err_c = unsafe { jpcg_last_error() };
            let err = unsafe { cstr_to_string(err_c) }.unwrap_or_default();
            unsafe { jpcg_free_string(err_c) };
            return Err(err);
        }
        let out = unsafe { cstr_to_string(resp) }.unwrap_or_default();
        unsafe { jpcg_free_string(resp) };
        Ok(out)
    }

    fn cstring(s: &str) -> CString {
        CString::new(s).unwrap()
    }

    #[test]
    fn save_config_reports_write_failure_through_ffi() -> Result<(), Box<dyn std::error::Error>> {
        // 单独的进程和工作目录，避免干扰其它测试或已有的心法配置。
        const CHILD: &str = "JPCG_SAVE_CONFIG_TEST_CHILD";
        const COMPLETED: &str = "JPCG_SAVE_CONFIG_CHILD_ASSERTIONS_PASSED";
        if std::env::var_os(CHILD).is_none() {
            let exe = std::env::current_exe()?;
            let path = std::env::temp_dir().join(format!(
                "jpcg-save-config-{}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_nanos()
            ));
            std::fs::create_dir(&path)?;
            let output = std::process::Command::new(exe)
                .current_dir(&path)
                .env(CHILD, "1")
                .args([
                    "--exact",
                    "ffi::ffi_tests::save_config_reports_write_failure_through_ffi",
                    "--nocapture",
                ])
                .output();
            std::fs::remove_dir_all(path)?;
            let output = output?;
            let stdout = String::from_utf8_lossy(&output.stdout);
            let stderr = String::from_utf8_lossy(&output.stderr);
            // --exact 未匹配任何测试时也可能返回成功。
            assert!(
                output.status.success() && stdout.contains(COMPLETED),
                "{stdout}\n{stderr}"
            );
            return Ok(());
        }

        let _guard = ffi_guard();
        let req = serde_json::json!({
            "player": jpcg_api::PlayerConfigDTO::default(),
            "hostile": jpcg_api::HostileConfigDTO::default(),
            "xinfa": {"profession": "mowen"},
        })
        .to_string();
        let file = std::path::Path::new("mowen/saved_config.toml");
        std::fs::create_dir_all(file)?;
        let result = unsafe { call_owned("save_config", &req) };
        assert!(
            matches!(&result, Err(e) if e.contains("保存配置失败")),
            "{result:?}"
        );
        std::fs::remove_dir(file)?;
        assert_eq!(unsafe { call_owned("save_config", &req) }?, "null");
        assert!(file.is_file());
        assert!(!std::path::Path::new("saved_config.toml").exists());
        println!("{COMPLETED}");
        Ok(())
    }

    #[test]
    fn converted_attack_capability_is_available_through_ffi() {
        let _g = ffi_guard();
        let output = unsafe { call_owned("player_attribute_capabilities", "{}") }.unwrap();
        let output: Value = serde_json::from_str(&output).unwrap();
        assert_eq!(
            output["supported"],
            serde_json::json!(["converted_attack_v1"])
        );
    }

    #[test]
    fn abi_version_ok() {
        assert_eq!(super::jpcg_abi_version(), 1);
    }

    #[test]
    fn handle_lifecycle_ok() {
        let c = cstring("{}");
        let h = unsafe { jpcg_handle_create(c.as_ptr()) };
        assert!(!h.is_null());
        unsafe { jpcg_handle_free(h) };
        unsafe { jpcg_handle_free(std::ptr::null_mut()) };
    }

    #[test]
    fn list_professions_roundtrip() {
        let _g = ffi_guard();
        let out = unsafe { call_owned("list_professions", "{}") }.expect("调用失败");
        let v: Value = serde_json::from_str(&out).expect("响应应为合法 JSON");
        assert!(v.is_array());
    }

    #[test]
    fn unknown_method_sets_error() {
        let _g = ffi_guard();
        let err = unsafe { call_owned("no_such_method", "{}") }.expect_err("应返回错误");
        assert!(err.contains("未知方法"), "错误信息: {}", err);
    }

    #[test]
    fn invalid_request_json_sets_error() {
        let _g = ffi_guard();
        let err = unsafe { call_owned("calculate", "not json") }.expect_err("应返回错误");
        assert!(err.contains("解析失败"), "错误信息: {}", err);
    }

    #[test]
    fn save_config_roundtrip() {
        let _g = ffi_guard();
        // 验证保存方法可达；配置写入 CWD 下的心法独立目录。
        let req = r#"{
            "player": {"jcsx":"gengu","jichu_shuxing":18888,"jichu_gongji":4666,"huixin_dengji":33000,"huixin_xiaoguo":22000,"pofang_dengji":25000,"wuqi_shanghai":2800},
            "hostile": {"waigong_fangyu":21000,"neigong_fangyu":21000,"yujin_dengji":8500,"huajin_dengji":35000,"jianshang_bili":35,"target_hp":2000000},
            "xinfa": {"profession":"mowen","xinfa_name":"莫问","xinfa_nom":"根骨","atk_up":1.96,"pofang_up":2.0,"huixin_up":0.0}
        }"#;
        let out = unsafe { call_owned("save_config", req) }.expect("调用失败");
        assert_eq!(out, "null");
        let _ = std::fs::remove_file("mowen/saved_config.toml");
        let _ = std::fs::remove_dir("mowen");
    }

    #[test]
    fn save_config_persists_buff_coefficient_value_set() {
        let _g = ffi_guard();
        let req = r#"{
            "player": {"jcsx":"gengu","jichu_shuxing":18888,"jichu_gongji":4666,"huixin_dengji":33000,"huixin_xiaoguo":22000,"pofang_dengji":25000,"wuqi_shanghai":2800},
            "hostile": {"waigong_fangyu":21000,"neigong_fangyu":21000,"yujin_dengji":8500,"huajin_dengji":35000,"jianshang_bili":35,"target_hp":2000000},
            "xinfa": {"profession":"mowen","xinfa_name":"莫问","xinfa_nom":"根骨","atk_up":1.96,"pofang_up":2.0,"huixin_up":0.0},
            "buff": {"base_atk_pct":0.0,"huixin_pct":7.7,"huixiao_pct":0.0,"pofang_pct":0.0,"wushi_fangyu_pct":0.0,"shanghai_pct":0.0,"mode_is_point":false},
            "coefficient": {"pofang_xishu":225957.6,"huixin_xishu":12345.0,"huixiao_xishu":72844.2,"yujin_xishu":197703.0,"yuhui_xishu":55123.2,"huajin_xishu":30115.8,"fangyu_xishu":126007.2,"pvp_global_jianshang":0.9},
            "value_set": "live-130"
        }"#;
        let out = unsafe { call_owned("save_config", req) }.expect("调用失败");
        assert_eq!(out, "null");
        let after =
            std::fs::read_to_string("mowen/saved_config.toml").expect("读取心法独立配置失败");
        assert!(
            after.contains("value_set = \"live-130\""),
            "值集丢失: {}",
            after
        );
        assert!(after.contains("huixin_pct = 7.7"), "buff 丢失: {}", after);
        assert!(
            after.contains("huixin_xishu = 12345.0"),
            "系数丢失: {}",
            after
        );
        let _ = std::fs::remove_file("mowen/saved_config.toml");
        let _ = std::fs::remove_dir("mowen");
    }
}
