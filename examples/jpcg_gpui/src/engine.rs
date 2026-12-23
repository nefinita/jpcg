use std::{collections::BTreeMap, fs, path::PathBuf, sync::Arc};

use jpcg_api::{
    CalculateRequest, CombatBundleDTO, ConfigDataDTO, DerivativesOutputDTO, SkillPoolItemDTO,
    SkillResultDTO, TimelineActionDTO, TimelineRequestDTO, TimelineResultDTO, ValueSetDTO,
};
use jpcg_gear::{Catalog, Composition, Loadout, OptimizeRequest, OptimizeResult};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

use crate::profile::AppProfile;

pub const FORUM_URL: &str = "https://forum.nefinita-ai.com";
pub const ISSUES_URL: &str = "https://github.com/nefinita/JPCG/issues/new";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    pub config: ConfigDataDTO,
    pub loadouts: BTreeMap<String, Loadout>,
    pub actions: Vec<TimelineActionDTO>,
    pub miji: Vec<String>,
    pub qixue: Vec<String>,
    // None 跟随系统，保留旧会话中 true/false 的固定外观。
    pub dark: Option<bool>,
    pub beta: bool,
    // 首个 GPUI 实验的兼容入口；新版本只写 actions。
    pub sequence: Vec<SkillPoolItemDTO>,
}

pub const DEFAULT_VALUE_SET: &str = "live-50";

impl Session {
    pub fn apply_player(&mut self, player: Option<&jpcg_api::PlayerConfigDTO>) -> bool {
        self.config.player = player.cloned().unwrap_or_default();
        player.is_some()
    }

    // 兼容旧配置；会话与三个计算入口始终保存具体 ID。
    pub fn restore_value_set(&mut self, previous: Option<String>) {
        match self.config.value_set.as_deref() {
            None | Some("") => {
                self.config.value_set = Some(previous.unwrap_or_else(|| DEFAULT_VALUE_SET.into()))
            }
            Some("default") => self.config.value_set = Some(DEFAULT_VALUE_SET.into()),
            _ => {}
        }
        // GPUI 不提供手填系数。旧配置里非零的历史系数会覆盖等级快照。
        let value = jpcg_core::host::values::resolve_value_set(self.config.value_set.as_deref());
        if let Some(coefficient) = value.coefficient {
            self.config.coefficient = coefficient;
        }
    }
}

impl Default for Session {
    fn default() -> Self {
        Self {
            config: ConfigDataDTO {
                value_set: Some(DEFAULT_VALUE_SET.into()),
                ..Default::default()
            },
            loadouts: BTreeMap::new(),
            actions: Vec::new(),
            miji: Vec::new(),
            qixue: Vec::new(),
            dark: None,
            beta: false,
            sequence: Vec::new(),
        }
    }
}

pub struct Workspace {
    pub session: Session,
    pub bundle: CombatBundleDTO,
    pub value_sets: Vec<ValueSetDTO>,
    pub catalog: Option<Catalog>,
}

pub fn calculate_request(config: &ConfigDataDTO) -> CalculateRequest {
    CalculateRequest {
        player: config.player.clone(),
        hostile: config.hostile.clone(),
        xinfa_config: config.xinfa_config.clone(),
        buff: config.buff.clone(),
        coefficient: config.coefficient.clone(),
        value_set: config.value_set.clone(),
    }
}

pub fn gear_call<T: Serialize, R: DeserializeOwned>(method: &str, input: &T) -> Result<R, String> {
    crate::bridge::call(method, input)
}

pub fn bundle(profession: String) -> Result<CombatBundleDTO, String> {
    crate::bridge::call("bundle", &profession)
}

pub fn catalog(profession: &str) -> Result<Catalog, String> {
    gear_call("catalog", &serde_json::json!({ "profession": profession }))
}

pub fn prepare_loadout(profession: &str, loadout: Option<Loadout>) -> Result<Loadout, String> {
    gear_call(
        "prepare_loadout",
        &serde_json::json!({ "profession": profession, "loadout": loadout }),
    )
}

