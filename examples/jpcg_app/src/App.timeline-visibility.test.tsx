import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import { defaultCockpit } from "./state/cockpit";
import * as api from "./api/commands";
import type { CombatBundleDTO, SkillPoolItemDTO, SkillResultDTO, ValueSetDTO } from "./types";
import { DEFAULT_COEFFICIENT, STORAGE_KEYS } from "./utils/constants";
vi.mock("./api/commands");
vi.mock("./components/ForumPage", () => ({ default: () => <div>论坛</div> }));
vi.mock("./components/SkillEditorPage", () => ({ default: () => <div>编辑器</div> }));
const valueSet: ValueSetDTO = { id: "live", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT };
const result = (q: number): SkillResultDTO[] => [{ skill_name: "测试技", y: 1, b: 2, i: 3, n: q, h: q, q, dot_jumps: [], has_critical_strike: false, zhenshishanghai: 0, lost_hp_zhenshishanghai: 0 }];
let root: Root; let host: HTMLDivElement;
beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true }); vi.resetAllMocks(); localStorage.clear();
  host = document.createElement("div"); document.body.appendChild(host); root = createRoot(host);
  vi.mocked(api.gearCatalog).mockRejectedValue(new Error("not available"));
  const { loadouts, ...legacy } = defaultCockpit();
  localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 1, data: { ...legacy, mode: "manual" } }));
  vi.mocked(api.listProfessions).mockResolvedValue([]); vi.mocked(api.loadProfessionConfig).mockResolvedValue(null);
  vi.mocked(api.getModuleVersions).mockResolvedValue({ app: "test", core: "test", combo: "test", update: "test", const: "test" });
  vi.mocked(api.listValueSets).mockResolvedValue([valueSet]); vi.mocked(api.resolveValueSet).mockResolvedValue(valueSet);
  vi.mocked(api.calculateDamage).mockResolvedValue(result(100));
});
afterEach(async () => { await act(async () => root.unmount()); host.remove(); });
async function mount() { await act(async () => root.render(<App />)); }
function numberInput(name: string) { return [...host.querySelectorAll("label")].find((l) => l.textContent === name)!.parentElement!.querySelector("input")!; }
async function edit(name: string, value: string) {
  await act(async () => { const input = numberInput(name); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, value); input.dispatchEvent(new Event("input", { bubbles: true })); });
}

const skill: SkillPoolItemDTO = { skill_name: "测试技", skill_id: 1, sub_id: 0, base_damage1: 10, base_damage2: 20, atk_xishu: 1, watk_xishu: 0, hit_up: 0, huixin_up: 0, huixiao_up: 0, wushifangyu: 0, wushihuajin: 0, dot_flag: 0, has_critical_strike: false, lost_hp_zhenshishanghai: 0 };
const bundle: CombatBundleDTO = {
  skills: [skill],
  combat: {
    meta: { profession: "mowen", version: "test", note: "", miji_per_skill_cap: 0, mixed_qixue_cap: 0, mixed_slot_from: 7 },
    form: [], qifeng: [], skill_combat: [], buff: [], miji: [], qixue: [],
  },
};
beforeEach(() => {
  vi.mocked(api.loadCombatBundle).mockResolvedValue(bundle);
  vi.mocked(api.listComboPresets).mockResolvedValue([]);
  vi.mocked(api.calculateTimeline).mockResolvedValue({ events: [], steps: [], total_damage: 123456, window_dps: 411, skipped_actions: 0 });
});
async function navigate(title: string) {
  const button = host.querySelector<HTMLButtonElement>(`button[title="${title}"]`);
  expect(button).not.toBeNull();
  await act(async () => button!.click());
}
async function addSkill() {
  const button = host.querySelector<HTMLButtonElement>('button[data-skill-name="测试技"]');
  expect(button).not.toBeNull();
  await act(async () => button!.click());
}
async function advance(ms: number) {
  await act(async () => { await vi.advanceTimersByTimeAsync(ms); });
}

it("离开排轴器取消待执行模拟，共享结果跨页复用且属性变化只算一次", async () => {
  vi.useFakeTimers();
  try {
    await mount();
    await navigate("排轴器");
    await addSkill();
    await navigate("技能编辑");
    await advance(400);
    expect(api.calculateTimeline).not.toHaveBeenCalled();

    await navigate("计算");
    await advance(400);
    expect(api.calculateTimeline).toHaveBeenCalledTimes(1);
    vi.mocked(api.calculateTimeline).mockClear();
    await edit("基础攻击", "456");
    await advance(400);
    expect(api.calculateTimeline).toHaveBeenCalledTimes(1);
    expect(api.calculateTimeline).toHaveBeenLastCalledWith(expect.objectContaining({
      player: expect.objectContaining({ jichu_gongji: 456 }),
    }));

    vi.mocked(api.calculateTimeline).mockClear();
    await navigate("排轴器");
    await advance(400);
    expect(api.calculateTimeline).not.toHaveBeenCalled();
    expect(host.textContent).toContain("123,456");
    expect(host.textContent).toContain("测试技");
  } finally { vi.useRealTimers(); }
});

it("排轴器与计算页切换时保留同一在途请求并共享结果", async () => {
  vi.useFakeTimers();
  try {
    let resolveTimeline!: (value: Awaited<ReturnType<typeof api.calculateTimeline>>) => void;
    vi.mocked(api.calculateTimeline).mockReturnValueOnce(new Promise((resolve) => { resolveTimeline = resolve; }));
    await mount();
    await navigate("排轴器");
    await addSkill();
    await advance(150);
    expect(api.calculateTimeline).toHaveBeenCalledTimes(1);

    await navigate("计算");
    await advance(400);
    expect(api.calculateTimeline).toHaveBeenCalledTimes(1);
    await act(async () => resolveTimeline({ events: [], steps: [], total_damage: 654321, window_dps: 2181, skipped_actions: 0 }));
    expect(host.querySelector('[aria-label="连招结果"]')?.textContent).toContain("654,321");

    await navigate("排轴器");
    await advance(400);
    expect(api.calculateTimeline).toHaveBeenCalledTimes(1);
    expect(host.textContent).toContain("654,321");
  } finally { vi.useRealTimers(); }
});

it("离开排轴器后，迟到的战斗配置加载不会提交尚未发出的模拟", async () => {
  vi.useFakeTimers();
  try {
    await mount();
    await navigate("排轴器");
    let resolveBundle!: (value: CombatBundleDTO) => void;
    vi.mocked(api.loadCombatBundle).mockImplementationOnce(() => new Promise((resolve) => { resolveBundle = resolve; }));
    await addSkill();
    await advance(400);
    expect(resolveBundle).toBeDefined();
    expect(api.calculateTimeline).not.toHaveBeenCalled();

    await navigate("技能编辑");
    await act(async () => resolveBundle(bundle));
    expect(api.calculateTimeline).not.toHaveBeenCalled();
  } finally { vi.useRealTimers(); }
});
