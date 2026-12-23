export interface PlayerConfigDTO {
  jcsx: string;
  jichu_shuxing: number;
  jichu_gongji: number;
  huixin_dengji: number;
  huixin_xiaoguo: number;
  pofang_dengji: number;
  wuqi_shanghai: number;
  zuizhong_gongji?: number;
  /** 加速等级（#92 时序引擎；0=无加速） */
  jiasu_dengji?: number;
  /** 配装引擎已换算的额外攻击；缺失时沿用手动属性换算。 */
  zhuanhua_gongji?: number | null;
}

export interface HostileConfigDTO {
  waigong_fangyu: number;
  neigong_fangyu: number;
  yujin_dengji: number;
  huajin_dengji: number;
  jianshang_bili: number;
  target_hp: number;
  /** 目标最大血量（追加真伤斩杀线基座）；0 = 未提供，回退 target_hp 满血模型 */
  max_hp: number;
  /** 目标当前血量（连招初始血量）；0 或 > max_hp = 满血 */
  current_hp: number;
}

export interface BuffConfigDTO {
  base_atk_pct: number;
  huixin_pct: number;
  huixiao_pct: number;
  pofang_pct: number;
  wushi_fangyu_pct: number;
  shanghai_pct: number;
  mode_is_point: boolean;
}

export interface CoefficientConfigDTO {
  pofang_xishu: number;
  huixin_xishu: number;
  huixiao_xishu: number;
  /** 御劲 → 目标会心率减免分母 */
  yujin_xishu: number;
  /** 御劲 → 目标会心伤害减免分母 */
  yuhui_xishu: number;
  huajin_xishu: number;
  fangyu_xishu: number;
  pvp_global_jianshang: number;
  /** 加速等级系数（加速率 = 加速等级 / 系数 / 100；0 = 不启用） */
  jiasu_xishu?: number;
}

export interface XinfaConfigDTO {
  profession: string;
  xinfa_name: string;
  xinfa_nom: string;
  atk_up: number;
  pofang_up: number;
  huixin_up: number;
  /** 门派基础公共 CD（秒；0/缺失 = 1.5） */
  gcd_base?: number;
}

export interface CalculateRequest {
  player: PlayerConfigDTO;
  hostile: HostileConfigDTO;
  xinfa_config: XinfaConfigDTO;
  buff: BuffConfigDTO;
  coefficient: CoefficientConfigDTO;
  /** 数值集 id（null/缺省 = 默认值集；见 data/values/index.toml） */
  value_set?: string | null;
}

/** 数值集信息（对应 data/values/index.toml 条目） */
export interface ValueSetDTO {
  id: string;
  name: string;
  level: number;
  is_default: boolean;
  /** "data"（本地 data/values）或 "builtin"（内置兜底） */
  source: string;
  available: boolean;
  /** 快照可用时的换算常数（用于 seed「系数设置」） */
  coefficient: CoefficientConfigDTO | null;
}

export interface SkillResultDTO {
  skill_name: string;
  y: number;
  b: number;
  i: number;
  n: number;
  h: number;
  q: number;
  dot_jumps: number[];
  has_critical_strike: boolean;
  zhenshishanghai: number;
  lost_hp_zhenshishanghai: number;
}

export interface SkillPoolItemDTO {
  skill_name: string;
  skill_id: number;
  sub_id: number;
  base_damage1: number;
  base_damage2: number;
  atk_xishu: number;
  watk_xishu: number;
  hit_up: number;
  huixin_up: number;
  huixiao_up: number;
  wushifangyu: number;
  wushihuajin: number;
  dot_flag: number;
  has_critical_strike: boolean;
  lost_hp_zhenshishanghai: number;
  // #92 时序字段（可选；旧数据缺失 = 默认值）
  cast_time?: number;
  gcd_kind?: number;
  cooldown?: number;
  charges?: number;
  recharge?: number;
  cd_haste?: boolean;
  channel?: boolean;
  buff_id?: string | null;
  gcd_base?: number;
  gcd_group?: number;
  dot_interval?: number;
  dot_duration?: number;
}

