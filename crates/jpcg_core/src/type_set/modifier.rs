// ============================================================================
// modifier —— 技能秘籍 / 奇穴（#92 时序引擎）
//
// 设计口径（见 issue #92）：
//   - 秘籍：挂在**默认技能**上的修正项。激活后直接参与该技能伤害/时间计算，
//     不新增「同名技能 + jihuoqixue」重复条目。
//   - 奇穴：激活后把默认技能**替换**为独立的奇穴技能条目（`replacement`），
//     并可附带修正项；替换后技能名/ID 取 replacement 自身。
//   - 数据全部**手工填入**（`*.manual.toml` 或 data/manual/），
//     由 json-to-toml 全量重生成数据时只合并不覆盖。
//   - `Skilltype::jihuoqixue` 字段仅为旧数据兼容保留，新数据不再使用。
// ============================================================================

use serde::{Deserialize, Serialize};

use crate::type_set::skilltype::Skilltype;

/// 单条技能修正项（作用在 Skilltype 上）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillModifier {
    /// 基础伤害 +N（加在 base_damage1/base_damage2 上）
    BaseDamageAdd(u32),
    /// 基础伤害 ×(1 + v/100)（负值 = 降低）
    BaseDamageMul(f32),
    /// 攻击系数 +v（直接相加）
    AtkXishuAdd(f32),
    /// 增伤 +v 个百分点
    HitUpAdd(u32),
    /// 会心率 +v 个百分点
    HuixinUpAdd(u32),
    /// 会心效果 +v 个百分点
    HuixiaoUpAdd(u32),
    /// 无视防御 +v（1024 制）
    WushifangyuAdd(u32),
    /// 读条时长 ×(1 + v/100)（负值 = 缩短）
    CastTimeMul(f32),
    /// 读条时长 +v 秒（负值 = 缩短；用于秘籍的定值减读条）
    CastTimeAdd(f32),
    /// 调息时间 ×(1 + v/100)（负值 = 缩短）
    CooldownMul(f32),
    /// Dot 持续时长 ×(1 + v/100)
    DotDurationMul(f32),
    /// Dot 每跳间隔 ×(1 + v/100)
    DotIntervalMul(f32),
    /// 调息时间 +v 秒（用于 base 为 0、需额外定死调息的奇穴/秘籍）
    CooldownAdd(f32),
    /// Dot 跳数 +v（按 interval 折算到持续时间）
    DotTicksAdd(i32),
    /// Dot 每跳伤害递增比例 +v（如殊曲 +0.12 = 每跳 +12%）
    DotUpAdd(f32),
}

impl SkillModifier {
    /// 就地修改技能
    pub fn apply(&self, skill: &mut Skilltype) {
        match *self {
            SkillModifier::BaseDamageAdd(v) => {
                skill.base_damage1 = skill.base_damage1.saturating_add(v);
                skill.base_damage2 = skill.base_damage2.saturating_add(v);
            }
            SkillModifier::BaseDamageMul(v) => {
                let k = 1.0 + v / 100.0;
                skill.base_damage1 = ((skill.base_damage1 as f32) * k) as u32;
                skill.base_damage2 = ((skill.base_damage2 as f32) * k) as u32;
            }
            SkillModifier::AtkXishuAdd(v) => skill.atk_xishu += v,
            SkillModifier::HitUpAdd(v) => skill.hit_up = skill.hit_up.saturating_add(v),
            SkillModifier::HuixinUpAdd(v) => skill.huixin_up = skill.huixin_up.saturating_add(v),
            SkillModifier::HuixiaoUpAdd(v) => skill.huixiao_up = skill.huixiao_up.saturating_add(v),
            SkillModifier::WushifangyuAdd(v) => {
                skill.wushifangyu = skill.wushifangyu.saturating_add(v)
            }
            SkillModifier::CastTimeMul(v) => {
                skill.cast_time = (skill.cast_time * (1.0 + v / 100.0)).max(0.0)
            }
            SkillModifier::CastTimeAdd(v) => skill.cast_time = (skill.cast_time + v).max(0.0),
            SkillModifier::CooldownMul(v) => {
                skill.cooldown = (skill.cooldown * (1.0 + v / 100.0)).max(0.0)
            }
            SkillModifier::DotDurationMul(v) => {
                skill.dot_duration = (skill.dot_duration * (1.0 + v / 100.0)).max(0.0)
            }
            SkillModifier::DotIntervalMul(v) => {
                skill.dot_interval = (skill.dot_interval * (1.0 + v / 100.0)).max(0.0)
            }
            SkillModifier::CooldownAdd(v) => {
                skill.cooldown = (skill.cooldown + v).max(0.0);
            }
            SkillModifier::DotTicksAdd(v) => {
                if skill.dot_interval > 0.0 {
                    skill.dot_duration =
                        (skill.dot_duration + v as f32 * skill.dot_interval).max(0.0);
                }
            }
            SkillModifier::DotUpAdd(v) => {
                skill.dot_up = (skill.dot_up + v).max(0.0);
            }
        }
    }
}

