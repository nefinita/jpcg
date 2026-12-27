# v2.2 自研心法接入指南

官方只维护莫问。欢迎社区开发者[向本仓库提交其他职业前端](../CONTRIBUTING.md#社区职业前端)，也可以在本地维护自有心法数据。v2.2 的 Tauri 客户端可以读取多个心法目录。你可以只做单技能计算，确认结果后再加排轴和配装。需要 AI 协助时，可使用[分阶段提示词](profession-ai-prompts.md)。

## 先跑一个独立心法

在 v2.2 源码根目录用 Rust 工具链运行。示例把[合成技能](examples/community/demo/shuxing.toml)、[时序](examples/community/demo/combat.toml)和现有值集复制到临时目录。它不需要莫问文件，也不写日常存档。

**macOS 和 Linux**

```sh
root=$(mktemp -d) &&
  cp -R data/values docs/examples/community/demo "$root/" &&
  JPCG_DATA_DIR="$root" cargo run --locked -p jpcg_combo --example check_profession -- demo live-50 900001 0
```

**Windows PowerShell**

```powershell
$root = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString()))
Copy-Item -Recurse -Path data/values,docs/examples/community/demo -Destination $root.FullName
$previous = $env:JPCG_DATA_DIR
try {
    $env:JPCG_DATA_DIR = $root.FullName
    cargo run --locked -p jpcg_combo --example check_profession -- demo live-50 900001 0
} finally {
    $env:JPCG_DATA_DIR = $previous
}
```

输出应包含“单技能 1 条”和“示例一击 排轴成功”。最后四项参数依次为心法 ID、值集 ID、技能 ID、子 ID。省略最后两项时取第一条技能。把 `live-50` 换成 `live-130` 应当失败。换成自己的心法时，先选一招初始状态可施放的技能。

[检查程序](../crates/jpcg_combo/examples/check_profession.rs)调用真实 Rust 接口，检查心法可见、值集来源和等级正确、单技能结果非空、排轴执行了一次且没有跳过动作。它使用基础攻击 1000、默认目标和 30 秒窗口，仅验证接入。要验证实际伤害，仍需用同面板、同目标和同增益的游戏记录比对。

## 换成自己的数据

在临时根目录中，与 `values/` 并排创建自己的心法目录，例如 `my-school/`。保持数据根独立，备份原始资料和用户配置。已有客户端可从设置了 `JPCG_DATA_DIR` 的终端启动实际可执行文件，重启后在心法列表中确认名称和等级。只运行 Vite 时会使用模拟数据。

| 相对数据根的路径 | 用途 |
| --- | --- |
| `values/index.toml` 和索引指定的快照 | 复制同版本的整个 `data/values/`。保留原值集，按实测等级选择 |
| `my-school/shuxing.toml` | 心法、版本、技能和可选属性规则 |
| `my-school/combat.toml` | 可选的时序与机制。缺失时没有额外的时序覆盖 |
| `my-school/gear/` | 可选的独立配装目录。未完成时使用手动属性 |

心法 ID 是目录名，长度 1 至 128，只用 ASCII 字母、数字、连字符或下划线。以下划线开头的目录不参与列表。避免与 `mowen`、`values` 及旧布局目录重名。改名时同步更新 `combat.toml` 的 `meta.profession` 和配装引用。

指定 `JPCG_DATA_DIR` 时，心法读取限定在该根。未指定时，macOS 应用依次查找 `~/Library/Application Support/com.qinthirteen.jpcg/data`、应用内 `Contents/Resources/data` 和可执行文件旁的 `data`，其他平台使用可执行文件旁的 `data`。这一设置只控制数据根，另用独立工作目录测试用户存档。

**升级时先核对等级。** 同一根内先读 `<id>/shuxing.toml`，再读旧版 `shuxing/<id>.toml`，然后才查下一根。用户目录的旧 130 级文件会优先于随包 50 级文件。高优先级文件解析失败时，列表记录错误并隐藏该项，严格读取会报错。备份后把旧文件移至测试根外，重启核对版本。旧文件名保留完整 ID，例如 `shuxing/demo_50.toml` 与 `shuxing/demo_130.toml` 可分别选择，不会合并成不存在的 `demo`。技能编辑器保存到新布局，不能靠修改等级标签迁移数值。

## TOML 字段与校准

1. **先录入一招。** 在 `[version]` 写 `level`、`season` 和 `modified`（YYYYMMDD）。在 `[xinfa]` 写 `xinfa_name`、`xinfa_nom`、`atk_up`、`pofang_up`、`huixin_up`、`gcd_base`。在 `[[skill]]` 填 `skill_name` 和唯一的 `(skill_id, sub_id)`。同名变体分开录入，保留 `999999` 给“停手”。核对 `base_damage1/2` 的伤害区间。`atk_xishu` 用倍率，`watk_xishu` 用百分数，`wushifangyu` 用 1024 制。`dot_flag = 1` 表示持续伤害，`has_critical_strike = true` 表示无质。部分字段缺失会取默认值，拼写错误可能被忽略，须逐项核对读回结果。详见[技能定义](../crates/jpcg_core/src/type_set/skilltype.rs)。
2. **再加时序。** `[meta]` 中明确填写 `profession`、`version`、`miji_per_skill_cap`、`mixed_qixue_cap` 和 `mixed_slot_from`。`[[skill_combat]]` 用同一对 ID 关联技能。`cast_time`、`cooldown`、`gcd_base` 单位为秒，读条与公共调息按每秒 16 帧量化。`gcd_kind` 取 0 为普通、1 为不占用、2 为固定。逐一检查 `form`、`buff`、`miji`、`qixue` 的引用和触发条件。时序结构会拒绝未知字段。若新资源或叠层行为超出[现有结构](../crates/jpcg_core/src/type_set/combat.rs)，单独记录缺口，不要套用曲风行为或添加按心法名称判断的公式。
3. **最后加配装。** 先校准 `[attributes]` 的主属性、伤害类型、气血倍率与逐条转换取整，记录 `source`。用[属性说明](attribute-engine.md)和[合成结构示例](examples/profession-attributes-50.toml)核对字段，示例的系数与值集 ID 不能直接用于实测。按[配装契约](../crates/jpcg_gear/README.md)建立自己的模板、套装、门派、覆盖、附魔和五彩石文件。核对目录版本、来源、等级、值集、12 槽选择和游戏面板。缺少属性规则时不要借用莫问的规则。

更多录入要求见[数据指南](../data/AGENTS.md)。保存每一项的来源、采集日期、游戏版本和适用条件。对外分发前核实数据使用权限。

## 程序接口

[类型定义](../crates/jpcg_api/src/lib.rs)与[Tauri 调用封装](../examples/jpcg_app/src/api/commands.ts)给出完整字段。表中的 FFI 输入是 JSON，方法名通过调用参数单独传入。Tauri 的 `{req}` 包装只用于桌面命令。

| 操作 | Tauri 命令与参数 | 动态库方法与输入 | 应检查的返回值 |
| --- | --- | --- | --- |
| 列表 | `list_professions_cmd` | core `list_professions`，`{}` | `value` 为目录 ID，核对 `label`、`nom`、`version_label` |
| 技能 | `load_skill_data`、`load_skill_pool`，`{profession}` | core 同名方法，`{"profession":"demo"}` | 编辑数据用 `xinfa`、`version`、`skills`，技能池另含停手 |
| 值集 | `resolve_value_set_cmd`，`{valueSet}` | core `resolve_value_set`，`{"value_set":"live-50"}` | 核对 `id`、`level`、`available` 和 `source="data"`，使用返回的 `coefficient` |
| 单技能 | `calculate_damage`，`{req}` | core `calculate`，直接传 `CalculateRequest` | `SkillResultDTO` 数组 |
| 战斗定义 | `load_combat_bundle`，`{profession}` | combo `load_combat_with_skills`，`{"profession":"demo"}` | `skills` 与 `combat` |
| 排轴 | `calculate_timeline_cmd`，`{req}` | combo `calculate_timeline`，直接传 `TimelineRequestDTO` | `steps`、`skipped_actions`、`total_damage` |
| 配装 | `gear_catalog`、`prepare_gear_loadout`、`compose_gear` | gear `catalog`、`prepare_loadout`、`compose` | 依次检查目录、合法配装和合成面板，见[请求解析](../crates/jpcg_gear/src/host.rs) |

单技能传 `player`、`hostile`、`buff`、`xinfa_config`、`coefficient` 和 `value_set`。`player.jcsx` 保持字符串。排轴将心法和系数字段改为 `xinfa`、`coeff`，补上 `skills: []`、`window: 30`、`samples: 0` 和 `actions`。示例动作是 `{"kind":"cast","skill_id":900001,"sub_id":0}`。本机内核从心法目录重新读取技能，不能靠请求注入新技能。

跨语言调用参考 [Python 示例](../examples/python_demo/jpcg_demo.py)和[双库回归](../scripts/test-values-dynamic.py)。先确认 ABI 版本为 1，再用 `jpcg_handle_create` 创建句柄，通过 `jpcg_call` 调用，失败时读取 `jpcg_last_error`。使用同一库的 `jpcg_free_string` 释放返回字符串，退出时调用 `jpcg_handle_free`。combo 使用独立的 `jpcg_combo_` 前缀和句柄。
