//! 动态模块按进程持有，避免工作线程或 GPU 回调尚未退出时卸载。
#[cfg(feature = "embedded-engine")]
use serde::{Serialize, de::DeserializeOwned};

// cargo run 的单进程开发模式也走同一条 DTO 路由。打包构建禁用该特性。
#[cfg(feature = "embedded-engine")]
pub fn call<R: DeserializeOwned>(method: &str, input: &impl Serialize) -> Result<R, String> {
    jpcg_combo::runtime::install_json_handler(crate::runtime::call, crate::runtime::free);
    let input = serde_json::to_string(input).map_err(|e| e.to_string())?;
    let output = std::panic::catch_unwind(|| jpcg_engine::dispatch(method, &input))
        .map_err(|_| "计算引擎内部错误".to_string())??;
    serde_json::from_str(&output).map_err(|e| e.to_string())
}

#[cfg(not(feature = "embedded-engine"))]
pub use dynamic::call;
#[cfg(not(feature = "embedded-engine"))]
mod dynamic {
    use jpcg_api::{EngineCall, EngineFree};
    use libloading::Library;
    use serde::{Serialize, de::DeserializeOwned};
    use std::{
        ffi::{CStr, CString},
        sync::LazyLock,
    };

    struct Engine {
        _library: Library,
        call: EngineCall,
        free: EngineFree,
    }
    static ENGINE: LazyLock<Result<Engine, String>> = LazyLock::new(|| {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let dir = exe.parent().ok_or("无法确定程序目录")?;
        let name = libloading::library_filename("jpcg_engine");
        let path = dir.join(&name);
        #[cfg(test)]
        let path = std::path::PathBuf::from(
            std::env::var_os("JPCG_TEST_ENGINE").unwrap_or_else(|| path.into_os_string()),
        );
        Engine::load(&path).map_err(|e| format!("计算引擎加载失败（{}）：{e}", path.display()))
    });

    impl Engine {
        fn load(path: &std::path::Path) -> Result<Self, String> {
            // SAFETY: 只加载随程序分发的模块。先检查固定入口，再绑定对应版本的函数表。
            unsafe {
                let library = Library::new(path).map_err(|e| e.to_string())?;
                let version = library
                    .get::<unsafe extern "C" fn() -> u32>(b"jpcg_engine_abi_version\0")
                    .map_err(|e| e.to_string())?();
                if version != jpcg_api::ENGINE_ABI {
                    return Err(format!("不支持的计算引擎 ABI {version}"));
                }
                let set_mechanism = library
                    .get::<jpcg_api::EngineSetMechanism>(b"jpcg_engine_set_mechanism\0")
                    .map_err(|e| e.to_string())?;
                set_mechanism(crate::runtime::call, crate::runtime::free);
                Ok(Self {
                    call: *library
                        .get(b"jpcg_engine_call\0")
                        .map_err(|e| e.to_string())?,
                    free: *library
                        .get(b"jpcg_engine_free\0")
                        .map_err(|e| e.to_string())?,
                    _library: library,
                })
            }
        }
    }

