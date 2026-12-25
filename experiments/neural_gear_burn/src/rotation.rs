use anyhow::{Context, Result, bail};
use jpcg_api::CombatBundleDTO;
use jpcg_gear::{Catalog, Loadout, Objective, OptimizeRequest, TimelineMetric};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Instant};

/// 与 GPUI 应用使用同一份莫问实现；不把门派判断下沉到 core/combo/gear。
pub fn install() {
    jpcg_combo::runtime::install_json_handler(
        crate::mowen_runtime::call,
        crate::mowen_runtime::free,
    );
}

fn read<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T> {
    let raw = fs::read_to_string(path).with_context(|| format!("读取 {}", path.display()))?;
    toml::from_str(&raw)
        .or_else(|_| serde_json::from_str(&raw))
        .with_context(|| format!("解析 {}", path.display()))
}

fn bundle(profession: &str) -> Result<CombatBundleDTO> {
    if profession != "mowen" {
        bail!("当前专属连招教师只支持莫问，收到 {profession}");
    }
    let mut data = jpcg_core::host::combat::load_combat_source(profession)
        .map_err(|error| anyhow::anyhow!(error))?;
    match data.module_name() {
        Some(crate::skills::MODULE) => data.set_inline_skills(
            crate::skills::skills()
                .into_iter()
                .map(Into::into)
                .collect(),
        ),
        Some(module) => bail!("莫问应用未提供技能定义 {module}"),
        None => {}
    }
    data.validate().map_err(|error| anyhow::anyhow!(error))?;
    let (skills, combat) = jpcg_core::host::combat::load_combat_with_skills_data(profession, data)
        .map_err(|error| anyhow::anyhow!(error))?;
    Ok(CombatBundleDTO { skills, combat })
}

/// 冻结完整技能快照与 combat overlay。动作、奇穴、秘籍、数值与采样协议来自用户请求。
pub fn complete_request(mut request: OptimizeRequest) -> Result<OptimizeRequest> {
    let Objective::Timeline {
        request: timeline,
        metric,
    } = &mut request.objective
    else {
        bail!("第一套专属模型只接受 timeline 目标");
    };
    if *metric != TimelineMetric::KillProbability {
        bail!("第一套专属模型只接受 kill_probability 时间轴目标");
    }
    if timeline.samples != 50_000 || timeline.seed != Some(12_345) {
        bail!("教师协议必须显式使用 samples=50000、seed=12345");
    }
    if timeline.actions.is_empty() {
        bail!("时间轴动作不能为空");
    }
    let needs_snapshot = timeline.skills.is_empty() && timeline.combat.is_none();
    if timeline.skills.is_empty() != timeline.combat.is_none() {
        bail!("技能快照与 combat 必须同时提供或同时留空");
    }
    if needs_snapshot {
        let bundle = bundle(&request.loadout.school)?;
        timeline.skills = bundle.skills.clone();
        timeline.forms = bundle.combat.form.clone();
        timeline.timed_buffs = bundle.combat.buff.clone();
        timeline.techniques = crate::talents::passive(&bundle.combat.passive_skills)
            .map(|id| vec![id.into()])
            .unwrap_or_default();
        timeline.initial_instrument = bundle
            .combat
            .form
            .iter()
            .find(|form| form.initial)
            .or(bundle.combat.form.first())
            .map(|form| form.id.clone());
        timeline.initial_qifeng = bundle.combat.qifeng.first().cloned().unwrap_or_default();
        timeline.combat = Some(bundle.combat.clone());
    }
    Ok(request)
}