/// 秘籍定义（多条秘籍可同时挂在同一技能上，全部生效即同时累加）
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct MijiDef {
    /// 唯一 id
    pub id: String,
    /// 秘籍名称（如「<技能名>·人偶图绝章」）
    pub name: String,
    /// 所属技能 id
    pub skill_id: u32,
    /// 所属子技能 id（0 = 不限）
    pub sub_id: u32,
    /// 共享作用的技能列表 `[[skill_id, sub_id], ...]`（sub_id=0 不限）。
    /// 非空时优先于 skill_id/sub_id，用于「基础技能 + 变体（变宫/变徵）」共享秘籍。
    pub applies_to: Vec<(u32, u32)>,
    /// 修正项列表
    pub modifiers: Vec<SkillModifier>,
}

impl MijiDef {
    /// 是否作用于给定 (skill_id, sub_id)。
    /// `applies_to` 非空时按共享列表匹配（基础技能 + 变体），否则回退 skill_id/sub_id。
    pub fn targets_skill(&self, skill_id: u32, sub_id: u32) -> bool {
        if !self.applies_to.is_empty() {
            return self
                .applies_to
                .iter()
                .any(|(id, sub)| *id == skill_id && (*sub == 0 || *sub == sub_id));
        }
        self.skill_id == skill_id && (self.sub_id == 0 || self.sub_id == sub_id)
    }

    /// 是否作用于给定技能
    pub fn targets(&self, skill: &Skilltype) -> bool {
        self.targets_skill(skill.skill_id, skill.sub_id)
    }
}

/// 奇穴的运行时钩子（第 3 层：触发/资源类）
///
/// 只建模能直接换算成「伤害」的钩子；护盾/位移等非伤害效果暂不入模型。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QixueHook {
    /// 由技能模块执行的资源与触发机制。
    Technique(String),
    /// 施放命中时追加固定伤害；`per_qifeng_spent` 为真时按本次消耗的曲风点数额外累加
    FlatDamageOnCast {
        damage: f32,
        #[serde(default)]
        per_qifeng_spent: bool,
    },
    /// 每点当前曲风使本次伤害提高 pct%
    DamagePctPerQifeng { pct: f32 },
    /// 该技能每次 DOT 跳，使 targets 指定技能的「下一跳」立刻生效（提前，不补跳）
    AccelerateDot { targets: Vec<(u32, u32)> },
}

/// 奇穴定义（把默认技能替换为奇穴技能条目）
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct QixueDef {
    /// 唯一 id
    pub id: String,
    /// 奇穴名称
    pub name: String,
    /// 奇穴槽位（1~N，仅展示/约束用）
    pub slot: u8,
    /// 被替换的默认技能 id
    pub replaces_skill_id: u32,
    /// 被替换的子技能 id（0 = 不限）
    pub replaces_sub_id: u32,
    /// 作用技能列表（(skill_id, sub_id)；空 = 用 replaces_skill_id/replaces_sub_id）
    pub applies_to: Vec<(u32, u32)>,
    /// 该奇穴解锁的技能（(skill_id, sub_id)；配合技能条目的 jihuoqixue 门控）
    pub grants_skills: Vec<(u32, u32)>,
    #[serde(default)]
    pub requires_qixue: Option<String>,
    /// 替换后的独立技能条目（None = 不替换，仅施加 modifiers）
    pub replacement: Option<Skilltype>,
    /// 附加修正项（作用于替换后技能；无 replacement 时作用于默认技能）
    pub modifiers: Vec<SkillModifier>,
    /// 运行时钩子（第 3 层）
    pub hooks: Vec<QixueHook>,
    /// 暂不建模（PvE/待补数据），仅登记名称与槽位
    pub shelved: bool,
}

impl QixueDef {
    /// 是否替换/修改给定技能
    pub fn targets(&self, skill: &Skilltype) -> bool {
        if !self.applies_to.is_empty() {
            return self
                .applies_to
                .iter()
                .any(|(id, sub)| *id == skill.skill_id && (*sub == 0 || *sub == skill.sub_id));
        }
        self.replaces_skill_id == skill.skill_id
            && (self.replaces_sub_id == 0 || self.replaces_sub_id == skill.sub_id)
    }
}

