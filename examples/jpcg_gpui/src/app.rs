use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    sync::Arc,
    time::Duration,
};

use crate::{
    components::{self},
    engine::{self, ForumFileInfo, Session, Workspace},
    icons,
    input::{TextField, default_zero},
    pages::{self, gear::GearMenu},
    profile::AppProfile,
    theme::Palette,
};
use gpui::{Context, Entity, FontWeight, Render, Window, div, prelude::*, px};
use jpcg_api::{
    ConfigDataDTO, DerivativesOutputDTO, PanelStatsDTO, PlayerConfigDTO, SkillEditorDataDTO,
    SkillResultDTO, TimelineActionDTO, TimelineEventKindDTO, TimelineResultDTO,
};
use jpcg_gear::{Composition, Loadout, OptimizeResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Page {
    Calc,
    Gear,
    Combo,
    Derivatives,
    Forum,
    Editor,
    Settings,
}

impl Page {
    pub const ALL: [Page; 7] = [
        Self::Calc,
        Self::Gear,
        Self::Combo,
        Self::Derivatives,
        Self::Forum,
        Self::Editor,
        Self::Settings,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Calc => "伤害计算",
            Self::Gear => "配装方案",
            Self::Combo => "战斗排轴",
            Self::Derivatives => "导数分析",
            Self::Forum => "数据中心",
            Self::Editor => "技能编辑",
            Self::Settings => "偏好与更新",
        }
    }
    fn navigation(self) -> (&'static str, &'static str) {
        match self {
            Self::Calc => ("计算", icons::TRENDING_UP),
            Self::Gear => ("配装", icons::SHIELD),
            Self::Combo => ("排轴", icons::TIMELINE),
            Self::Derivatives => ("分析", icons::CHART),
            Self::Forum => ("数据", icons::DATABASE),
            Self::Editor => ("编辑", icons::PENCIL),
            Self::Settings => ("偏好", icons::SLIDERS),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    WaigongFangyu,
    NeigongFangyu,
    YujinDengji,
    HuajinDengji,
    JianshangBili,
    TargetHp,
    MaxHp,
    CurrentHp,
}

impl Field {
    fn spec(self, c: &ConfigDataDTO) -> (&'static str, bool, String) {
        match self {
            Self::WaigongFangyu => ("外功防御", true, default_zero(c.hostile.waigong_fangyu)),
            Self::NeigongFangyu => ("内功防御", true, default_zero(c.hostile.neigong_fangyu)),
            Self::YujinDengji => ("御劲等级", true, default_zero(c.hostile.yujin_dengji)),
            Self::HuajinDengji => ("化劲等级", true, default_zero(c.hostile.huajin_dengji)),
            Self::JianshangBili => ("减伤比例", true, default_zero(c.hostile.jianshang_bili)),
            Self::TargetHp => ("目标血量", true, default_zero(c.hostile.target_hp)),
            Self::MaxHp => ("最大血量", true, default_zero(c.hostile.max_hp)),
            Self::CurrentHp => ("当前血量", true, default_zero(c.hostile.current_hp)),
        }
    }
    fn write(self, config: &mut ConfigDataDTO, text: &str) {
        let u = || text.parse::<u32>().unwrap_or(0);
        match self {
            Field::WaigongFangyu => config.hostile.waigong_fangyu = u(),
            Field::NeigongFangyu => config.hostile.neigong_fangyu = u(),
            Field::YujinDengji => config.hostile.yujin_dengji = u(),
            Field::HuajinDengji => config.hostile.huajin_dengji = u(),
            Field::JianshangBili => config.hostile.jianshang_bili = u(),
            Field::TargetHp => config.hostile.target_hp = u(),
            Field::MaxHp => config.hostile.max_hp = u(),
            Field::CurrentHp => config.hostile.current_hp = u(),
        }
    }
    pub const HOSTILE: [Field; 8] = [
        Self::WaigongFangyu,
        Self::NeigongFangyu,
        Self::YujinDengji,
        Self::HuajinDengji,
        Self::JianshangBili,
        Self::TargetHp,
        Self::MaxHp,
        Self::CurrentHp,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayerField {
    Attack,
    Huixin,
    Huixiao,
    Pofang,
    Jiasu,
}

impl PlayerField {
    fn spec(self, player: &PlayerConfigDTO) -> (&'static str, bool, String) {
        match self {
            Self::Attack => ("攻击力", true, player.jichu_gongji.to_string()),
            Self::Huixin => ("会心等级", true, player.huixin_dengji.to_string()),
            Self::Huixiao => ("会效等级", true, player.huixin_xiaoguo.to_string()),
            Self::Pofang => ("破防等级", true, player.pofang_dengji.to_string()),
            Self::Jiasu => ("加速等级", true, player.jiasu_dengji.to_string()),
        }
    }

    fn write(self, player: &mut PlayerConfigDTO, text: &str) {
        let value = || text.parse::<u32>().unwrap_or(0);
        match self {
            Self::Attack => player.jichu_gongji = value(),
            Self::Huixin => player.huixin_dengji = value(),
            Self::Huixiao => player.huixin_xiaoguo = value(),
            Self::Pofang => player.pofang_dengji = value(),
            Self::Jiasu => player.jiasu_dengji = value(),
        }
        // 手动面板输入的是最终攻击力，禁止旧主属性公式再叠加一次。
        player.zhuanhua_gongji = Some(0);
    }

    pub const ALL: [PlayerField; 5] = [
        Self::Attack,
        Self::Huixin,
        Self::Huixiao,
        Self::Pofang,
        Self::Jiasu,
    ];
}

fn resolved_dark(mode: Option<bool>, appearance: gpui::WindowAppearance) -> bool {
    use gpui::WindowAppearance::*;
    mode.unwrap_or(matches!(appearance, Dark | VibrantDark))
}

pub struct AppState {
    pub profile: AppProfile,
    pub dark: bool,
    page_focus: gpui::FocusHandle,
    pub page: Page,
    pub session: Session,
    pub bundle: jpcg_api::CombatBundleDTO,
    pub miji_skill: Option<usize>,
    pub value_sets: Vec<jpcg_api::ValueSetDTO>,
    pub catalog: Option<jpcg_gear::Catalog>,
    pub composition: Option<Composition>,
    pub skills: Vec<SkillResultDTO>,
    pub panel: PanelStatsDTO,
    pub timeline: TimelineResultDTO,
    pub derivatives: Option<DerivativesOutputDTO>,
    pub skill_query: Entity<TextField>,
    pub skill_sort: pages::calc::Sort,
    pub baseline: Option<(Vec<SkillResultDTO>, TimelineResultDTO)>,
    pub editor: Option<SkillEditorDataDTO>,
    pub editor_index: Option<usize>,
    pub editor_fields: BTreeMap<String, Entity<TextField>>,
    pub override_fields: BTreeMap<String, Entity<TextField>>,
    pub preset_field: Entity<TextField>,
    pub fields: BTreeMap<Field, Entity<TextField>>,
    pub player_fields: BTreeMap<PlayerField, Entity<TextField>>,
    pub revision: u64,
    pub busy: bool,
    pub status: String,
    pub selected_step: Option<usize>,
    pub search_timing: pages::gear_search::SearchTiming,
    pub optimize_progress: Option<Arc<jpcg_gear::OptimizeProgress>>,
    pub optimize_result: Option<(jpcg_gear::TimelineMetric, String, OptimizeResult)>,
    pub compute: pages::gear_search::ComputePicker,
    pub optimize_metric: jpcg_gear::TimelineMetric,
    pub optimize_fields: BTreeMap<&'static str, Entity<TextField>>,
    pub locked_slots: BTreeSet<jpcg_gear::Slot>,
    pub arena4: bool,
    pub combo_tab: pages::combo::Tab,
    pub dock_expanded: bool,
    pub gear_menu: Option<GearMenu>,
    pub forum_category: String,
    pub forum_categories: Vec<String>,
    pub forum_files: Vec<ForumFileInfo>,
    pub forum_local: Vec<String>,
    pub confirm_delete: Option<(String, String)>,
    pub preset_name: String,
    pub presets: Vec<String>,
    pub update_result: Option<jpcg_update::UpdateCheckResult>,
    pub update_progress: String,
}

impl AppState {
    pub fn new(
        workspace: Workspace,
        profile: AppProfile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        // 立即关窗时，最后一次修改可能仍在等待后台计算。
        cx.on_release(|this, _| {
            if let Err(error) = engine::save_session(&this.session, this.profile) {
                eprintln!("关闭窗口时保存会话失败：{error}");
            }
        })
        .detach();
        let session = workspace.session;
        let dark = resolved_dark(session.dark, window.appearance());
        cx.observe_window_appearance(window, |this, window, cx| {
            if this.session.dark.is_none() {
                this.apply_theme(window, cx);
            }
        })
        .detach();
        let mut fields = BTreeMap::new();
        for field in Field::HOSTILE {
            let (label, numeric, value) = field.spec(&session.config);
            let entity =
                cx.new(|cx| TextField::new(format!("field-{field:?}"), label, value, numeric, cx));
            cx.subscribe(&entity, |this, field, _: &crate::input::Edited, cx| {
                this.apply_field(field, cx);
            })
            .detach();
            fields.insert(field, entity);
        }
        let mut player_fields = BTreeMap::new();
        if profile.manual_player.is_some() {
            for field in PlayerField::ALL {
                let (label, numeric, value) = field.spec(&session.config.player);
                let entity = cx.new(|cx| {
                    TextField::new(format!("player-{field:?}"), label, value, numeric, cx)
                        .dark(dark)
                });
                cx.subscribe(&entity, |this, field, _: &crate::input::Edited, cx| {
                    this.apply_player_field(field, cx);
                })
                .detach();
                player_fields.insert(field, entity);
            }
        }
        let skill_query = cx.new(|cx| {
            TextField::new("skill-query", "搜索技能", "", false, cx)
                .placeholder("技能名称")
                .dark(dark)
        });
        cx.subscribe(&skill_query, |_, _, _: &crate::input::Edited, cx| {
            cx.notify()
        })
        .detach();
        let preset_field = cx
            .new(|cx| TextField::new("preset-name", "预设名称", "我的排轴", false, cx).dark(dark));
        let preset_observer = preset_field.clone();
        cx.subscribe(
            &preset_observer,
            |this, entity, _: &crate::input::Edited, cx| {
                this.preset_name = entity.read(cx).text().to_string();
            },
        )
        .detach();
        let mut override_fields = BTreeMap::new();
        for (key, label) in crate::pages::combo::OVERRIDE_SPECS {
            let field = cx.new(|cx| {
                TextField::new(format!("override-{key}"), *label, "", false, cx)
                    .dark(dark)
                    .placeholder("默认")
            });
            cx.subscribe(&field, |this, entity, _: &crate::input::Edited, cx| {
                this.apply_override(entity, cx)
            })
            .detach();
            override_fields.insert(key.to_string(), field);
        }
        let mut optimize_fields = BTreeMap::new();
        for (key, label) in [
            ("huixin_min", "会心 ≥"),
            ("huixin_max", "会心 ≤"),
            ("pofang_min", "破防 ≥"),
            ("pofang_max", "破防 ≤"),
            ("jiasu_min", "加速 ≥"),
            ("jiasu_max", "加速 ≤"),
        ] {
            let field = cx.new(|cx| {
                TextField::new(format!("optimize-{key}"), label, "", true, cx)
                    .dark(dark)
                    .placeholder("不限")
            });
            optimize_fields.insert(key, field);
        }
        let page_focus = cx.focus_handle().tab_stop(false);
        window.focus(&page_focus, cx);
        let mut this = Self {
            profile,
            dark,
            page_focus,
            page: Page::Calc,
            bundle: workspace.bundle,
            miji_skill: None,
            value_sets: workspace.value_sets,
            catalog: workspace.catalog,
            composition: None,
            skills: Vec::new(),
            panel: PanelStatsDTO {
                huixin_pct: 0.,
                pofang_pct: 0.,
                jianshang_pct: 0,
            },
            timeline: TimelineResultDTO::default(),
            derivatives: None,
            skill_query,
            skill_sort: pages::calc::Sort::Original,
            baseline: None,
            editor: None,
            editor_index: None,
            editor_fields: BTreeMap::new(),
            override_fields,
            preset_field,
            fields,
            player_fields,
            revision: 0,
            busy: false,
            status: "就绪 · Rust 原生计算".into(),
            selected_step: None,
            search_timing: Default::default(),
            optimize_progress: None,
            optimize_result: None,
            compute: Default::default(),
            optimize_metric: jpcg_gear::TimelineMetric::KillProbability,
            optimize_fields,
            locked_slots: BTreeSet::new(),
            arena4: true,
            combo_tab: pages::combo::Tab::Talents,
            dock_expanded: false,
            gear_menu: None,
            forum_category: String::new(),
            forum_categories: Vec::new(),
            forum_files: Vec::new(),
            forum_local: Vec::new(),
            confirm_delete: None,
            preset_name: "我的排轴".into(),
            presets: jpcg_combo::host::list_combo_presets(),
            update_result: None,
            update_progress: String::new(),
            session,
        };
        this.sync_fields(cx);
        this.recompose(cx);
        pages::gear_search::detect_devices(cx);
        this
    }

    pub fn theme(&self) -> Palette {
        Palette::from_dark(self.dark)
    }
    pub fn field(&self, field: Field) -> Entity<TextField> {
        self.fields[&field].clone()
    }
    pub fn player_field(&self, field: PlayerField) -> Entity<TextField> {
        self.player_fields[&field].clone()
    }
    pub fn profession(&self) -> &str {
        &self.session.config.xinfa_config.profession
    }
    pub fn loadout(&self) -> Option<&Loadout> {
        self.session.loadouts.get(self.profession())
    }

    fn sync_fields(&self, cx: &mut Context<Self>) {
        let c = &self.session.config;
        for (field, entity) in &self.fields {
            let (_, _, value) = field.spec(c);
            let dark = self.dark;
            entity.update(cx, |entity, cx| {
                entity.set_text(value, cx);
                entity.set_dark(dark, cx);
            });
        }
        for (field, entity) in &self.player_fields {
            let (_, _, value) = field.spec(&self.session.config.player);
            let dark = self.dark;
            entity.update(cx, |entity, cx| {
                entity.set_text(value, cx);
                entity.set_dark(dark, cx);
            });
        }
    }

    fn apply_field(&mut self, entity: Entity<TextField>, cx: &mut Context<Self>) {
        let Some((field, _)) = self.fields.iter().find(|(_, value)| **value == entity) else {
            return;
        };
        let field = *field;
        let text = self.fields[&field].read(cx).text().to_string();
        field.write(&mut self.session.config, &text);
        self.schedule_calculation(cx);
    }

    fn apply_player_field(&mut self, entity: Entity<TextField>, cx: &mut Context<Self>) {
        let Some((field, _)) = self
            .player_fields
            .iter()
            .find(|(_, value)| **value == entity)
        else {
            return;
        };
        let field = *field;
        let text = self.player_fields[&field].read(cx).text().to_string();
        field.write(&mut self.session.config.player, &text);
        self.schedule_calculation(cx);
    }

    pub fn apply_manual_target(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(preset) = self.profile.manual_targets.get(index) else {
            return;
        };
        preset.target.apply(&mut self.session.config.hostile);
        self.sync_fields(cx);
        self.schedule_calculation(cx);
    }

    pub fn schedule_calculation(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        let player_ready = if self.profile.manual_player.is_some() {
            true
        } else {
            self.session
                .apply_player(self.composition.as_ref().map(|c| &c.player))
        };
        if !player_ready {
            self.busy = false;
            self.skills.clear();
            self.timeline = TimelineResultDTO::default();
            self.panel = PanelStatsDTO {
                huixin_pct: 0.,
                pofang_pct: 0.,
                jianshang_pct: 0,
            };
            self.derivatives = None;
            if !self.status.starts_with("配装未应用") {
                self.status = "请先在配装页选择有效配装".into();
            }
            cx.notify();
            return;
        }
        self.panel =
            match crate::bridge::call("panel", &engine::calculate_request(&self.session.config)) {
                Ok(panel) => panel,
                Err(error) => {
                    self.busy = false;
                    self.status = error;
                    cx.notify();
                    return;
                }
            };
        let revision = self.revision;
        self.busy = true;
        self.status = "正在计算…".into();
        let config = self.session.config.clone();
        let bundle = self.bundle.clone();
        let mut actions = self.session.actions.clone();
        if self.profile.manual_player.is_some() {
            // 第一版手动面板只做单技能伤害，不把未建模的无方动作送进时间轴。
            actions.clear();
        }
        let miji = self.session.miji.clone();
        let qixue = self.session.qixue.clone();
        cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(140))
                .await;
            let result = cx
                .background_spawn(async move {
                    engine::calculate(&config, &bundle, &actions, &miji, &qixue)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.revision != revision {
                    return;
                }
                this.busy = false;
                match result {
                    Ok((skills, timeline)) => {
                        this.skills = skills;
                        this.timeline = timeline;
                        this.status = "计算完成".into();
                        if let Err(error) = engine::save_session(&this.session, this.profile) {
                            this.status = format!("结果已更新，会话保存失败：{error}");
                        }
                    }
                    Err(error) => {
                        this.skills.clear();
                        this.timeline = TimelineResultDTO::default();
                        this.status = format!("计算失败：{error}");
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub fn recompose(&mut self, cx: &mut Context<Self>) {
        let loadout = self.loadout().cloned();
        self.composition = loadout
            .as_ref()
            .and_then(|loadout| match engine::compose(loadout) {
                Ok(value) => {
                    for warning in &value.composed.warnings {
                        self.status = warning.clone();
                    }
                    Some(value)
                }
                Err(error) => {
                    self.status = format!("配装未应用：{error}");
                    None
                }
            });
        self.schedule_calculation(cx);
    }

    pub fn select_theme(&mut self, mode: Option<bool>, window: &Window, cx: &mut Context<Self>) {
        self.session.dark = mode;
        self.apply_theme(window, cx);
        if let Err(error) = engine::save_session(&self.session, self.profile) {
            self.status = format!("外观保存失败：{error}");
        }
    }

    fn apply_theme(&mut self, window: &Window, cx: &mut Context<Self>) {
        self.dark = resolved_dark(self.session.dark, window.appearance());
        for entity in self
            .fields
            .values()
            .chain(self.player_fields.values())
            .chain(self.override_fields.values())
            .chain(self.editor_fields.values())
            .chain(self.optimize_fields.values())
            .chain([&self.skill_query])
        {
            let dark = self.dark;
            entity.update(cx, |entity, cx| entity.set_dark(dark, cx));
        }
        let dark = self.dark;
        self.preset_field
            .update(cx, |field, cx| field.set_dark(dark, cx));
        cx.notify();
    }

    pub fn cycle_value_set(&mut self, cx: &mut Context<Self>) {
        if self.value_sets.is_empty() {
            return;
        }
        let current = self
            .value_sets
            .iter()
            .position(|v| Some(&v.id) == self.session.config.value_set.as_ref());
        let start = current.map_or(0, |i| i + 1);
        let Some(value) = self
            .value_sets
            .iter()
            .cycle()
            .skip(start)
            .take(self.value_sets.len())
            .find(|v| v.available)
        else {
            self.status = "没有可用数值集".into();
            cx.notify();
            return;
        };
        let mut selected = self.session.clone();
        selected.config.value_set = Some(value.id.clone());
        selected.restore_value_set(None);
        if let Err(error) = engine::save_session(&selected, self.profile) {
            self.status = format!("选择保存失败：{error}");
            cx.notify();
            return;
        }
        self.session = selected;
        self.sync_fields(cx);
        self.schedule_calculation(cx);
    }

    pub fn save_config(&mut self, cx: &mut Context<Self>) {
        let c = self.session.config.clone();
        jpcg_core::host::config::save_config(
            c.player,
            c.hostile,
            c.xinfa_config,
            c.buff,
            c.coefficient,
            c.value_set,
        );
        self.status = "配置已保存到 saved_config.toml".into();
        cx.notify();
    }
    pub fn load_config(&mut self, cx: &mut Context<Self>) {
        let mut config = jpcg_core::host::config::load_config();
        if !config.xinfa_config.profession.is_empty()
            && config.xinfa_config.profession != self.profile.id
        {
            self.status = self.profile.import_error();
            cx.notify();
            return;
        }
        config.xinfa_config = self.session.config.xinfa_config.clone();
        let previous = self.session.config.value_set.take();
        self.session.config = config;
        self.session.restore_value_set(previous);
        self.sync_fields(cx);
        self.recompose(cx);
    }
    pub fn reset_config(&mut self, cx: &mut Context<Self>) {
        let xinfa_config = self.session.config.xinfa_config.clone();
        let value_set = self.session.config.value_set.clone();
        let mut config = ConfigDataDTO {
            xinfa_config,
            value_set,
            ..Default::default()
        };
        if let Some(manual) = self.profile.manual_player {
            config.player = manual.to_player();
        }
        self.session.config = config;
        self.session.restore_value_set(None);
        self.sync_fields(cx);
        self.schedule_calculation(cx);
    }
    pub fn save_baseline(&mut self, cx: &mut Context<Self>) {
        self.baseline = Some((self.skills.clone(), self.timeline.clone()));
        self.status = "已保存基准快照".into();
        cx.notify();
    }
    pub fn restore_baseline(&mut self, cx: &mut Context<Self>) {
        if let Some((skills, timeline)) = &self.baseline {
            self.skills = skills.clone();
            self.timeline = timeline.clone();
            self.status = "已恢复基准展示；配置未回滚".into();
            cx.notify();
        }
    }
    pub fn import_config(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("TOML", &["toml"])
            .pick_file()
        {
            match fs::read_to_string(path)
                .map_err(|e| e.to_string())
                .and_then(|text| engine::import_config(text, self.profile))
            {
                Ok(()) => self.load_config(cx),
                Err(error) => {
                    self.status = format!("导入失败：{error}");
                    cx.notify();
                }
            }
        }
    }
    pub fn export_config(&mut self, cx: &mut Context<Self>) {
        let c = self.session.config.clone();
        jpcg_core::host::config::save_config(
            c.player,
            c.hostile,
            c.xinfa_config,
            c.buff,
            c.coefficient,
            c.value_set,
        );
        match jpcg_combo::host::export_config() {
            Ok(text) => {
                if let Some(path) = rfd::FileDialog::new()
                    .set_file_name("jpcg-config.toml")
                    .save_file()
                {
                    match fs::write(path, text) {
                        Ok(()) => self.status = "配置导出成功".into(),
                        Err(error) => self.status = format!("导出失败：{error}"),
                    }
                }
            }
            Err(error) => self.status = format!("导出失败：{error}"),
        }
        cx.notify();
    }
    pub fn compute_derivatives(&mut self, cx: &mut Context<Self>) {
        if self.composition.is_none() {
            self.status = "请先选择有效配装".into();
            cx.notify();
            return;
        }
        match engine::derivatives(&self.session.config) {
            Ok(result) => {
                self.derivatives = Some(result);
                self.status = "导数分析已更新".into();
            }
            Err(error) => self.status = format!("导数分析失败：{error}"),
        }
        cx.notify();
    }
}

impl Render for AppState {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(progress) = &self.optimize_progress {
            return pages::gear_search::locked_view(self, progress, cx);
        }
        let theme = self.theme();
        div()
            .track_focus(&self.page_focus)
            .on_action(|_: &crate::input::NextField, window, cx| {
                window.focus_next(cx);
                window.dispatch_action(Box::new(crate::input::SelectAll), cx);
            })
            .on_action(|_: &crate::input::PreviousField, window, cx| {
                window.focus_prev(cx);
                window.dispatch_action(Box::new(crate::input::SelectAll), cx);
            })
            .relative()
            .size_full()
            .bg(theme.canvas)
            .text_color(theme.text)
            .flex()
            .child(
                div().size_full().flex().child(self.sidebar(cx)).child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(self.header(cx))
                        .child(match self.page {
                            Page::Calc => pages::calc::render(self, cx).into_any_element(),
                            Page::Gear => pages::gear::render(self, cx).into_any_element(),
                            Page::Combo => pages::combo::render(self, window.viewport_size(), cx)
                                .into_any_element(),
                            Page::Derivatives => {
                                pages::derivatives::render(self, cx).into_any_element()
                            }
                            Page::Forum => pages::forum::render(self, cx).into_any_element(),
                            Page::Editor => pages::editor::render(self, cx).into_any_element(),
                            Page::Settings => pages::settings::render(self, cx).into_any_element(),
                        })
                        .child(crate::dock::render(self, cx)),
                ),
            )
    }
}

impl AppState {
    fn page_enabled(&self, page: Page) -> bool {
        match page {
            Page::Gear => self.profile.gear_enabled,
            Page::Combo => self.profile.combo_enabled,
            Page::Derivatives => self.profile.derivatives_enabled,
            _ => true,
        }
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme();
        div()
            .w(px(82.))
            .h_full()
            .flex_shrink_0()
            .bg(theme.sidebar)
            .border_r_1()
            .border_color(theme.border)
            .px_2()
            .py_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .h(px(54.))
                    .flex()
                    .justify_center()
                    .items_center()
                    .child(icons::icon(icons::LOGO, 32., theme.accent)),
            )
            .children(
                Page::ALL
                    .into_iter()
                    .filter(|page| self.page_enabled(*page))
                    .map(|page| {
                        let active = self.page == page;
                        let (label, path) = page.navigation();
                        let color = if active { theme.accent } else { theme.muted };
                        div()
                            .id(format!("nav-{page:?}"))
                            .h(px(61.))
                            .flex_shrink_0()
                            .when(page == Page::Settings, |el| el.mt_auto())
                            .flex()
                            .flex_col()
                            .gap_1()
                            .items_center()
                            .justify_center()
                            .rounded_lg()
                            .cursor_pointer()
                            .when(active, |el| el.bg(theme.accent_soft))
                            .when(!active, |el| el.hover(|style| style.bg(theme.raised)))
                            .text_xs()
                            .text_color(color)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                window.focus(&this.page_focus, cx);
                                this.page = page;
                                cx.notify();
                            }))
                            .child(icons::icon(path, 20., color))
                            .child(label)
                    }),
            )
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme();
        let selected = self
            .session
            .config
            .value_set
            .as_deref()
            .unwrap_or(engine::DEFAULT_VALUE_SET);
        let current = self
            .value_sets
            .iter()
            .find(|v| v.id == selected && v.available);
        let label = current.map_or_else(|| format!("{selected} · 不可用"), |v| v.name.clone());
        let can_switch = self
            .value_sets
            .iter()
            .any(|v| v.available && v.id != selected);
        div()
            .h(px(48.))
            .w_full()
            .flex_shrink_0()
            .px_5()
            .flex()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.surface)
            .child(
                div()
                    .flex()
                    .gap_3()
                    .items_center()
                    .flex_1()
                    .h_full()
                    .on_mouse_down(gpui::MouseButton::Left, |event, window, _| {
                        if event.click_count == 2 {
                            window.titlebar_double_click();
                        } else {
                            window.start_window_move();
                        }
                    })
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_shrink_0()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(theme.accent)
                                    .child(self.profile.app_name),
                            )
                            .child(
                                div()
                                    .text_size(px(10.))
                                    .text_color(theme.muted)
                                    .child(crate::CREDIT),
                            ),
                    )
                    .child(div().text_color(theme.faint).child("/"))
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(self.page.label()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .mr_2()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(if self.busy {
                                theme.warning
                            } else {
                                theme.muted
                            })
                            .child(self.status.clone()),
                    )
                    .child(if can_switch {
                        components::button("value-set", label, theme, false, false)
                            .on_click(cx.listener(|this, _, _, cx| this.cycle_value_set(cx)))
                            .into_any_element()
                    } else {
                        div()
                            .text_xs()
                            .text_color(if current.is_some() {
                                theme.muted
                            } else {
                                theme.warning
                            })
                            .child(label)
                            .into_any_element()
                    }),
            )
            .child(
                div().ml_3().flex().gap_1().children(
                    [
                        ("minimize", icons::MINIMIZE),
                        ("zoom", icons::ZOOM),
                        ("fullscreen", icons::FULLSCREEN),
                        ("close", icons::CLOSE),
                    ]
                    .map(|(name, path)| {
                        div()
                            .id(name)
                            .size(px(30.))
                            .rounded_md()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| {
                                s.bg(if name == "close" {
                                    theme.danger
                                } else {
                                    theme.raised
                                })
                            })
                            .child(icons::icon(path, 16., theme.text))
                            .on_click(move |_, window, _| match name {
                                "minimize" => window.minimize_window(),
                                "zoom" => window.zoom_window(),
                                "fullscreen" => window.toggle_fullscreen(),
                                _ => window.remove_window(),
                            })
                    }),
                ),
            )
    }

    pub fn page_body(children: Vec<gpui::AnyElement>) -> impl IntoElement {
        div()
            .id("page-scroll")
            .flex_1()
            .min_h_0()
            .w_full()
            .p_5()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_4()
            .children(children)
    }
}

