//! 莫问技能时序定义及战斗内奇穴触发。
pub mod talents;
use jpcg_api::{SkillCombatDTO as Def, SkillKeyDTO as Key};

pub const MODULE: &str = "mowen_v1";
const SHANG: Key = (14065, 14311);
const JUE: Key = (14066, 14312);

trait Skill {
    fn define(self) -> Def;
}

fn base((skill_id, sub_id): Key, instrument: &str) -> Def {
    Def {
        skill_id,
        sub_id,
        requires_instrument: Some(instrument.into()),
        ..Default::default()
    }
}

fn instant(key: Key, cooldown: f32) -> Def {
    Def {
        cast_time: Some(0.),
        cooldown: Some(cooldown),
        ..base(key, "qin")
    }
}

enum Yin {
    Gong,
    BianGong,
    Shang,
    Zhi,
    BianZhi,
    Jue,
    Yu,
}
impl Skill for Yin {
    fn define(self) -> Def {
        use Yin::*;
        match self {
            Gong | BianGong => {
                let variant = matches!(self, BianGong);
                let key = if variant {
                    (14298, 18860)
                } else {
                    (14064, 14474)
                };
                Def {
                    cast_time: Some(1.75),
                    requires_qifeng: variant.then(|| "gaoshan".into()),
                    ..instant(key, 0.)
                }
            }
            Zhi | BianZhi => {
                let variant = matches!(self, BianZhi);
                let key = if variant {
                    (14299, 18859)
                } else {
                    (14067, 14227)
                };
                Def {
                    cast_time: Some(2.8125),
                    channel: Some(true),
                    channel_ticks: Some(3),
                    requires_qifeng: variant.then(|| "gaoshan".into()),
                    ..instant(key, 0.)
                }
            }
            Shang | Jue => {
                // 旧 50 级样本每跳分别为 750 / 8438 和 731 / 8438，保留原精度。
                let (key, ratio) = if matches!(self, Shang) {
                    (SHANG, 0.088884)
                } else {
                    (JUE, 0.086632)
                };
                Def {
                    dot_interval: Some(3.),
                    dot_duration: Some(18.),
                    dot_tick_base1: Some(1),
                    dot_tick_base2: Some(1),
                    dot_tick_xishu: Some(ratio),
                    ..instant(key, 0.)
                }
            }
            Yu => {
                let mut skill = Def {
                    qifeng_gain: Some(1),
                    charges: Some(3),
                    recharge: Some(6.),
                    cd_haste: Some(true),
                    ..base((14068, 14100), "qin")
                };
                skill.on_cast.advance_dot_targets = vec![SHANG, JUE];
                skill.on_cast.advance_dot_ticks = 2;
                skill
            }
        }
    }
}

