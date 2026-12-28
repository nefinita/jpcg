//! 单目标 PVP。曲风按施放前快照，音域按每次命中判断。
//! 数值来源见 `data/skill-shots/README.md`，只在这里实现莫问专属机制。

use jpcg_combo::runtime::{Adjustment, EffectRequest, Effects, MechanismRuntime, SkillKey, Strike};

// 按 539 加速录像拟合，二、三层调息条起始进度约 0.38、0.57 秒。
const DUANSHUILIU_FRAMES_PER_STACK: u32 = 3;

#[derive(Default)]
pub struct Talents {
    enabled: bool,
    luanyu: bool,
    canlian: bool,
    wujinzang: bool,
    snow_until: f32,
    snow_stacks: u8,
    controlled_until: f32,
    jiang_until: f32,
    dongtian: bool,
    juexian: bool,
    ruyue: bool,
    zhaoxue_stacks: u8,
    zhaoxue_until: f32,
    duanshuiliu: bool,
    duanshuiliu_stacks: u8,
    duanshuiliu_until: f32,
    luming: bool,
    xiaozhu: bool,
    zuijian: bool,
    ningmei: bool,
    dongquan: bool,
    tingpai: bool,
    lingdong: bool,
    jingzhi: bool,
    yince: bool,
    xiangyi: bool,
    chaoran: bool,
    qiushuang: bool,
    haoqing: bool,
    shixiang: bool,
    liuyun: bool,
    biehe: bool,
    field_until: f32,
    qingxiao_until: f32,
    chaoran_haste_until: f32,
}

fn field_duration(id: u32) -> f32 {
    match id {
        14075 | 14154 | 14073 => 8.,
        14074 => 10.,
        _ => 0.,
    }
}

fn is_sword(id: u32) -> bool {
    matches!(id, 14449 | 25225 | 14451 | 14452 | 40291 | 29071 | 42529)
}

