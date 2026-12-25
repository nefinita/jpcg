use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

macro_rules! gear_enum {
    ($name:ident { $($value:ident),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($value),+ }
    }
}
gear_enum!(Source {
    Mingjian,
    Weiwang,
    Baowu
});
gear_enum!(Tier { Base, Upgraded });
gear_enum!(Slot {
    Tou,
    Yi,
    Yao,
    Shou,
    Ku,
    Xie,
    Wuqi,
    Anqi,
    Xianglian,
    Yaozhui,
    Jie1,
    Jie2
});
gear_enum!(Green {
    Pofang,
    Huixin,
    Jiasu,
    Yujin
});
gear_enum!(MainStat {
    Liliang,
    Shenfa,
    Gengu,
    Yuanqi
});
gear_enum!(DamageType { Neigong, Waigong });
gear_enum!(SetKind { Armor, Accessory });

impl Slot {
    pub const ALL: [Self; 12] = [
        Self::Tou,
        Self::Yi,
        Self::Yao,
        Self::Shou,
        Self::Ku,
        Self::Xie,
        Self::Wuqi,
        Self::Anqi,
        Self::Xianglian,
        Self::Yaozhui,
        Self::Jie1,
        Self::Jie2,
    ];
    pub fn accessory(self) -> bool {
        matches!(
            self,
            Self::Xianglian | Self::Yaozhui | Self::Jie1 | Self::Jie2
        )
    }
    pub fn armor(self) -> bool {
        matches!(
            self,
            Self::Tou | Self::Yi | Self::Yao | Self::Shou | Self::Xie
        )
    }
}