impl AppState {
    pub fn form_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.bundle
            .combat
            .form
            .iter()
            .find(|f| f.id == id)
            .map_or(id, |f| f.name.as_str())
    }
    pub fn tune_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.bundle
            .combat
            .meta
            .qifeng_names
            .get(id)
            .map_or(id, String::as_str)
    }
}

pub fn event_name(app: &AppState, kind: &TimelineEventKindDTO) -> String {
    match kind {
        TimelineEventKindDTO::Cast { skill_name, .. }
        | TimelineEventKindDTO::AdditionalHit { skill_name, .. }
        | TimelineEventKindDTO::ChannelTick { skill_name, .. }
        | TimelineEventKindDTO::DotTick { skill_name, .. } => skill_name.clone(),
        TimelineEventKindDTO::FormSwitch { to, .. } => format!("器形 → {}", app.form_name(to)),
        TimelineEventKindDTO::QifengSwitch { to, .. } => format!("曲目 → {}", app.tune_name(to)),
        TimelineEventKindDTO::BuffGain { buff_id, .. } => format!("增益 · {buff_id}"),
    }
}
pub fn number(value: f64) -> String {
    if value.abs() >= 10_000.0 {
        format!("{:.2} 万", value / 10_000.0)
    } else {
        format!("{value:.0}")
    }
}
pub fn action_name(app: &AppState, action: &TimelineActionDTO) -> String {
    match action {
        TimelineActionDTO::Cast {
            skill_name,
            skill_id,
            sub_id,
            ..
        } => skill_name
            .clone()
            .unwrap_or_else(|| format!("技能 {skill_id}:{sub_id}")),
        TimelineActionDTO::SwitchForm { form } => format!("切换器形 · {}", app.form_name(form)),
        TimelineActionDTO::Flag { flag } => {
            if flag == "start" {
                "◉ 开始测量".into()
            } else {
                "◎ 结束测量".into()
            }
        }
    }
}

pub fn count_label(value: u64) -> String {
    let text = value.to_string();
    let mut result = String::new();
    for (index, c) in text.chars().enumerate() {
        if index > 0 && (text.len() - index).is_multiple_of(3) {
            result.push(',');
        }
        result.push(c);
    }
    result
}

#[cfg(test)]
mod appearance_tests {
    use super::*;
    use gpui::WindowAppearance::*;

    #[test]
    fn auto_tracks_appearance_and_legacy_modes_stay_fixed() -> Result<(), serde_json::Error> {
        let session: Session = serde_json::from_str("{}")?;
        let restored: Session = serde_json::from_str(&serde_json::to_string(&session)?)?;
        for appearance in [Light, VibrantLight, Dark, VibrantDark] {
            assert_eq!(
                resolved_dark(restored.dark, appearance),
                matches!(appearance, Dark | VibrantDark)
            );
            for fixed in [true, false] {
                let legacy: Session = serde_json::from_value(serde_json::json!({"dark": fixed}))?;
                assert_eq!(resolved_dark(legacy.dark, appearance), fixed);
            }
        }
        Ok(())
    }
}