impl Talents {
    pub fn new<'a>(ids: impl Iterator<Item = &'a str>) -> Self {
        let mut t = Self::default();
        for id in ids {
            t.enabled = true;
            match id {
                "canlian" => t.canlian = true,
                "wujinzang" => t.wujinzang = true,
                "luanyu" => t.luanyu = true,
                "dongtian" => t.dongtian = true,
                "juexian" => t.juexian = true,
                "ruyue" => t.ruyue = true,
                "duanshuiliu" => t.duanshuiliu = true,
                "luming" => t.luming = true,
                "xiaozhu" => t.xiaozhu = true,
                "zuijian" => t.zuijian = true,
                "ningmei" => t.ningmei = true,
                "dongquan" | "dongquan-gong" => t.dongquan = true,
                "tingpai" => t.tingpai = true,
                "lingdong" => t.lingdong = true,
                "jingzhi" => t.jingzhi = true,
                "yince" => t.yince = true,
                "xiangyi" => t.xiangyi = true,
                "chaoran" => t.chaoran = true,
                "qiushuang" => t.qiushuang = true,
                "haoqing" => t.haoqing = true,
                "shixiang" => t.shixiang = true,
                "liuyun" => t.liuyun = true,
                "biehe" => t.biehe = true,
                _ => {}
            }
        }
        t
    }

    /// 超然检查的是两个主动招式的可用次数，不消耗已存在的增益。
    pub fn costs(&self, id: u32) -> &'static [SkillKey] {
        if self.chaoran && id == 14081 {
            &[(14229, 0), (14230, 0)]
        } else {
            &[]
        }
    }
    pub fn prohibited(&self, id: u32) -> bool {
        self.juexian && matches!(id, 14070 | 14069 | 14072 | 14230 | 14229 | 14232)
    }

    pub fn cross_form(&self, id: u32, form: &str) -> bool {
        self.juexian && form == "jian" && field_duration(id) > 0.
    }

    /// 太常律只能在高山的 12 秒主动效果期间使用。
    pub fn restriction<'a>(
        &self,
        id: u32,
        points: u8,
        mut buffs: impl Iterator<Item = &'a str>,
    ) -> Option<&'static str> {
        if !self.enabled {
            return None;
        }
        if self.prohibited(id) {
            return Some("绝弦无法施展曲套路主动招式");
        }
        if self.dongtian && id == 14299 && points < 3 {
            return Some("洞天需要 3 点曲风");
        }
        if id == 30564 && !buffs.any(|b| b == "gaoshan_active") {
            return Some("太常律需要高山流水主动效果");
        }
        None
    }
    pub fn hit_bonus(&self, id: u32, time: f32) -> u32 {
        if self.xiaozhu && id == 14451 && time < self.controlled_until {
            40
        } else {
            0
        }
    }
    pub fn switch_form(&self, id: u32) -> Option<String> {
        (self.luanyu && id == 14076).then(|| "jian".into())
    }

    pub fn ignore_defense_pct(&self) -> f32 {
        if self.canlian { 60. } else { 0. }
    }
    pub fn damage_pct(&self, form: &str, time: f32) -> f32 {
        let mut pct = if self.juexian && form == "jian" {
            15.
        } else {
            0.
        };
        if self.ningmei && time < self.qingxiao_until {
            pct += 15.;
        }
        pct
    }

    pub fn uncapped_haste(&self, time: f32) -> f32 {
        if self.chaoran && time < self.chaoran_haste_until {
            0.30
        } else {
            0.
        }
    }

    pub fn crit_damage_pct(&self, points: u8) -> f32 {
        if self.shixiang {
            2. * points as f32
        } else {
            0.
        }
    }

    /// 断水流在加速量化后直接减帧；其他技能不会打断已有层数。
    pub fn gcd_reduction_frames(&self, id: u32, start: f32) -> u32 {
        if self.duanshuiliu && id == 42529 && start < self.duanshuiliu_until {
            DUANSHUILIU_FRAMES_PER_STACK * u32::from(self.duanshuiliu_stacks)
        } else {
            0
        }
    }

    pub fn plays_note(&self, id: u32) -> bool {
        self.ruyue
            && !(self.dongtian && id == 14299)
            && matches!(id, 14064..=14068 | 14298 | 14299 | 30564)
    }

    /// 九衢闻曲与奇穴共同决定本次施放的资源和时序。
    pub fn adjustment(&self, id: u32, points: u8) -> Adjustment {
        let mut a = Adjustment::default();
        if !self.enabled {
            return a;
        }
        match id {
            14064 | 14298 => {
                if self.luming {
                    a.lock_secs = 0.5 * f32::from(points);
                    a.cast_time = Some(0.);
                    a.cooldown = Some(6.);
                    a.qifeng_cost = Some(points);
                    a.qifeng_gain = Some(0);
                } else if self.dongquan {
                    a.cast_time = Some(0.);
                    a.cooldown = Some(12.);
                    a.qifeng_cost = Some(0);
                    a.qifeng_gain = Some(3);
                } else {
                    let cost = if self.ruyue { points } else { points.min(1) };
                    a.qifeng_cost = Some(cost);
                    if points > 0 {
                        a.cast_time = Some(0.);
                    }
                    if self.ruyue {
                        a.qifeng_gain = Some(3);
                    }
                }
            }
            14299 if self.dongtian => a.qifeng_cost = Some(3),
            14451 => {
                if self.xiaozhu {
                    a.charges = Some(2);
                    a.recharge = Some(8.);
                    a.cooldown = Some(0.);
                }
                if self.zuijian {
                    a.cast_time = Some(3.);
                    a.channel_ticks = Some(6);
                }
            }
            14067 | 14299 if self.lingdong && !(self.dongtian && id == 14299) => {
                a.cast_time = Some(3.75);
                a.cooldown = Some(18.);
                a.channel_ticks = Some(6);
            }
            14081 if self.chaoran => {
                a.cooldown = Some(60.);
                a.cd_haste = Some(true);
            }
            _ => {}
        }
        if self.plays_note(id) {
            a.qifeng_gain = Some(3);
        } else if self.qiushuang && is_sword(id) {
            a.qifeng_gain = Some(a.qifeng_gain.unwrap_or(0).saturating_add(1));
        }
        a
    }

    /// 凌冬的六段依次增加 40%，第六段后自然结束并重置。
    pub fn channel_multiplier(&self, id: u32, index: u32) -> f32 {
        if self.lingdong
            && matches!(id, 14067 | 14299)
            && !(self.dongtian && id == 14299)
            && (1..=6).contains(&index)
        {
            1. + 0.4 * (index - 1) as f32
        } else {
            1.
        }
    }

    /// 按实际命中次序处理，削竹起手的额外一击也能消耗一层。
    pub fn direct_hit_times(&self, id: u32, start: f32, hit: f32, hits: u32) -> Vec<f32> {
        let count = if self.ruyue && is_sword(id) { hits } else { 0 };
        let first = u32::from(!(self.xiaozhu && id == 14451 && count > 0));
        (first..=count)
            .map(move |i| start + (hit - start) * i as f32 / hits as f32)
            .collect()
    }

    pub fn on_direct_hit(&mut self, time: f32) -> Option<(Strike, String, u8)> {
        if time >= self.zhaoxue_until || self.zhaoxue_stacks == 0 {
            return None;
        }
        self.zhaoxue_stacks -= 1;
        Some((
            Strike {
                time,
                name: "照雪".into(),
                ratio: None,
                refund: None,
                // 50 级面板攻击力 8867 时，单层照雪显示 2273 点。
                base: Some((0, 0, 2273. / 8867.)),
                ..Default::default()
            },
            "照雪触发·剩余".into(),
            self.zhaoxue_stacks,
        ))
    }

    pub fn needs_hit_order(&self) -> bool {
        self.ruyue
    }

    /// 持剑青霄飞羽的每次剑气视为剑·音，届时可能已有新音域。
    pub fn pulse(&self, time: f32, inside: Option<bool>) -> Vec<Strike> {
        let wave = Strike {
            time,
            name: "青霄飞羽·剑气".into(),
            ratio: None,
            refund: None,
            base: Some((320, 328, 2174. / 8438.)),
            ..Default::default()
        };
        let echo = (self.yince && inside.unwrap_or(time < self.field_until)).then(|| Strike {
            time,
            name: "音彻".into(),
            ratio: None,
            refund: Some(((14073, 0), 1.)),
            ..Default::default()
        });
        std::iter::once(wave).chain(echo).collect()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn effects(
        &mut self,
        id: u32,
        skill_name: &str,
        instrument: &str,
        start: f32,
        hit: f32,
        hits: u32,
        inside: Option<bool>,
        points: u8,
        spent: u8,
        curves_ready: bool,
        target_max_hp: u32,
    ) -> Effects {
        let mut out = Effects::default();
        if !self.enabled {
            return out;
        }
        if self.duanshuiliu && id == 42529 {
            if hit >= self.duanshuiliu_until {
                self.duanshuiliu_stacks = 0;
            }
            self.duanshuiliu_stacks = self.duanshuiliu_stacks.saturating_add(1).min(3);
            self.duanshuiliu_until = hit + 5.;
            out.buffs
                .push(("断水流·连续施法".into(), self.duanshuiliu_stacks));
        }
        let previous = (self.snow_until, self.snow_stacks);
        if self.snow_until <= start {
            self.snow_stacks = 0;
        }
        if id == 14230 {
            self.snow_until = self.snow_until.max(hit) + 5.;
            // 挂雪花本身不属于音套路，第一次强化从后续音招式开始。
        }
        if self.chaoran && id == 14081 && curves_ready {
            // 单目标完整琴影，8 秒各强化一次，约 13 秒结算。
            self.snow_until = self.snow_until.max(start) + 13.;
            self.snow_stacks = self.snow_stacks.saturating_add(9);
        }
        if id == 29071 {
            out.buffs.push(("不愧君·受疗降低 45%（12秒）".into(), 1));
        }
        if start < self.snow_until
            && matches!(id, 14064..=14068 | 14298 | 14299 | 30564)
            && !(self.dongtian && id == 14299)
        {
            let extra = if self.wujinzang && matches!(id, 14067 | 14299) {
                (1..=hits)
                    .filter(|&i| start + (hit - start) * i as f32 / (hits as f32) < self.snow_until)
                    .count() as u8
                    + u8::from(self.haoqing)
            } else {
                0
            };
            self.snow_stacks = self.snow_stacks.saturating_add(1 + extra).min(39);
            out.buffs
                .push(("阳春白雪·雪花强化".into(), self.snow_stacks));
        }
        if self.snow_until > start && previous != (self.snow_until, self.snow_stacks) {
            self.snow_stacks = self.snow_stacks.min(39);
            out.delayed = Some(Strike {
                time: self.snow_until,
                name: format!("阳春白雪·{}层", self.snow_stacks),
                ratio: Some(bloom_ratio(self.snow_stacks)),
                refund: None,
                base: Some((550, 590, 0.)),
                ..Default::default()
            });
        }
        let duration = field_duration(id);
        if id == 14074 {
            self.jiang_until = hit + duration;
        }
        if matches!(id, 14064 | 14298) && (points > 0 || self.dongquan || self.luming) {
            out.strikes.push(Strike {
                time: start,
                name: "九衢闻曲".into(),
                ratio: None,
                refund: None,
                ..Default::default()
            });
        }
        if duration > 0. {
            self.field_until = self.field_until.max(hit + duration);
        }
        if id == 14452 {
            self.controlled_until = self.controlled_until.max(hit + 2.);
        }
        if self.biehe && id == 14154 || self.dongquan && matches!(id, 14064 | 14298) {
            self.controlled_until = self.controlled_until.max(hit + 3.);
        }
        if id == 14076 && self.luanyu {
            if inside.unwrap_or(hit < self.field_until) {
                self.controlled_until = self.controlled_until.max(hit + 3.);
            }
        } else if id == 14076 {
            if self.ningmei {
                self.qingxiao_until = self.qingxiao_until.max(hit + 6.);
            }
            if instrument == "jian" {
                out.pulses.extend((1..=6).map(|second| hit + second as f32));
            }
        }
        if self.plays_note(id) && points > 0 {
            // 面板只给一层和九层，按九层的未取整均值线性插值。
            out.strikes.push(Strike {
                time: hit,
                name: format!("入月·{points}层"),
                ratio: Some((3238. * points as f32 / 9.).round() / 8438.),
                refund: None,
                source: Some("入月·9层".into()),
                ..Default::default()
            });
            if spent > 0 && matches!(id, 14064 | 14298) {
                if hit >= self.zhaoxue_until {
                    self.zhaoxue_stacks = 0;
                }
                self.zhaoxue_stacks = self.zhaoxue_stacks.saturating_add(spent).min(9);
                self.zhaoxue_until = hit + 60.;
                out.buffs.push(("照雪".into(), self.zhaoxue_stacks));
            }
        }
        if self.jingzhi && spent > 0 {
            for _ in 0..spent {
                out.strikes.push(Strike {
                    time: hit,
                    name: "净植".into(),
                    ratio: None,
                    refund: None,
                    ..Default::default()
                });
            }
            let absorb = u64::from(target_max_hp) * 175 * u64::from(spent) / 10000;
            let shield = if target_max_hp == 0 {
                "净植·治疗吸收（每层 1.75%，5秒）".into()
            } else {
                format!("净植·治疗吸收 {absorb}（5秒合计）")
            };
            out.buffs.push((shield, spent));
        }
        if self.yince && is_sword(id) {
            for i in 1..=hits {
                let time = if hits > 1 && hit > start {
                    start + (hit - start) * i as f32 / hits as f32
                } else {
                    hit
                };
                if inside.unwrap_or(time < self.field_until) {
                    out.strikes.push(Strike {
                        time,
                        name: "音彻".into(),
                        ratio: None,
                        refund: Some(((14073, 0), 1.)),
                        ..Default::default()
                    });
                }
            }
        }
        if self.yince && self.xiaozhu && id == 14451 && inside.unwrap_or(start < self.field_until) {
            out.strikes.push(Strike {
                time: start,
                name: "音彻".into(),
                ratio: None,
                refund: Some(((14073, 0), 1.)),
                ..Default::default()
            });
        }
        if self.xiangyi && id == 14081 {
            out.buffs.push(("孤影化双（15秒）".into(), 1));
            for (delay, name) in [(0., "相依·1段"), (4., "相依·2段")] {
                out.strikes.push(Strike {
                    time: start + delay,
                    name: name.into(),
                    ratio: None,
                    refund: None,
                    ..Default::default()
                });
            }
        }
        if self.luming && matches!(id, 14064 | 14298) {
            for index in 1..=points {
                out.strikes.push(Strike {
                    time: start + index as f32 * 0.5,
                    name: "鹿鸣".into(),
                    ratio: None,
                    refund: None,
                    ..Default::default()
                });
            }
        }
        if self.xiaozhu && id == 14451
            || self.haoqing && matches!(id, 14067 | 14299) && !(self.dongtian && id == 14299)
        {
            out.strikes.push(Strike {
                time: start,
                name: skill_name.into(),
                ratio: None,
                refund: None,
                ..Default::default()
            });
        }
        if self.tingpai && id == 14452 {
            if inside.unwrap_or(true) && hit < self.jiang_until {
                out.restore_charge = true;
            } else {
                out.refunds.push(((40291, 40293), 4.));
                out.refunds.push(((25225, 25225), 4.));
            }
        }
        if self.chaoran && id == 14081 {
            out.resets.push((14068, 14100));
            out.resets.push((14452, 14455));
            if curves_ready {
                out.buffs.push(("超然·琴影（8秒）".into(), 1));
                self.chaoran_haste_until = self.chaoran_haste_until.max(start + 8.);
            }
        }
        if self.liuyun && id == 40291 {
            out.refresh_dots.extend([(14065, 14311), (14066, 14312)]);
        }
        if id == 30564 || self.biehe && id == 14154 {
            out.dots.extend([(14065, 14311), (14066, 14312)]);
        }
        if self.dongquan && matches!(id, 14064 | 14298) {
            // 冻泉宫/变宫会额外施加商、角，并刷新目标身上已有来自商/角的持续。
            out.refresh_dots.extend([(14065, 14311), (14066, 14312)]);
        }
        out
    }
}