export interface StepOverrideDTO {
  base_damage_override: number | null;
  atk_xishu_override: number | null;
  jianshang_bili_override: number | null;
  wushihuajin_override: number | null;
  extra_atk_pct: number | null;
  gain_override: number | null;
  extra_crit_pct: number | null;
  extra_crit_dmg_pct: number | null;
}

export interface ComboStepDTO {
  skill: SkillPoolItemDTO;
  overrides: StepOverrideDTO | null;
}

/** 排轴器序列项：技能步 或 计算开始/结束标记 */
export type SequenceItem =
  | { kind: "skill"; skill: SkillPoolItemDTO; overrides: StepOverrideDTO | null }
  | { kind: "flag"; flag: "start" | "end" };

export interface ComboPresetDTO {
  flags?: { position: number; start: boolean }[];
  name: string;
  steps: ComboStepDTO[];
}

export interface UpdateCheckResult {
  current_app_version: string | null;
  latest_app_version: string | null;
  has_app_update: boolean;
  current_data_version: string | null;
  latest_data_version: string | null;
  has_data_update: boolean;
  data_files_to_update: string[];
  has_modules_update: boolean;
  modules_version: string | null;
  modules_files_to_update: ModulesFileEntry[];
}

export interface ModulesFileEntry {
  name: string;
  hash: string;
  hash_type: string;
  size: number;
}

export interface ModuleVersions {
  core: string;
  update: string;
  const: string;
  combo: string;
  app: string;
}

export interface UpdateProgressEvent {
  stage: string;
  message: string;
  progress: number;
  file: string;
}

export interface XinfaSummaryDTO {
  value: string;
  label: string;
  nom: string;
  version_label: string | null;
}

export interface ForumFileInfo {
  name: string;
  size: number;
  modified: string;
}

export interface XinfaEntry {
  value: string;
  label: string;
  icon: string;
  default?: boolean;
}

export interface SkillEditorItemDTO {
  skill_name: string;
  skill_id: number;
  sub_id: number;
  group: number;
  weapon_request: number;
  design_effect: number;
  kind_type: number;
  cast_mode: number;
  guaranteed_hit: boolean;
  has_critical_strike: boolean;
  effect_type: number;
  jihuoqixue: string;
  base_damage1: number;
  base_damage2: number;
  atk_xishu: number;
  watk_xishu: number;
  hit_up: number;
  huixin_up: number;
  huixiao_up: number;
  wushifangyu: number;
  wushihuajin: number;
  wushijianshang: number;
  zhenshishanghai: number;
  lost_hp_zhenshishanghai: number;
  dot_flag: number;
  dot_interval: number;
  dot_duration: number;
  dot_up: number;
}

export interface VersionInfoDTO {
  level: number;
  season: number;
  modified: number;
}

export interface SkillEditorDataDTO {
  xinfa: {
    profession: string;
    xinfa_name: string;
    xinfa_nom: string;
    atk_up: number;
    pofang_up: number;
    huixin_up: number;
  };
  version: VersionInfoDTO | null;
  skills: SkillEditorItemDTO[];
}

export interface SkillDerivativeDTO {
  skill_name: string;
  derivative: number;
}

export interface DerivativeEntryDTO {
  attr_name: string;
  attr_id: string;
  current_value: number;
  total_derivative: number;
  per_skill: SkillDerivativeDTO[];
}

export interface CritVsPofangDTO {
  better: string;
  huixin_total: number;
  pofang_total: number;
}

export interface TopAttrDTO {
  attr_name: string;
  attr_id: string;
  total_derivative: number;
}

export interface OptimizeRecommendationDTO {
  crit_vs_pofang: CritVsPofangDTO;
  top3: TopAttrDTO[];
}

export interface DerivativesOutputDTO {
  derivatives: DerivativeEntryDTO[];
  recommendation: OptimizeRecommendationDTO;
}