pub fn compose(loadout: &Loadout) -> Result<Composition, String> {
    gear_call("compose", loadout)
}

pub fn export_loadout(loadout: &Loadout) -> Result<String, String> {
    gear_call("export", loadout)
}

pub fn import_loadout(toml: &str) -> Result<Composition, String> {
    gear_call("import", &serde_json::json!({ "toml": toml }))
}

pub fn timeline_request(
    config: &ConfigDataDTO,
    bundle: &CombatBundleDTO,
    actions: &[TimelineActionDTO],
    miji: &[String],
    qixue: &[String],
    samples: u32,
) -> TimelineRequestDTO {
    TimelineRequestDTO {
        skills: bundle.skills.clone(),
        forms: bundle.combat.form.clone(),
        timed_buffs: bundle.combat.buff.clone(),
        actions: actions.to_vec(),
        window: 300.0,
        player: config.player.clone(),
        hostile: config.hostile.clone(),
        xinfa: config.xinfa_config.clone(),
        buff: config.buff.clone(),
        coeff: config.coefficient.clone(),
        value_set: config.value_set.clone(),
        qixue: qixue.to_vec(),
        miji: miji.to_vec(),
        initial_instrument: bundle
            .combat
            .form
            .iter()
            .find(|form| form.initial)
            .or(bundle.combat.form.first())
            .map(|form| form.id.clone()),
        initial_qifeng: bundle.combat.qifeng.first().cloned().unwrap_or_default(),
        combat: Some(bundle.combat.clone()),
        samples,
        seed: Some(12345),
    }
}

pub fn calculate(
    config: &ConfigDataDTO,
    bundle: &CombatBundleDTO,
    actions: &[TimelineActionDTO],
    miji: &[String],
    qixue: &[String],
) -> Result<(Vec<SkillResultDTO>, TimelineResultDTO), String> {
    let request = calculate_request(config);
    let skills = crate::bridge::call("calculate", &request)?;
    if actions.is_empty() {
        return Ok((skills, TimelineResultDTO::default()));
    }
    let timeline = crate::bridge::call(
        "timeline",
        &timeline_request(
            config,
            bundle,
            actions,
            miji,
            qixue,
            jpcg_combo::DEFAULT_SAMPLES,
        ),
    )?;
    Ok((skills, timeline))
}

pub fn derivatives(config: &ConfigDataDTO) -> Result<DerivativesOutputDTO, String> {
    crate::bridge::call("derivatives", &calculate_request(config))
}

// 宿主同一时刻只允许一个联合任务。退出与启动共用锁，避免退出时漏掉刚创建的句柄。
static ACTIVE_JOB: std::sync::Mutex<Option<u64>> = std::sync::Mutex::new(None);

pub fn release_search() {
    let mut active = ACTIVE_JOB.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(job_id) = active.take() {
        let _ = gear_call::<_, serde_json::Value>(
            "optimize_joint_release",
            &jpcg_gear::OptimizeJobId { job_id },
        );
    }
}