impl MechanismRuntime for Talents {
    fn costs(&self, id: u32) -> Vec<SkillKey> {
        Talents::costs(self, id).to_vec()
    }
    fn restriction(&self, id: u32, points: u8, buffs: Vec<String>) -> Option<String> {
        Talents::restriction(self, id, points, buffs.iter().map(String::as_str)).map(str::to_owned)
    }
    fn cross_form(&self, id: u32, form: &str) -> bool {
        Talents::cross_form(self, id, form)
    }
    fn hit_bonus(&self, id: u32, time: f32) -> u32 {
        Talents::hit_bonus(self, id, time)
    }
    fn switch_form(&self, id: u32) -> Option<String> {
        Talents::switch_form(self, id)
    }
    fn ignore_defense_pct(&self) -> f32 {
        Talents::ignore_defense_pct(self)
    }
    fn damage_pct(&self, form: &str, time: f32) -> f32 {
        Talents::damage_pct(self, form, time)
    }
    fn uncapped_haste(&self, time: f32) -> f32 {
        Talents::uncapped_haste(self, time)
    }
    fn crit_damage_pct(&self, points: u8) -> f32 {
        Talents::crit_damage_pct(self, points)
    }
    fn gcd_reduction_frames(&self, id: u32, start: f32) -> u32 {
        Talents::gcd_reduction_frames(self, id, start)
    }
    fn adjustment(&self, id: u32, points: u8) -> Adjustment {
        Talents::adjustment(self, id, points)
    }
    fn channel_multiplier(&self, id: u32, index: u32) -> f32 {
        Talents::channel_multiplier(self, id, index)
    }
    fn direct_hit_times(&self, id: u32, start: f32, hit: f32, hits: u32) -> Vec<f32> {
        Talents::direct_hit_times(self, id, start, hit, hits)
    }
    fn on_direct_hit(&mut self, time: f32) -> Option<(Strike, String, u8)> {
        Talents::on_direct_hit(self, time)
    }
    fn needs_hit_order(&self) -> bool {
        Talents::needs_hit_order(self)
    }
    fn pulse(&mut self, time: f32, inside: Option<bool>) -> Vec<Strike> {
        Talents::pulse(self, time, inside)
    }
    fn effects(&mut self, request: EffectRequest) -> Effects {
        Talents::effects(
            self,
            request.id,
            &request.skill_name,
            &request.instrument,
            request.start,
            request.hit,
            request.hits,
            request.inside,
            request.points,
            request.spent,
            request.curves_ready,
            request.target_max_hp,
        )
    }
}