/// 全为显式点数；不从绿字方向、装分或其他部位推导。省略项为零，拒绝拼错字段。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stats {
    pub zhushuxing: u32,
    pub tizhi: u32,
    pub liliang: u32,
    pub shenfa: u32,
    pub gengu: u32,
    pub yuanqi: u32,
    pub gongji: u32,
    pub qixue: u32,
    /// 额外气血上限：在基础气血/心法气血加成之后相加。
    pub qixue_additional: u32,
    pub huixin: u32,
    pub huixiao: u32,
    pub pofang: u32,
    pub jiasu: u32,
    pub yujin: u32,
    pub huajin: u32,
    pub wuqi_shanghai: u32,
}
impl Stats {
    pub fn add(&mut self, rhs: &Self) -> Result<(), String> {
        macro_rules! add { ($($f:ident),+) => { $(self.$f = self.$f.checked_add(rhs.$f)
            .ok_or_else(|| format!("属性溢出: {}", stringify!($f)))?;)+ } }
        add!(
            zhushuxing,
            tizhi,
            liliang,
            shenfa,
            gengu,
            yuanqi,
            gongji,
            qixue,
            qixue_additional,
            huixin,
            huixiao,
            pofang,
            jiasu,
            yujin,
            huajin,
            wuqi_shanghai
        );
        Ok(())
    }
    pub fn value(&self, name: &str) -> Result<u32, String> {
        Ok(match name {
            "zhushuxing" => self.zhushuxing,
            "tizhi" => self.tizhi,
            "liliang" => self.liliang,
            "shenfa" => self.shenfa,
            "gengu" => self.gengu,
            "yuanqi" => self.yuanqi,
            "gongji" => self.gongji,
            "qixue" => self.qixue,
            "qixue_additional" => self.qixue_additional,
            "huixin" => self.huixin,
            "huixiao" => self.huixiao,
            "pofang" => self.pofang,
            "jiasu" => self.jiasu,
            "yujin" => self.yujin,
            "huajin" => self.huajin,
            "wuqi_shanghai" => self.wuqi_shanghai,
            _ => return Err(format!("未知属性: {name}")),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Version {
    pub schema: u32,
    pub season: u32,
    pub revision: String,
    pub value_set: String,
    /// 必须明确声明样例；正式数据需有可追溯来源。
    pub sample: bool,
    pub provenance: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct School {
    pub id: String,
    pub zhushuxing: MainStat,
    pub gongji_type: DamageType,
    pub pofang_type: DamageType,
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    pub slot: Slot,
    pub source: Source,
    pub tier: Tier,
    /// 非饰品固定为 0；饰品为 1 或 2，独立于绿字。
    #[serde(default)]
    pub variant: u8,
    /// 装备所属门派；省略时同配装门派。跨门派装备不触发套装效果（如莫问穿冰心护手）。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub school: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Template {
    pub school: String,
    /// 固定镶嵌属性：每件装备的五行石孔不可选，按孔位把属性直接计入。
    #[serde(default)]
    pub sockets: Vec<Stats>,

    /// 跨门派装备：不参与该门派的套装与覆盖率校验，仅供其他门派穿戴。
    #[serde(default)]
    pub cross_school: bool,
    pub choice: Choice,
    pub green: Green,
    pub stats: Stats,
    pub set: Option<String>,
    pub zhuangfen: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Override {
    pub school: String,
    pub choice: Choice,
    pub green: Option<Green>,
    /// 完整替换属性而非增量，御劲高攻击按此显式录入。
    pub stats: Option<Stats>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cooldown {
    pub skill_id: u32,
    pub seconds: f64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SetTier {
    pub tier: Tier,
    pub bonus2: Stats,
    pub bonus3: Option<Stats>,
    #[serde(default)]
    pub cooldown4: Vec<Cooldown>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GearSet {
    pub id: String,
    pub source: Source,
    pub kind: SetKind,
    pub tiers: Vec<SetTier>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalog {
    pub version: Version,
    pub schools: Vec<School>,
    pub templates: Vec<Template>,
    pub sets: Vec<GearSet>,

    #[serde(default)]
    pub enchants: Vec<EnchantDef>,
    /// 五彩石候选（仅武器可插），loadout 里按 id 选择。
    #[serde(default)]
    pub wucai: Vec<WucaiDef>,
}

/// 五彩石：武器可插，不同组合给不同属性。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WucaiDef {
    pub id: String,
    pub name: String,
    pub stats: Stats,
}

/// 附魔：按部位给出可选列表，loadout 里按 id 选择。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnchantDef {
    pub slot: Slot,
    pub id: String,
    pub name: String,
    pub stats: Stats,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Loadout {
    pub school: String,
    pub revision: String,
    pub value_set: String,
    /// 裸装基础点数，不能传入已经含装备的总面板。
    #[serde(default)]
    pub base: Stats,
    /// 选择 profession-toml 从职业TOML读取；compose 对缺失值保留旧语义，显式 prepare 入口可迁移真实目录旧配装。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attribute_rules: Option<String>,
    pub choices: Vec<Choice>,
    /// 武器五彩石 id；未填则不加五彩石。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wucai: Option<String>,
    /// 每件装备选择的附魔 id；未填则该部位不加附魔。
    #[serde(default)]
    pub enchants: BTreeMap<Slot, String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActiveBonus {
    pub set: String,
    pub pieces: usize,
    pub threshold: usize,
    pub tier: Tier,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Composed {
    pub loadout: Loadout,
    pub profile: School,
    pub stats: Stats,
    /// 原始属性与派生面板分离，禁止将已经换算的结果再当作原始输入。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel: Option<crate::attributes::AttributePanel>,
    pub active_bonuses: Vec<ActiveBonus>,
    pub cooldowns: Vec<Cooldown>,
    pub warnings: Vec<String>,
    /// 各套装实际穿戴件数（同门派套装；跨门派装备不计）。
    #[serde(default)]
    pub set_counts: BTreeMap<String, usize>,
}
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bounds {
    pub min: Option<u32>,
    pub max: Option<u32>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Constraints {
    pub sources: Vec<Source>,
    pub allow_upgraded: bool,
    pub locked: Vec<Choice>,
    pub banned: Vec<Choice>,
    pub required_sources: BTreeMap<Slot, Source>,
    pub banned_sources: BTreeMap<Slot, Vec<Source>>,
    pub stats: BTreeMap<String, Bounds>,
    pub allow_cross_source_2plus2: bool,
    /// 必须凑齐的套装件数（set id → 最少件数），如竞技场四件套 { "jingji-armor": 4 }。
    #[serde(default)]
    pub required_sets: BTreeMap<String, usize>,
}
impl Default for Constraints {
    fn default() -> Self {
        Self {
            sources: vec![Source::Mingjian, Source::Weiwang, Source::Baowu],
            allow_upgraded: true,
            locked: vec![],
            banned: vec![],
            required_sources: BTreeMap::new(),
            banned_sources: BTreeMap::new(),
            stats: BTreeMap::new(),
            allow_cross_source_2plus2: true,
            required_sets: BTreeMap::new(),
        }
    }
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Objective {
    /// 指定技能 q 的非负加权和，不把技能池隐式当作一套连招。
    Expected { weights: BTreeMap<String, f64> },
    KillProbability {
        steps: Vec<jpcg_api::ComboStepDTO>,
        samples: u32,
        seed: u64,
        #[serde(default)]
        allow_unapplied_cd: bool,
    },
    /// 按时间轴连招（含奇穴/秘籍/DOT/引导/曲风/充能/flag）打分；player 由配装合成覆盖。
    Timeline {
        request: jpcg_api::TimelineRequestDTO,
        metric: TimelineMetric,
    },
}

/// 时间轴连招优化的目标指标。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimelineMetric {
    TotalDamage,
    WindowDps,
    KillProbability,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptimizeRequest {
    pub loadout: Loadout,
    pub config: jpcg_api::CalculateRequest,
    pub objective: Objective,
    #[serde(default)]
    pub constraints: Constraints,
    /// 枚举叶子上限，包含违反硬约束的组合；不虚报全局最优。
    pub max_combinations: u64,
    /// 计算后端 id（`cpu` / `wgpu:<n>`；空 = CPU）。
    #[serde(default)]
    pub compute: Option<String>,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Candidate {
    pub composed: Composed,
    /// 目标本身的数值；击杀率始终在 0..=1，不能混入总伤。
    pub score: f64,
    #[serde(default)]
    pub tie_break_damage: f64,
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Progress {
    pub visited: u64,
    pub evaluated: u64,
    pub combinations: u64,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizeResult {
    pub best: Option<Candidate>,
    pub baseline: Candidate,
    pub delta: Option<f64>,
    /// 有界搜索为目标值 vs 气血/御劲/化劲三维生存偏序；伤害专用联合搜索只含最佳项。
    pub pareto: Vec<Candidate>,
    pub progress: Progress,
    pub complete: bool,
    pub stop_reason: String,
    pub warnings: Vec<String>,
    /// 实际批量 MC 评分数（不含基线）。
    #[serde(default)]
    pub mc_evaluations: u64,
}

/// 神经网络实验的教师快照；固定装饰轴，只导出装备选择与同一评分器的 Top-K。
#[derive(Debug, Serialize, Deserialize)]
pub struct TeacherExport {
    pub schema: u32,
    pub request: OptimizeRequest,
    pub candidates: Vec<Vec<Template>>,
    /// 不含装备与套装奖励的固定属性，供神经实验构造动态约束状态。
    pub fixed_stats: Stats,
    /// 当前目录的套装奖励不含加速时，才能对加速使用线性安全上界。
    pub jiasu_is_additive: bool,
    pub result: OptimizeResult,
    pub top_k: Vec<Candidate>,
    /// 正式目标评分器的真实调用次数（含基线；缓存命中不重复计数）。
    pub engine_evaluations: u64,
}

/// 单配装的规则验证与正式目标评分。非法配装不调用目标引擎，也不伪造分数。
#[derive(Debug, Serialize, Deserialize)]
pub struct TeacherEvaluation {
    pub composed: Composed,
    pub feasible: bool,
    pub candidate: Option<Candidate>,
}

/// 桌面合成响应：保留完整配装元数据，伤害属性转换复用 player() 唯一实现。
#[derive(Debug, Serialize, Deserialize)]
pub struct Composition {
    pub composed: Composed,
    pub player: jpcg_api::PlayerConfigDTO,
}

/// 模型层进度，使 dynamic 壳无需链接计算引擎也可管理取消状态。
#[derive(Default)]
pub struct OptimizeProgress {
    pub visited: std::sync::atomic::AtomicU64,
    pub evaluated: std::sync::atomic::AtomicU64,
    pub total: std::sync::atomic::AtomicU64,
    pub cancel: std::sync::atomic::AtomicBool,
    pub done: std::sync::atomic::AtomicBool,
    pub mc_evaluations: std::sync::atomic::AtomicU64,
}
impl OptimizeProgress {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn percent(&self) -> u64 {
        use std::sync::atomic::Ordering;
        let total = self.total.load(Ordering::Relaxed).max(1);
        (self.visited.load(Ordering::Relaxed).saturating_mul(100) / total).min(100)
    }
    pub fn cancel(&self) {
        self.cancel
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct OptimizeJobStatus {
    pub progress: Progress,
    pub done: bool,
    pub result: Option<OptimizeResult>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OptimizeJobId {
    pub job_id: u64,
}