/// 对技能应用一串修正项（返回新技能，原技能不变）
pub fn apply_modifiers(skill: &Skilltype, modifiers: &[SkillModifier]) -> Skilltype {
    let mut out = skill.clone();
    for m in modifiers {
        m.apply(&mut out);
    }
    out
}

/// 按已激活的秘籍 / 奇穴解析出实际参与计算的技能条目。
///
/// 规则：
/// 1. 先按激活的奇穴做替换（同技能多处命中时以列表中靠后者为准）；
/// 2. 再累加所有命中秘籍的修正项，以及奇穴自身的修正项（作用于替换后技能）。
pub fn resolve_skill(
    skill: &Skilltype,
    active_miji: &[&MijiDef],
    active_qixue: &[&QixueDef],
) -> Skilltype {
    let mut resolved = skill.clone();
    for q in active_qixue {
        if let (true, Some(rep)) = (q.targets(skill), q.replacement.as_ref()) {
            resolved = rep.clone();
        }
    }
    let mut modifiers: Vec<SkillModifier> = Vec::new();
    for m in active_miji {
        if m.targets(skill) {
            modifiers.extend(m.modifiers.iter().cloned());
        }
    }
    for q in active_qixue {
        if q.targets(skill) {
            modifiers.extend(q.modifiers.iter().cloned());
        }
    }
    apply_modifiers(&resolved, &modifiers)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill() -> Skilltype {
        Skilltype {
            skill_name: "测试".into(),
            skill_id: 100,
            base_damage1: 100,
            base_damage2: 100,
            atk_xishu: 1.0,
            cast_time: 2.0,
            ..Default::default()
        }
    }

    #[test]
    fn miji_applies_to_shares_between_base_and_variant() {
        let shared = MijiDef {
            id: "m".into(),
            skill_id: 100,
            sub_id: 1,
            applies_to: vec![(100, 1), (200, 2)],
            modifiers: vec![
                SkillModifier::BaseDamageAdd(20),
                SkillModifier::CastTimeMul(-10.0),
            ],
            ..Default::default()
        };
        assert!(shared.targets_skill(100, 1), "基础技能命中");
        assert!(shared.targets_skill(200, 2), "变体命中");
        assert!(!shared.targets_skill(100, 2), "同 id 不同 sub 不命中");
        for (skill_id, sub_id) in [(100, 1), (200, 2)] {
            let input = Skilltype {
                skill_id,
                sub_id,
                ..skill()
            };
            let out = resolve_skill(&input, &[&shared], &[]);
            assert_eq!(out.base_damage1, 120);
            assert_eq!(out.base_damage2, 120);
            assert!((out.cast_time - 1.8).abs() < 1e-6);
        }
        let plain = MijiDef {
            skill_id: 100,
            sub_id: 0,
            ..Default::default()
        };
        assert!(
            plain.targets_skill(100, 9),
            "空 applies_to 回退 skill_id/sub_id"
        );
        assert!(!plain.targets_skill(101, 0));
    }

    #[test]
    fn miji_modifiers_apply_without_adding_new_skill() {
        let miji = MijiDef {
            id: "m1".into(),
            name: "秘籍".into(),
            skill_id: 100,
            sub_id: 0,
            applies_to: Vec::new(),
            modifiers: vec![
                SkillModifier::BaseDamageAdd(20),
                SkillModifier::CastTimeMul(-10.0),
            ],
        };
        let out = resolve_skill(&skill(), &[&miji], &[]);
        assert_eq!(out.base_damage1, 120);
        assert_eq!(out.base_damage2, 120);
        assert!((out.cast_time - 1.8).abs() < 1e-6);
        assert_eq!(out.skill_name, "测试");
    }

    #[test]
    fn qixue_replaces_skill_entry() {
        let rep = Skilltype {
            skill_name: "奇穴版".into(),
            skill_id: 200,
            base_damage1: 300,
            base_damage2: 300,
            ..Default::default()
        };
        let qixue = QixueDef {
            id: "q1".into(),
            name: "奇穴".into(),
            slot: 1,
            replaces_skill_id: 100,
            replaces_sub_id: 0,
            applies_to: Vec::new(),
            grants_skills: Vec::new(),
            requires_qixue: None,
            hooks: Vec::new(),
            shelved: false,
            replacement: Some(rep),
            modifiers: vec![SkillModifier::HitUpAdd(10)],
        };
        let out = resolve_skill(&skill(), &[], &[&qixue]);
        assert_eq!(out.skill_name, "奇穴版");
        assert_eq!(out.skill_id, 200);
        assert_eq!(out.base_damage1, 300);
        assert_eq!(out.hit_up, 10);
    }
}