/// 只固定连招和门派机制，不包含 HP、敌方防御、增益、锁装或加速阈值。
pub fn fingerprint(request: &OptimizeRequest) -> Result<String> {
    let Objective::Timeline {
        request: timeline,
        metric,
    } = &request.objective
    else {
        bail!("连招指纹只支持 timeline 目标");
    };
    if timeline.skills.is_empty() || timeline.combat.is_none() {
        bail!("连招指纹要求先冻结技能和 combat");
    }
    let value = serde_json::json!({
        "schema": 1,
        "profession": request.loadout.school,
        "value_set": request.config.value_set,
        "metric": metric,
        "window": timeline.window,
        "skills": timeline.skills,
        "forms": timeline.forms,
        "timed_buffs": timeline.timed_buffs,
        "actions": timeline.actions,
        "xinfa": {
            "profession": timeline.xinfa.profession,
            "xinfa_name": timeline.xinfa.xinfa_name,
            "xinfa_nom": timeline.xinfa.xinfa_nom,
        },
        "qixue": timeline.qixue,
        "miji": timeline.miji,
        "techniques": timeline.techniques,
        "initial_instrument": timeline.initial_instrument,
        "initial_qifeng": timeline.initial_qifeng,
        "combat": timeline.combat,
    });
    let encoded = serde_json::to_vec(&value)?;
    let digest = Sha256::digest(encoded);
    Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn prepare(request_path: &Path, output: &Path) -> Result<()> {
    let request = complete_request(read(request_path)?)?;
    let fingerprint = fingerprint(&request)?;
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = output.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_string_pretty(&request)?)?;
    fs::rename(temporary, output)?;
    println!(
        "rotation_fingerprint={fingerprint}\nrequest={}",
        output.display()
    );
    Ok(())
}

#[derive(Serialize)]
struct ExportOutput {
    #[serde(flatten)]
    teacher: jpcg_gear::TeacherExport,
    rotation_fingerprint: String,
    teacher_elapsed_ms: f64,
}

pub fn export(catalog_path: &Path, request_path: &Path, output: &Path, top_k: usize) -> Result<()> {
    let catalog = Catalog::load(catalog_path).map_err(|error| anyhow::anyhow!(error))?;
    let request = complete_request(read(request_path)?)?;
    let rotation_fingerprint = fingerprint(&request)?;
    let started = Instant::now();
    let teacher = jpcg_gear::export_teacher(&catalog, &request, top_k)
        .map_err(|error| anyhow::anyhow!(error))?;
    if !teacher.result.complete || teacher.result.stop_reason != "exhausted" {
        bail!(
            "教师未完整穷举：complete={} stop_reason={}",
            teacher.result.complete,
            teacher.result.stop_reason
        );
    }
    let output_value = ExportOutput {
        rotation_fingerprint,
        teacher_elapsed_ms: started.elapsed().as_secs_f64() * 1000.0,
        teacher,
    };
    if let Some(parent) = output.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = output.with_extension("json.tmp");
    fs::write(&temporary, serde_json::to_string_pretty(&output_value)?)?;
    fs::rename(temporary, output)?;
    println!(
        "output={} combinations={} evaluations={} elapsed_ms={:.3} best_score={} best_damage={}",
        output.display(),
        output_value.teacher.result.progress.combinations,
        output_value.teacher.engine_evaluations,
        output_value.teacher_elapsed_ms,
        output_value
            .teacher
            .result
            .best
            .as_ref()
            .map(|best| best.score)
            .unwrap_or_default(),
        output_value
            .teacher
            .result
            .best
            .as_ref()
            .map(|best| best.tie_break_damage)
            .unwrap_or_default(),
    );
    Ok(())
}

pub fn evaluate(
    catalog_path: &Path,
    request_path: &Path,
    loadout_path: Option<&Path>,
) -> Result<()> {
    let catalog = Catalog::load(catalog_path).map_err(|error| anyhow::anyhow!(error))?;
    let request = complete_request(read(request_path)?)?;
    let loadout: Loadout = match loadout_path {
        Some(path) => read(path)?,
        None => request.loadout.clone(),
    };
    let started = Instant::now();
    let result = jpcg_gear::evaluate_teacher_candidate(&catalog, &request, &loadout)
        .map_err(|error| anyhow::anyhow!(error))?;
    println!(
        "{}",
        serde_json::to_string_pretty(&serde_json::json!({
            "rotation_fingerprint": fingerprint(&request)?,
            "elapsed_ms": started.elapsed().as_secs_f64() * 1000.0,
            "evaluation": result,
        }))?
    );
    Ok(())
}