pub fn passive(keys: &[SkillKey]) -> Option<&'static str> {
    keys.contains(&(45730, 0)).then_some("jiuqu")
}

// 魔盒莫问计算器（技能 45777）提供 40 档，等级 1 对应零层。
// 以本仓库 50 级零层面板 1304 / 8438 为基准，只取档位比例。
fn bloom_ratio(stacks: u8) -> f32 {
    let level = f32::from(stacks.min(39)) + 1.;
    let weight = 240. * level.min(10.) + 200. * (level - 10.).max(0.);
    1304. * weight / (240. * 8438.)
}

#[cfg(test)]
mod tests {
    #[test]
    fn dongquan_preserves_points_and_controls_for_three_seconds() {
        for (id, name) in [(14064, "宫"), (14298, "变宫")] {
            let mut t = super::Talents::new(["dongtian", "dongquan", "xiaozhu"].into_iter());
            let a = t.adjustment(id, 3);
            assert_eq!(a.qifeng_cost, Some(0));
            assert_eq!(a.qifeng_gain, Some(3));
            let effects = t.effects(id, name, "qin", 1., 1., 1, None, 3, 0, false, 100_000);
            assert_eq!(
                effects.refresh_dots,
                vec![(14065, 14311), (14066, 14312)],
                "{name} 应同时施加商、角"
            );
            assert!(effects.dots.is_empty(), "{name} 不应只补缺失持续");
            assert!(
                effects
                    .strikes
                    .iter()
                    .all(|s| s.name != "商" && s.name != "角"),
                "{name} 添加商、角不应产生直接伤害"
            );
            assert_eq!(t.hit_bonus(14451, 3.99), 40);
            assert_eq!(t.hit_bonus(14451, 4.), 0);
        }
    }