pub fn optimize(
    request: OptimizeRequest,
    progress: Arc<jpcg_gear::OptimizeProgress>,
) -> Result<OptimizeResult, String> {
    use std::sync::atomic::Ordering::Relaxed;
    struct Job {
        id: jpcg_gear::OptimizeJobId,
        collected: bool,
    }
    impl Drop for Job {
        fn drop(&mut self) {
            let mut active = ACTIVE_JOB.lock().unwrap_or_else(|e| e.into_inner());
            if *active == Some(self.id.job_id) {
                *active = None;
                if !self.collected {
                    let _ = gear_call::<_, serde_json::Value>("optimize_joint_release", &self.id);
                }
            }
        }
    }
    let mut job = {
        let mut active = ACTIVE_JOB.lock().unwrap_or_else(|e| e.into_inner());
        let id: jpcg_gear::OptimizeJobId = gear_call("optimize_joint_start", &request)?;
        *active = Some(id.job_id);
        Job {
            id,
            collected: false,
        }
    };
    let mut cancelled = false;
    loop {
        if progress.cancel.load(Relaxed) && !cancelled {
            let _: serde_json::Value = gear_call("optimize_joint_cancel", &job.id)?;
            cancelled = true;
        }
        let status: jpcg_gear::OptimizeJobStatus = gear_call("optimize_joint_poll", &job.id)?;
        progress.total.store(status.progress.combinations, Relaxed);
        progress.visited.store(status.progress.visited, Relaxed);
        progress.evaluated.store(status.progress.evaluated, Relaxed);
        if status.done {
            // 完成时 poll 已领取结果并释放任务。
            job.collected = true;
            progress.done.store(true, Relaxed);
            return status
                .result
                .ok_or_else(|| status.error.unwrap_or_else(|| "联合搜索缺少结果".into()));
        }
        std::thread::sleep(std::time::Duration::from_millis(80));
    }
}

pub fn import_config(text: String, profile: AppProfile) -> Result<(), String> {
    let value: toml::Value = toml::from_str(&text).map_err(|err| err.to_string())?;
    if let Some(profession) = value
        .get("xinfa")
        .and_then(|v| v.get("profession"))
        .and_then(toml::Value::as_str)
        && !profession.is_empty()
        && profession != profile.id
    {
        return Err(profile.import_error());
    }
    jpcg_combo::host::import_config(text)
}

pub fn load_workspace(profile: AppProfile) -> Result<Workspace, String> {
    let loaded_session = load_session(profile)?;
    let fresh_session = loaded_session.is_none();
    let mut session = loaded_session.unwrap_or_else(|| match profile.manual_player {
        Some(manual) => {
            let mut session = Session::default();
            session.config.player = manual.to_player();
            session
        }
        None => Session {
            config: jpcg_core::host::config::load_config(),
            ..Session::default()
        },
    });
    let profession = profile.id.to_owned();
    let mut reset_session = false;
    if !session.config.xinfa_config.profession.is_empty()
        && session.config.xinfa_config.profession != profile.id
    {
        session = Session {
            dark: session.dark,
            ..Session::default()
        };
        reset_session = true;
    }
    if let Some(manual) = profile.manual_player {
        let player = &session.config.player;
        let player_is_empty = player.jichu_gongji == 0
            && player.jichu_shuxing == 0
            && player.huixin_dengji == 0
            && player.huixin_xiaoguo == 0
            && player.pofang_dengji == 0
            && player.wuqi_shanghai == 0
            && player.jiasu_dengji == 0;
        // 手动面板产品不依赖配装：首次启动、跨职业会话重置或旧会话里
        // 还没有玩家面板时，直接使用截图得到的初始面板。
        if fresh_session || reset_session || player_is_empty {
            session.config.player = manual.to_player();
        }
        // 手动面板里的攻击力始终是最终攻击力，不能被旧的主属性公式二次放大。
        session.config.player.zhuanhua_gongji = Some(0);
    }
    session.restore_value_set(None);
    session.config.xinfa_config =
        jpcg_core::host::skill::load_skill_data(profession.clone())?.xinfa;
    let bundle = bundle(profession.clone())?;
    if session.actions.is_empty() && !session.sequence.is_empty() {
        session.actions = session
            .sequence
            .drain(..)
            .map(|skill| TimelineActionDTO::Cast {
                skill_id: skill.skill_id,
                sub_id: skill.sub_id,
                skill_name: Some(skill.skill_name),
                overrides: None,
            })
            .collect();
    }
    if session.actions.is_empty() {
        session.actions = bundle
            .skills
            .iter()
            .take(4)
            .map(|skill| TimelineActionDTO::Cast {
                skill_id: skill.skill_id,
                sub_id: skill.sub_id,
                skill_name: Some(skill.skill_name.clone()),
                overrides: None,
            })
            .collect();
    }
    let catalog = catalog(&profession).ok();
    if !session.loadouts.contains_key(&profession)
        && let Some(catalog) = catalog.as_ref()
        && catalog.schools.iter().any(|school| school.id == profession)
        && let Ok(loadout) = prepare_loadout(&profession, None)
    {
        session.loadouts.insert(profession.clone(), loadout);
    }
    Ok(Workspace {
        value_sets: jpcg_core::host::values::list_value_sets(),
        session,
        bundle,
        catalog,
    })
}