    pub fn call<R: DeserializeOwned>(method: &str, input: &impl Serialize) -> Result<R, String> {
        let engine = ENGINE.as_ref().map_err(Clone::clone)?;
        let method = CString::new(method).map_err(|e| e.to_string())?;
        let input = CString::new(serde_json::to_vec(input).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
        // SAFETY: 入参在调用期间保持有效；返回串先复制，再交由同一模块释放一次。
        let response = unsafe {
            let ptr = (engine.call)(method.as_ptr(), input.as_ptr());
            if ptr.is_null() {
                return Err("计算引擎内部错误".into());
            }
            let bytes = CStr::from_ptr(ptr).to_bytes().to_owned();
            (engine.free)(ptr);
            bytes
        };
        match response.split_first() {
            Some((b'0', body)) => {
                serde_json::from_slice(body).map_err(|e| format!("计算引擎响应错误：{e}"))
            }
            Some((b'1', body)) => Err(String::from_utf8_lossy(body).into_owned()),
            _ => Err("计算引擎响应格式错误".into()),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[cfg_attr(not(feature = "embedded-engine"), ignore = "make test-engine")]
    fn module_roundtrip() -> Result<(), String> {
        let input = serde_json::json!({});
        assert!(call::<serde_json::Value>("bad-method", &input).is_err());
        let _: jpcg_api::PanelStatsDTO = call(
            "panel",
            &crate::engine::calculate_request(&Default::default()),
        )?;
        Ok(())
    }

    #[test]
    #[ignore = "make test-engine 使用真实目录和构建出的动态库"]
    fn mowen_timeline_and_search() -> Result<(), String> {
        use crate::engine::*;
        let mut session = Session::default();
        session.restore_value_set(None);
        session.config.hostile.target_hp = 100_000;
        session.config.xinfa_config = jpcg_core::host::skill::load_skill_data(MOWEN.into())?.xinfa;
        let loadout = prepare_loadout(MOWEN, None)?;
        session.config.player = compose(&loadout)?.player;
        let config = &session.config;
        let data = bundle(MOWEN.into())?;
        assert_eq!(data.combat.skill_combat.len(), 32);
        let actions = [(14065, 14311), (14066, 14312), (14068, 14100)].map(|(skill_id, sub_id)| {
            jpcg_api::TimelineActionDTO::Cast {
                skill_id,
                sub_id,
                skill_name: None,
                overrides: None,
            }
        });
        let (skills, timeline) = calculate(config, &data, &actions, &[], &[])?;
        assert!(!skills.is_empty());
        assert_eq!(timeline.skipped_actions, 0);
        assert!(timeline.total_damage > 0.);
        let gong = [jpcg_api::TimelineActionDTO::Cast {
            skill_id: 14064,
            sub_id: 14474,
            skill_name: None,
            overrides: None,
        }];
        assert!(calculate(config, &data, &gong, &[], &["jingzhi".into()]).is_err());
        let (_, procs) = calculate(
            config,
            &data,
            &gong,
            &[],
            &["ruyue".into(), "jingzhi".into()],
        )?;
        assert_eq!(procs.events.iter().filter(|e|matches!(&e.kind,jpcg_api::TimelineEventKindDTO::AdditionalHit{skill_name,damage} if skill_name=="净植" && *damage>0)).count(),9);
        let req = timeline_request(config, &data, &actions, &[], &[], 0);
        // 动态模式只给动态库注册 callback；本进程内的参考计算也要显式安装同一宿主。
        jpcg_combo::runtime::install_json_handler(crate::runtime::call, crate::runtime::free);
        let reference = jpcg_combo::timeline_host::calculate_timeline(req.clone())?;
        assert!((reference.total_damage - timeline.total_damage).abs() < 1e-6);
        let search = jpcg_gear::OptimizeRequest {
            constraints: jpcg_gear::Constraints {
                locked: loadout.choices.clone(),
                ..Default::default()
            },
            loadout,
            config: calculate_request(config),
            objective: jpcg_gear::Objective::Timeline {
                request: req,
                metric: jpcg_gear::TimelineMetric::TotalDamage,
            },
            max_combinations: 1,
            compute: None,
        };
        let cancelled = std::sync::Arc::new(jpcg_gear::OptimizeProgress::new());
        cancelled.cancel();
        let stopped = optimize(search.clone(), cancelled)?;
        assert!(!stopped.complete && stopped.stop_reason == "cancelled");

        // 装备锁不锁定附魔和五彩石，按目录独立核对搜索总量。
        let catalog = catalog(MOWEN)?;
        let expected = jpcg_gear::Slot::ALL.into_iter().fold(
            catalog.wucai.len().max(1) as u64,
            |count, slot| {
                count
                    * catalog
                        .enchants
                        .iter()
                        .filter(|e| e.slot == slot)
                        .count()
                        .max(1) as u64
            },
        );
        let progress = std::sync::Arc::new(jpcg_gear::OptimizeProgress::new());
        let result = optimize(search, progress.clone())?;
        assert!(result.complete && result.stop_reason == "exhausted");
        assert_eq!(result.progress.visited, expected);
        assert_eq!(result.progress.combinations, expected);
        assert_eq!(
            progress.visited.load(std::sync::atomic::Ordering::Relaxed),
            expected
        );
        Ok(())
    }
}