    #[test]
    fn zhaoxue_caps_refreshes_and_expires() {
        let mut t = super::Talents::new(["ruyue"].into_iter());
        for time in [1., 50.] {
            t.effects(
                14064, "宫", "qin", time, time, 1, None, 6, 6, false, 100_000,
            );
        }
        assert_eq!(t.zhaoxue_stacks, 9);
        let (_, _, ratio) = t
            .on_direct_hit(61.)
            .and_then(|(strike, _, _)| strike.base())
            .unwrap_or_default();
        assert_eq!((ratio * 8867.).round(), 2273.);
        assert_eq!(t.zhaoxue_stacks, 8);
        assert!(t.on_direct_hit(109.99).is_some());
        assert!(t.on_direct_hit(110.).is_none());
        t.effects(
            14064, "宫", "qin", 111., 111., 1, None, 3, 3, false, 100_000,
        );
        assert_eq!(t.zhaoxue_stacks, 3);
    }

    #[test]
    fn duanshuiliu_gcd_chain_caps_survives_other_skills_and_expires() {
        let mut t = super::Talents::new(["duanshuiliu"].into_iter());
        for (time, reduction, stacks) in
            [(0., 0, 1), (1., 3, 2), (2., 6, 3), (3., 9, 3), (4., 9, 3)]
        {
            assert_eq!(t.gcd_reduction_frames(42529, time), reduction);
            t.effects(
                42529,
                "断水流",
                "jian",
                time,
                time,
                3,
                None,
                0,
                0,
                false,
                100_000,
            );
            assert_eq!(t.duanshuiliu_stacks, stacks);
        }
        assert_eq!(t.gcd_reduction_frames(42529, 8.99), 9);
        assert_eq!(t.gcd_reduction_frames(42529, 9.), 0);
        t.effects(
            42529,
            "断水流",
            "jian",
            9.,
            9.,
            3,
            None,
            0,
            0,
            false,
            100_000,
        );
        t.effects(
            14449, "剑·宫", "jian", 10., 10., 1, None, 0, 0, false, 100_000,
        );
        assert_eq!(t.duanshuiliu_stacks, 1);
        assert_eq!(t.gcd_reduction_frames(42529, 10.01), 3);
        assert_eq!(t.gcd_reduction_frames(42529, 14.), 0);
    }

    #[test]
    fn bloom_coefficients() {
        for (stacks, weight) in [(0, 240.), (9, 2400.), (10, 2600.), (39, 8400.), (40, 8400.)] {
            assert!((super::bloom_ratio(stacks) * 8438. - 1304. * weight / 240.).abs() < 0.01);
        }
    }
}