pub fn reorder<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if from >= items.len() || to >= items.len() || from == to {
        return;
    }
    let item = items.remove(from);
    items.insert(to, item);
}

fn session_path(profile: AppProfile) -> PathBuf {
    // 不能把构建机的源码目录写进安装包：安装后它不存在，会话也保存失败。
    // data_root_writable 已按 JPCG_DATA_DIR → macOS 用户数据目录 → exe 同目录 data/ 解析。
    jpcg_core::data_paths::data_root_writable()
        .map(|root| root.join(profile.session_file_name()))
        .unwrap_or_else(|| {
            std::env::temp_dir().join(format!("jpcg-{}", profile.session_file_name()))
        })
}

fn load_session(profile: AppProfile) -> Result<Option<Session>, String> {
    let current = session_path(profile);
    let Some(path) = [
        current.clone(),
        current.with_file_name("session-v2.json"),
        current.with_file_name("session.json"),
    ]
    .into_iter()
    .find(|path| path.exists()) else {
        return Ok(None);
    };
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|error| format!("GPUI 会话损坏：{error}"))
}

pub fn save_session(session: &Session, profile: AppProfile) -> Result<(), String> {
    let path = session_path(profile);
    let parent = path
        .parent()
        .ok_or_else(|| "会话路径没有父目录".to_string())?;
    fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    let text = serde_json::to_string(session).map_err(|error| error.to_string())?;
    let temporary = path.with_extension("json.tmp");
    fs::write(&temporary, text).map_err(|error| error.to_string())?;
    fs::rename(temporary, path).map_err(|error| error.to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ForumFileInfo {
    pub name: String,
    pub size: u64,
    pub modified: String,
}

pub fn forum_categories() -> Result<Vec<String>, String> {
    reqwest::blocking::get(format!("{FORUM_URL}/api/categories"))
        .and_then(|response| response.error_for_status())
        .map_err(|error| format!("连接论坛失败：{error}"))?
        .json()
        .map_err(|error| format!("解析分类失败：{error}"))
}

pub fn forum_files(category: &str) -> Result<Vec<ForumFileInfo>, String> {
    reqwest::blocking::get(format!("{FORUM_URL}/api/files/{category}"))
        .and_then(|response| response.error_for_status())
        .map_err(|error| format!("连接论坛失败：{error}"))?
        .json()
        .map_err(|error| format!("解析文件列表失败：{error}"))
}

fn valid_toml_name(filename: &str) -> bool {
    filename.ends_with(".toml")
        && !filename.is_empty()
        && !filename.contains(['/', '\\'])
        && !filename.contains("..")
}

fn download_dir(category: &str) -> Result<PathBuf, String> {
    if !valid_toml_name(&format!("{category}.toml")) {
        return Err("非法数据分类".into());
    }
    let exe = std::env::current_exe().map_err(|error| error.to_string())?;
    let exe_dir = exe.parent().ok_or("无法获取程序目录")?;
    if exe_dir.ends_with("MacOS") {
        let home = std::env::var("HOME").map_err(|_| "无法获取用户目录".to_string())?;
        Ok(PathBuf::from(home)
            .join("Library/Application Support/com.qinthirteen.jpcg")
            .join(category))
    } else {
        Ok(exe_dir.join("data").join(category))
    }
}

pub fn forum_download(category: &str, filename: &str) -> Result<String, String> {
    if !valid_toml_name(filename) {
        return Err("仅支持安全的 .toml 文件名".into());
    }
    let response = reqwest::blocking::get(format!(
        "{}/download/{category}/{filename}",
        FORUM_URL.trim_end_matches('/')
    ))
    .and_then(|response| response.error_for_status())
    .map_err(|error| format!("下载失败：{error}"))?;
    let bytes = response.bytes().map_err(|error| error.to_string())?;
    let directory = download_dir(category)?;
    fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    fs::write(directory.join(filename), bytes).map_err(|error| error.to_string())?;
    Ok(format!("已下载：{filename}"))
}

pub fn forum_downloaded(category: &str) -> Result<Vec<String>, String> {
    let directory = download_dir(category)?;
    if !directory.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if valid_toml_name(&name) {
            files.push(name);
        }
    }
    files.sort();
    Ok(files)
}

pub fn forum_delete(category: &str, filename: &str) -> Result<String, String> {
    if !valid_toml_name(filename) {
        return Err("仅支持删除安全的 .toml 文件".into());
    }
    let path = download_dir(category)?.join(filename);
    if !path.exists() {
        return Err(format!("文件不存在：{filename}"));
    }
    fs::remove_file(path).map_err(|error| error.to_string())?;
    Ok(format!("已删除：{filename}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_manual_player_is_replaced_and_never_used_as_fallback() -> Result<(), serde_json::Error>
    {
        let mut old = serde_json::to_value(Session::default())?;
        old["mode"] = "manual".into();
        old["config"]["player"]["jichu_gongji"] = 64000.into();
        let mut session: Session = serde_json::from_value(old)?;
        session.config.hostile.target_hp = 999;
        let player = jpcg_api::PlayerConfigDTO {
            jichu_gongji: 1234,
            ..Default::default()
        };
        assert!(session.apply_player(Some(&player)));
        assert_eq!(calculate_request(&session.config).player.jichu_gongji, 1234);
        assert_eq!(session.config.hostile.target_hp, 999);
        assert!(!session.apply_player(None));
        assert_eq!(
            session.config.player.jichu_gongji,
            jpcg_api::PlayerConfigDTO::default().jichu_gongji
        );
        Ok(())
    }

    #[test]
    fn gear_panel_follows_selected_level_and_equipment() {
        let mut session = Session::default();
        session.config.coefficient.huixin_xishu = 197703.;
        session.config.coefficient.pofang_xishu = 225957.6;
        session.restore_value_set(None);
        let snapshot = jpcg_core::host::values::value_set_constant(Some("live-50"));
        let mut player = jpcg_api::PlayerConfigDTO {
            huixin_dengji: 2251,
            pofang_dengji: 1660,
            ..Default::default()
        };
        let mut swap = |p: &jpcg_api::PlayerConfigDTO| {
            assert!(session.apply_player(Some(p)));
            let req = calculate_request(&session.config);
            assert_eq!(req.coefficient.huixin_xishu, snapshot.huixin_xishu);
            assert_eq!(req.coefficient.pofang_xishu, snapshot.pofang_xishu);
            jpcg_core::host::calc::panel_stats(req)
        };
        let before = swap(&player);
        player.huixin_dengji = 2664;
        player.pofang_dengji = 1236;
        let after = swap(&player);
        assert!(after.huixin_pct > before.huixin_pct);
        assert!(after.pofang_pct < before.pofang_pct);
    }

    #[test]
    fn selection_survives_session_round_trip_and_legacy_loads() -> Result<(), serde_json::Error> {
        let mut session = Session::default();
        assert_eq!(session.config.value_set.as_deref(), Some("live-50"));
        for old in [None, Some("default".into()), Some(String::new())] {
            session.config.value_set = old;
            session.restore_value_set(None);
            assert_eq!(session.config.value_set.as_deref(), Some("live-50"));
        }
        session.config.value_set = Some("other".into());
        let mut loaded: Session = serde_json::from_str(&serde_json::to_string(&session)?)?;
        loaded.restore_value_set(None);
        assert_eq!(
            calculate_request(&loaded.config).value_set.as_deref(),
            Some("other")
        );
        assert_eq!(
            timeline_request(
                &loaded.config,
                &CombatBundleDTO::default(),
                &[],
                &[],
                &[],
                1
            )
            .value_set
            .as_deref(),
            Some("other")
        );
        loaded.config.value_set = None;
        loaded.restore_value_set(session.config.value_set);
        assert_eq!(loaded.config.value_set.as_deref(), Some("other"));
        Ok(())
    }

    #[test]
    fn reorder_keeps_all_steps_and_ignores_invalid_indices() {
        let mut sequence = vec![1, 2, 3];
        reorder(&mut sequence, 0, 2);
        assert_eq!(sequence, [2, 3, 1]);
        reorder(&mut sequence, 2, 9);
        assert_eq!(sequence.len(), 3);
    }

    #[test]
    fn calculate_request_preserves_the_complete_dto_contract() {
        let mut config = ConfigDataDTO::default();
        config.player.jichu_gongji = 64000;
        config.hostile.max_hp = 2_000_000;
        config.value_set = Some("live-130".into());
        let request = calculate_request(&config);
        assert_eq!(request.player.jichu_gongji, 64000);
        assert_eq!(request.hostile.max_hp, 2_000_000);
        assert_eq!(request.value_set.as_deref(), Some("live-130"));
    }

    #[test]
    fn timeline_request_keeps_actions_modifiers_and_sample_contract() {
        let config = ConfigDataDTO::default();
        let bundle = CombatBundleDTO::default();
        let actions = vec![TimelineActionDTO::Flag {
            flag: "start".into(),
        }];
        let request = timeline_request(
            &config,
            &bundle,
            &actions,
            &["miji".into()],
            &["qixue".into()],
            50_000,
        );
        assert_eq!(request.samples, 50_000);
        assert_eq!(request.seed, Some(12345));
        assert_eq!(request.miji, ["miji"]);
        assert_eq!(request.qixue, ["qixue"]);
        assert!(
            matches!(request.actions.as_slice(), [TimelineActionDTO::Flag { flag }] if flag == "start")
        );
    }

    #[test]
    fn forum_rejects_path_traversal() {
        assert!(valid_toml_name("mowen.toml"));
        assert!(!valid_toml_name("../mowen.toml"));
        assert!(!valid_toml_name("folder/mowen.toml"));
        assert!(!valid_toml_name("mowen.json"));
    }

    #[test]
    fn session_path_is_based_on_the_runtime_data_root() {
        let path = session_path(crate::profile::MOWEN_PROFILE);
        assert!(path.ends_with("mowen-session.json"));
        if let Some(root) = jpcg_core::data_paths::data_root_writable() {
            assert_eq!(path, root.join("mowen-session.json"));
        }
    }

    #[test]
    #[ignore = "需要 JPCG_DATA_DIR 指向包含无方目录的仓库 data"]
    fn wufang_bundle_registers_skills_qixue_miji_and_timing() -> Result<(), String> {
        let data = bundle("wufang".into())?;
        // bundle 会额外附带一个公共「停手」动作（999999:0），不计入无方技能数据。
        assert_eq!(
            data.skills
                .iter()
                .filter(|skill| skill.skill_id != 999_999)
                .count(),
            12
        );
        assert_eq!(
            data.skills
                .iter()
                .filter(|skill| skill.skill_id == 999_999)
                .count(),
            1
        );
        assert!(data.skills.iter().any(|skill| {
            skill.skill_id == 990_001 && skill.skill_name == "逆乱·每层（推导）"
        }));
        assert_eq!(data.combat.qixue.len(), 36);
        assert_eq!(data.combat.miji.len(), 32);
        assert_eq!(data.combat.skill_combat.len(), 9);
        assert!(data.combat.qixue.iter().all(|q| q.shelved));
        Ok(())
    }
}