export interface FormData {
  xinfa: string;
  player: Record<string, number | string>;
  hostile: Record<string, number | string>;
  xinfa_config: {
    profession: string;
    xinfa_name: string;
    xinfa_nom: string;
    atk_up: number;
    pofang_up: number;
    huixin_up: number;
  };
  buff: Record<string, number | string | boolean>;
  coefficient: Record<string, number | string>;
  /** 选中的数值集 id（null/缺省 = 默认值集） */
  value_set?: string | null;
}

// ============ #92 战斗时序（时间轴） ============

export type SkillKeyDTO = [number, number];

export interface FormDefDTO {
  id: string;
  name: string;
  gcd_base: number;
  initial: boolean;
  skills: SkillKeyDTO[];
}

export interface OnCastDTO {
  switch_instrument: string | null;
  switch_qifeng: string | null;
  gcd_lanes: string[];
  lock_skills: SkillKeyDTO[];
}

export interface SkillCombatDTO {
  skill_id: number;
  sub_id: number;
  requires_instrument: string | null;
  requires_qifeng: string | null;
  /** 激活该技能所需的奇穴 id/名称（空 = 不需要奇穴） */
  jihuoqixue?: string | null;
  /** 后端解析出的门控奇穴 qixue id */
  jihuoqixue_id?: string | null;
  /** 后端配对好的秘籍 id 列表 */
  miji_ids?: string[];
  gcd_lane: string;
  on_cast: OnCastDTO;
  cast_time: number | null;
  gcd_base: number | null;
  gcd_kind: number | null;
  cooldown: number | null;
  charges: number | null;
  recharge: number | null;
  cd_haste: boolean | null;
  channel: boolean | null;
  channel_ticks?: number | null;
  buff_id: string | null;
}

export type BuffEffectDTO =
  | { base_atk_pct: number }
  | { huixin_pct: number }
  | { huixiao_pct: number }
  | { pofang_pct: number }
  | { wushi_fangyu_pct: number }
  | { shanghai_pct: number }
  | { jiasu_pct: number };

export interface TimedBuffDefDTO {
  id: string;
  name: string;
  duration: number;
  max_stacks: number;
  refresh: boolean;
  ignore_cap: boolean;
  effects: BuffEffectDTO[];
}

export interface CombatMetaDTO {
  profession: string;
  version: string;
  note: string;
  /** 形态 id → 显示名，由后端职业数据下发 */
  qifeng_names?: Record<string, string>;
  miji_per_skill_cap?: number;
  mixed_qixue_cap?: number;
  mixed_slot_from?: number;
}

export type SkillModifierDTO =
  | { base_damage_add: number }
  | { base_damage_mul: number }
  | { atk_xishu_add: number }
  | { hit_up_add: number }
  | { huixin_up_add: number }
  | { huixiao_up_add: number }
  | { wushifangyu_add: number }
  | { cast_time_mul: number }
  | { cast_time_add: number }
  | { cooldown_mul: number }
  | { dot_duration_mul: number }
  | { dot_interval_mul: number }
  | { cooldown_add: number }
  | { dot_ticks_add: number }
  | { dot_up_add: number };

export interface MijiDefDTO {
  id: string;
  name: string;
  skill_id?: number;
  sub_id?: number;
  modifiers?: SkillModifierDTO[];
  /** 后端生成的效果文案（前端只渲染） */
  effects?: string[];
}

export interface QixueDefDTO {
  id: string;
  name: string;
  slot: number;
  /** 引擎暂未建模（仅记录选择，不参与计算） */
  shelved?: boolean;
  /** 后端算好的显示分组（第一重~第六重 / 混选） */
  group_label?: string;
  /** 同组一起开关的多个 id（如冻泉 + 冻泉·宫） */
  group_ids?: string[];
}