struct Qu(Key, &'static str);
impl Skill for Qu {
    fn define(self) -> Def {
        let mut skill = instant(self.0, 3.);
        skill.gcd_kind = Some(1);
        skill.on_cast.switch_qifeng = Some(self.1.into());
        skill
    }
}

enum Jian {
    Qingjue,
    Hui,
    Normal,
    Charge(Key, u8, f32),
    Strike,
    Channel,
}
impl Skill for Jian {
    fn define(self) -> Def {
        use Jian::*;
        let sword = |key| base(key, "jian");
        match self {
            Qingjue | Hui => {
                let enter = matches!(self, Qingjue);
                let mut skill = if enter {
                    instant((14083, 0), 60.)
                } else {
                    Def {
                        cast_time: Some(0.),
                        cooldown: Some(0.),
                        ..sword((14522, 0))
                    }
                };
                skill.on_cast.switch_instrument = Some(if enter { "jian" } else { "qin" }.into());
                skill
            }
            Normal => Def {
                cast_time: Some(0.),
                cooldown: Some(0.),
                ..sword((14449, 18656))
            },
            Charge(key, n, seconds) => Def {
                charges: Some(n),
                recharge: Some(seconds),
                cd_haste: Some(false),
                ..sword(key)
            },
            Strike => Def {
                channel: Some(true),
                channel_ticks: Some(4),
                cast_time: Some(2.),
                cooldown: Some(11.),
                cd_haste: Some(false),
                ..sword((14451, 0))
            },
            Channel => Def {
                cast_time: Some(3.),
                channel: Some(true),
                cooldown: Some(20.),
                cd_haste: Some(false),
                ..sword((40291, 40293))
            },
        }
    }
}

struct Qixue(&'static str, Def);
impl Skill for Qixue {
    fn define(self) -> Def {
        Def {
            jihuoqixue: Some(self.0.into()),
            ..self.1
        }
    }
}

/// 顺序沿用原技能选择列表。未覆盖的字段由基础技能表提供。
pub fn skills() -> Vec<Def> {
    use Yin::*;
    let mut list: Vec<_> = [Gong, BianGong, Shang, Zhi, BianZhi, Jue, Yu]
        .map(Skill::define)
        .into();
    list.extend([14230, 14229, 14232].map(|id| instant((id, 0), 0.)));
    list.push(Def {
        requires_instrument: None,
        cast_time: Some(1.),
        ..instant((14076, 0), 40.)
    });
    list.extend([14075, 14074, 14154, 14073].map(|id| instant((id, 0), 70.)));
    list.push(Def {
        cast_time: Some(0.),
        charges: Some(1),
        recharge: Some(28.),
        ..base((14082, 15076), "qin")
    });
    list.push(instant((14081, 0), 150.));
    list.extend(
        [
            Jian::Qingjue,
            Jian::Hui,
            Jian::Normal,
            Jian::Charge((25225, 25225), 2, 20.),
            Jian::Strike,
            Jian::Charge((14452, 14455), 1, 16.),
            Jian::Channel,
        ]
        .map(Skill::define),
    );
    list.extend(
        [
            Qixue(
                "chongqiuming",
                Def {
                    requires_instrument: None,
                    ..instant((14093, 41871), 25.)
                },
            ),
            Qixue("bukuijun", instant((29071, 29077), 20.)),
            Qixue(
                "duanshuiliu",
                Def {
                    cast_time: Some(0.),
                    charges: Some(5),
                    recharge: Some(8.),
                    cd_haste: Some(false),
                    ..base((42529, 41903), "qin")
                },
            ),
            Qixue("zhanchangjing", instant((36489, 0), 0.)),
            Qixue("taichanglv", instant((30564, 0), 0.)),
        ]
        .map(Skill::define),
    );
    list.extend(
        [
            Qu((14070, 14494), "yangchun"),
            Qu((14069, 0), "gaoshan"),
            Qu((14072, 0), "pingsha"),
        ]
        .map(Skill::define),
    );
    for skill in &mut list {
        match skill.skill_id {
            // 三秒调息的切曲只改变曲目，主动效果由独立的曲技能触发。
            14229 => {
                skill.buff_id = Some("gaoshan_active".into());
                skill.on_cast.switch_qifeng = Some("gaoshan".into());
                skill.cooldown = Some(45.);
                skill.gcd_kind = Some(1);
            }
            14230 => {
                skill.buff_id = Some("yangchun_active".into());
                skill.charges = Some(2);
                skill.recharge = Some(24.);
                skill.gcd_kind = Some(1);
                skill.on_cast.switch_qifeng = Some("yangchun".into());
            }
            14072 => skill.cast_time = Some(2.5),
            14232 => {
                skill.cast_time = Some(2.5);
                skill.cooldown = Some(90.);
                skill.gcd_kind = Some(1);
                skill.on_cast.switch_qifeng = Some("pingsha".into());
            }
            30564 => {
                skill.cast_time = Some(2.25);
                skill.channel = Some(true);
                skill.channel_ticks = Some(3);
            }
            42529 => {
                skill.requires_instrument = None;
                skill.on_cast.switch_instrument = Some("jian".into());
                // 截图没有给出三次命中的间隔；先保留同刻三段，不编造加速档位时长。
                skill.cast_time = Some(0.);
                skill.channel = Some(true);
                skill.channel_ticks = Some(3);
            }
            _ => {}
        }
    }
    list
}
