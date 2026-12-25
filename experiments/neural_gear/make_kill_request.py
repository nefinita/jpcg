"""从带日期的旧基准派生独立旧连招击杀率实验请求。

旧 GPUI 时间轴依赖应用层奇穴宿主；gear-teacher 不安装该宿主。这里把 cast 动作
转换为 shuxing.toml 中的完整技能快照，使用 jpcg_combo 旧连招入口。它不包含应用层
奇穴/秘籍/曲风机制，也不与旧 GPUI 时间轴基准数值混称。
"""
from pathlib import Path
import json
import tomllib

ROOT = Path(__file__).resolve().parents[2]
source = ROOT / "scripts/benchmarks/gear-full-20261117.json"
target = ROOT / "experiments/neural_gear/requests/kill-base.json"
request = json.loads(source.read_text(encoding="utf-8"))
simulation = request["objective"]["request"]
with (ROOT / "examples/jpcg_mowen/data/mowen/shuxing.toml").open("rb") as handle:
    skills = tomllib.load(handle)["skill"]
lookup = {(skill["skill_id"], skill.get("sub_id", 0)): skill for skill in skills}
steps = []
for action in simulation["actions"]:
    if action.get("kind") != "cast":
        continue
    key = (action["skill_id"], action.get("sub_id", 0))
    if key not in lookup:
        raise ValueError(f"旧连招请求缺少技能快照：{key}")
    steps.append({"skill": lookup[key], "overrides": None})
request["objective"] = {
    "kind": "kill_probability",
    "steps": steps,
    "samples": 50000,
    "seed": 12345,
    # 旧连招没有四件套 CD 应用接口；约束仍由 gear 验证，警告会随教师导出。
    "allow_unapplied_cd": True,
}
target.parent.mkdir(parents=True, exist_ok=True)
target.write_text(json.dumps(request, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
print(target)