export interface CombatDataDTO {
  meta: CombatMetaDTO;
  form: FormDefDTO[];
  /** 形态 id 列表；显示名见 meta.qifeng_names */
  qifeng: string[];
  skill_combat: SkillCombatDTO[];
  buff: TimedBuffDefDTO[];
  miji: MijiDefDTO[];
  qixue: QixueDefDTO[];
}

export interface CombatBundleDTO {
  skills: SkillPoolItemDTO[];
  combat: CombatDataDTO;
}

export type TimelineActionDTO =
  | { kind: "cast"; skill_id: number; sub_id: number; skill_name?: string; overrides?: StepOverrideDTO | null }
  | { kind: "switch_form"; form: string }
  | { kind: "flag"; flag: "start" | "end" };

export interface TimelineRequestDTO {
  skills: SkillPoolItemDTO[];
  forms: FormDefDTO[];
  timed_buffs: TimedBuffDefDTO[];
  actions: TimelineActionDTO[];
  window: number;
  player: PlayerConfigDTO;
  hostile: HostileConfigDTO;
  xinfa: XinfaConfigDTO;
  buff: BuffConfigDTO;
  coeff: CoefficientConfigDTO;
  value_set?: string | null;
  combat?: CombatDataDTO | null;
  initial_instrument?: string | null;
  initial_qifeng?: string;
  /** 激活的秘籍 id 列表 */
  miji?: string[];
  /** 应用层已解析的运行时技术 id */
  techniques?: string[];
  /** 激活的奇穴 id 列表 */
  qixue?: string[];
  /** 击杀率蒙特卡洛样本数（0 = 纯确定性） */
  samples?: number;
  seed?: number | null;
}

// 与 Rust `TimelineEventKindDTO` 的 #[serde(tag = "kind")] 内部标签形状一致：
// 真实 JSON 形如 { "kind": "cast", "skill_name": ..., "damage": ..., "hit_time": ... }
export type TimelineEventKindDTO =
  | { kind: "cast"; skill_name: string; damage: number; hit_time: number; start_time?: number; gcd_secs?: number; gcd_ready_at?: number }
  | { kind: "channel_tick"; skill_name: string; index: number; damage: number }
  | { kind: "dot_tick"; skill_name: string; index: number; damage: number; advanced?: boolean }
  | { kind: "form_switch"; from: string; to: string }
  | { kind: "qifeng_switch"; from: string; to: string }
  | { kind: "buff_gain"; buff_id: string; stacks: number };

export interface TimelineEventDTO {
  time: number;
  kind: TimelineEventKindDTO;
  /** 后端算好的累计伤害 */
  cumulative?: number;
}

export interface TimelineStepSwitchDTO {
  switch_kind: "form" | "qifeng";
  from: string;
  to: string;
  time: number;
}

export interface TimelineStepDTO {
  time: number | null;
  gcd_secs: number;
  gcd_ready_at: number;
  legal: boolean;
  instrument: string;
  qifeng: string;
  /** 本动作对应的技能名（计算开始/结束、器形切换为说明文字） */
  skill_name?: string | null;
  skipped_reason: string;
  required_instrument?: string | null;
  required_qifeng?: string | null;
  switches: TimelineStepSwitchDTO[];
}

export interface TimelineResultDTO {
  events: TimelineEventDTO[];
  steps?: TimelineStepDTO[];
  total_damage: number;
  window_dps: number;
  skipped_actions: number;
  final_instrument?: string;
  final_qifeng?: string;
  /** 窗口内击杀概率 0..1 */
  final_kill_prob?: number;
  /** 累计击杀概率曲线：[动作序号, 概率] */
  kill_prob_curve?: [number, number][];
  /** 有效测量窗口起止（缺省已折算：开始=0，结束=最后一个动作 / 最后一个技能的 DOT 尾） */
  kill_start?: number | null;
  kill_end?: number | null;
}

/** 后端属性面板结果：百分数单位，10 表示 10%。 */
export interface PanelStatsDTO { huixin_pct: number; pofang_pct: number; jianshang_pct: number }
