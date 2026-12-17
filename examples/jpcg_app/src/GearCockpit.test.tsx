import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import App from "./App";
import * as api from "./api/commands";
import { fixture } from "./test/gear-fixture";
import { defaultComboDraft, defaultCockpit } from "./state/cockpit";
import { STORAGE_KEYS, DEFAULT_COEFFICIENT } from "./utils/constants";
import type { GearComposition, GearLoadout } from "./types/gear";
import type { SkillResultDTO } from "./types";
import { PROFESSION_ATTRIBUTE_RULES, gearInputKey } from "./state/gear";
vi.mock("./api/commands");
vi.mock("./components/ForumPage", () => ({ default: () => <div>论坛</div> }));
vi.mock("./components/ComboPage", () => ({ default: ({ draft, onDraftChange }: any) => <button onClick={() => onDraftChange((previous: any) => ({ ...previous, sequence: [...previous.sequence, previous.sequence[0]] }))}>追加连招</button> }));
vi.mock("./components/OptimizePage", () => ({ default: () => <div>导数</div> }));
vi.mock("./components/SkillEditorPage", () => ({ default: () => <div>编辑器</div> }));
const result = (q: number): SkillResultDTO[] => [{ skill_name: "测试", y: 1, b: 1, i: 1, n: q, h: q, q, dot_jumps: [], has_critical_strike: false, zhenshishanghai: 0, lost_hp_zhenshishanghai: 0 }];
let host: HTMLDivElement; let root: Root;
const wait = async (ms = 180) => { await act(async () => { await new Promise((resolve) => setTimeout(resolve, ms)); }); };
async function render() { await act(async () => root.render(<App />)); }
async function click(text: string, scope: ParentNode = host) { const button = [...scope.querySelectorAll<HTMLButtonElement>("button")].find((b) => b.textContent === text)!; expect(button, text).toBeDefined(); await act(async () => button.click()); }
function section(name: string) { return host.querySelector(`[aria-label="${name}"]`)!; }
function saved() { return JSON.parse(localStorage.getItem(STORAGE_KEYS.cockpit)!).data; }
beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true }); vi.resetAllMocks(); localStorage.clear();
  const state = defaultCockpit(); state.form.value_set = "live-130"; state.manualReady = true;
  state.loadouts.mowen = fixture.cases[0].composed.loadout;
  localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 2, data: state }));
  vi.mocked(api.gearCatalog).mockResolvedValue(fixture.catalog);
  vi.mocked(api.prepareGearLoadout).mockImplementation(async (_profession, loadout) => loadout ?? fixture.cases[0].composed.loadout);
  vi.mocked(api.composeGear).mockImplementation(async (loadout) => ({ ...fixture.cases[loadout.choices.find((c) => c.slot === "jie1")?.variant === 2 ? 1 : 0], composed: { ...fixture.cases[0].composed, loadout } }));
  vi.mocked(api.calculateDamage).mockResolvedValue(result(100));
  vi.mocked(api.listProfessions).mockResolvedValue([]); vi.mocked(api.loadProfessionConfig).mockResolvedValue(null);
  vi.mocked(api.getModuleVersions).mockResolvedValue({ app: "test", core: "test", combo: "test", update: "test", const: "test" });
  vi.mocked(api.loadCombatBundle).mockResolvedValue({ skills: [], combat: { meta: { profession: "mowen", version: "test", note: "" }, form: [], qifeng: [], skill_combat: [], buff: [], miji: [], qixue: [] } } as never);
  vi.mocked(api.listValueSets).mockResolvedValue([{ id: "live-130", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT }]);
  vi.mocked(api.resolveValueSet).mockImplementation(async (id) => ({ id: id ?? "live-130", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT }));
  host = document.createElement("div"); document.body.appendChild(host); root = createRoot(host);
});
afterEach(async () => { await act(async () => root.unmount()); host.remove(); });
it("12 槽按真实目录展示，改配装防抖自动合成/计算，切模式保留手动属性", async () => {
  await render(); await click("配装驱动"); await wait(); expect(api.calculateDamage).toHaveBeenCalledTimes(1); expect(host.querySelectorAll("article")).toHaveLength(12);
  expect(host.textContent).toContain("合成测试样例"); expect(api.composeGear).toHaveBeenCalledTimes(1);
  await click("手动属性");
  const input = [...host.querySelectorAll("label")].find((l) => l.textContent === "基础攻击")!.parentElement!.querySelector("input")!;
  await act(async () => { Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(input, "456"); input.dispatchEvent(new Event("input", { bubbles: true })); });
  await click("配装驱动"); await wait();
  const count = vi.mocked(api.composeGear).mock.calls.length;
  await click("威望 · 基础 · 属性套2", section("戒指一"));
  expect(api.composeGear).toHaveBeenCalledTimes(count); await wait(); expect(api.composeGear).toHaveBeenCalledTimes(count + 1);
  expect(saved().loadouts.mowen.choices.find((c: { slot: string }) => c.slot === "jie1").variant).toBe(2);
  await click("手动属性"); expect(input.isConnected).toBe(false);
  expect(saved().form.player.jichu_gongji).toBe(456);
});
it("配装基准包含选择与上下文，恢复后结果不被自动重算覆盖；重启无需重复计算", async () => {
  await render(); await wait(); await click("钉住基准");
  await click("威望 · 基础 · 属性套2", section("戒指一")); vi.mocked(api.calculateDamage).mockResolvedValue(result(150)); await wait();
  expect(host.textContent).toContain("+50 / +50.0%");
  await click("恢复基准"); await wait(); expect(host.textContent).toContain("+0 / +0.0%");
  expect(saved().loadouts.mowen.choices.find((c: { slot: string }) => c.slot === "jie1").variant).toBe(1);
  const count = vi.mocked(api.composeGear).mock.calls.length;
  await act(async () => root.unmount()); root = createRoot(host); await render(); await wait();
  expect(api.composeGear).toHaveBeenCalledTimes(count); expect(host.textContent).toContain("+0 / +0.0%");
});
it("迟到合成响应不覆盖较新的配装；版本/值集不匹配不会计算", async () => {
  let resolve!: (value: GearComposition) => void;
  vi.mocked(api.composeGear).mockReturnValueOnce(new Promise((done) => { resolve = done; }));
  await render(); await wait(); await click("威望 · 基础 · 属性套2", section("戒指一")); await wait();
  await act(async () => resolve(fixture.cases[0])); expect(api.calculateDamage).toHaveBeenCalledTimes(1);
  expect(saved().calculation.loadout.choices.find((c: { slot: string }) => c.slot === "jie1").variant).toBe(2);
  await act(async () => root.unmount()); root = createRoot(host);
  const state = saved(); state.loadouts.mowen.revision = "old"; localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 2, data: state }));
  const calls = vi.mocked(api.composeGear).mock.calls.length;
  await render(); await wait(); expect(api.composeGear).toHaveBeenCalledTimes(calls); expect(host.textContent).toContain("保存的配装与当前模板版本不一致");
});
it("合成失败显示错误且保留上次结果，TOML 导入调用宿主后再改变配装", async () => {
  await render(); await wait();
  vi.mocked(api.composeGear).mockRejectedValue(new Error("数据损坏"));
  await click("威望 · 基础 · 属性套2", section("戒指一")); await wait();
  expect(host.textContent).toContain("数据损坏"); expect(saved().calculation.results[0].q).toBe(100);
  vi.mocked(api.importGear).mockResolvedValue(fixture.cases[0]);
  const file = new File(["contract"], "loadout.toml"); Object.defineProperty(file, "text", { value: async () => "contract" });
  const input = host.querySelector<HTMLInputElement>('input[type="file"]')!;
  Object.defineProperty(input, "files", { value: [file] });
  await act(async () => input.dispatchEvent(new Event("change", { bubbles: true })));
  expect(api.importGear).toHaveBeenCalledWith("contract");
  expect(saved().loadouts.mowen.choices).toEqual(fixture.cases[0].composed.loadout.choices);
});

it("连招由共享入口按当前页计算；跨页复用结果，钉住恢复连招草稿与击杀率", async () => {
  const draft = defaultComboDraft();
  draft.sequence = [{ kind: "skill", skill: { skill_name: "测试连招", skill_id: 1, sub_id: 0, base_damage1: 1, base_damage2: 1, atk_xishu: 1, watk_xishu: 0, hit_up: 0, huixin_up: 0, huixiao_up: 0, wushifangyu: 0, wushihuajin: 0, dot_flag: 0, has_critical_strike: false, lost_hp_zhenshishanghai: 0 }, overrides: null }];
  localStorage.setItem(`${STORAGE_KEYS.comboDraft}:mowen`, JSON.stringify({ version: 1, data: draft }));
  vi.mocked(api.calculateTimeline).mockResolvedValue({ events: [], steps: [], total_damage: 10000, window_dps: 0, skipped_actions: 0, final_kill_prob: .5, kill_prob_curve: [] });
  await render(); await wait(); await wait();
  expect(section("连招结果").textContent).toContain("击杀率 50.0%"); await click("钉住基准");
  await act(async () => host.querySelector<HTMLButtonElement>('button[title="排轴器"]')!.click());
  vi.mocked(api.calculateTimeline).mockResolvedValue({ events: [], steps: [], total_damage: 12000, window_dps: 0, skipped_actions: 0, final_kill_prob: .8, kill_prob_curve: [] });
  await click("追加连招"); await wait(); expect(api.calculateTimeline).toHaveBeenCalledTimes(2);
  await act(async () => host.querySelector<HTMLButtonElement>('button[title="计算"]')!.click()); await wait();
  expect(section("连招结果").textContent).toContain("Δ +30.0 个百分点");
  const count = vi.mocked(api.calculateTimeline).mock.calls.length;
  await click("恢复基准"); await wait();
  expect(section("连招结果").textContent).toContain("击杀率 50.0%");
  expect(api.calculateTimeline).toHaveBeenCalledTimes(count);
  expect(JSON.parse(localStorage.getItem(`${STORAGE_KEYS.comboDraft}:mowen`)!).data.sequence).toHaveLength(1);
});

it("实际解析回退到其他值集时不提交配装计算", async () => {
  vi.mocked(api.resolveValueSet).mockResolvedValue({ id: "fallback", name: "回退", level: 130, is_default: true, available: true, source: "builtin", coefficient: DEFAULT_COEFFICIENT });
  await render(); await wait(); expect(api.composeGear).not.toHaveBeenCalled();
  await click("使用模板数值集 live-130"); expect(host.textContent).toContain("模板对应数值集不可用");
  expect(api.calculateDamage).not.toHaveBeenCalled();
});

it("真实目录的旧配装由后端修复，前端只保存返回 DTO", async () => {
  const legacy = fixture.cases[0].composed.loadout;
  const migrated = { ...legacy, attribute_rules: PROFESSION_ATTRIBUTE_RULES };
  vi.mocked(api.gearCatalog).mockResolvedValue({ ...fixture.catalog,
    version: { ...fixture.catalog.version, sample: false } });
  vi.mocked(api.prepareGearLoadout).mockResolvedValue(migrated);
  await render(); await wait();
  expect(api.prepareGearLoadout).toHaveBeenCalledWith("mowen", legacy);
  expect(saved().loadouts.mowen).toEqual(migrated);
  expect(vi.mocked(api.composeGear).mock.lastCall?.[0]).toEqual(migrated);
});

it("真实目录的旧配装在后端迁移返回前不抢先合成", async () => {
  const legacy = fixture.cases[0].composed.loadout;
  const migrated = { ...legacy, attribute_rules: PROFESSION_ATTRIBUTE_RULES };
  let resolvePrepare!: (value: GearLoadout) => void;
  vi.mocked(api.gearCatalog).mockResolvedValue({ ...fixture.catalog,
    version: { ...fixture.catalog.version, sample: false } });
  vi.mocked(api.prepareGearLoadout).mockReturnValue(new Promise((resolve) => { resolvePrepare = resolve; }));
  await render(); await wait();
  expect(api.prepareGearLoadout).toHaveBeenCalledWith("mowen", legacy);
  expect(api.composeGear).not.toHaveBeenCalled();
  await act(async () => resolvePrepare(migrated)); await wait();
  expect(vi.mocked(api.composeGear).mock.lastCall?.[0]).toEqual(migrated);
});

it("合成样例的旧配装不在前端隐式迁移", async () => {
  await render(); await wait();
  expect(api.prepareGearLoadout).not.toHaveBeenCalled();
  expect(saved().loadouts.mowen.attribute_rules == null).toBe(true);
});

it("规则选择后将宿主换算攻击与加速送到计算链，重启保留选择且不改手动值", async () => {
  const originalManual = saved().form.player;
  vi.mocked(api.composeGear).mockImplementation(async (loadout) => ({
    ...fixture.cases[0], composed: { ...fixture.cases[0].composed, loadout },
    player: { ...fixture.cases[0].player, jiasu_dengji: 135, ...(loadout.attribute_rules ? { zhuanhua_gongji: 2007 } : {}) },
  }));
  await render(); await wait();
  const select = host.querySelector<HTMLSelectElement>('select[aria-label="属性换算规则"]')!;
  await act(async () => { select.value = PROFESSION_ATTRIBUTE_RULES; select.dispatchEvent(new Event("change", { bubbles: true })); });
  await wait();
  expect(vi.mocked(api.composeGear).mock.lastCall?.[0].attribute_rules).toBe(PROFESSION_ATTRIBUTE_RULES);
  expect(vi.mocked(api.calculateDamage).mock.lastCall?.[0].player).toMatchObject({ zhuanhua_gongji: 2007, jiasu_dengji: 135 });
  expect(saved().form.player).toEqual(originalManual);
  expect(saved().loadouts.mowen.attribute_rules).toBe(PROFESSION_ATTRIBUTE_RULES);
  await act(async () => root.unmount()); root = createRoot(host); await render(); await wait();
  expect(host.querySelector<HTMLSelectElement>('select[aria-label="属性换算规则"]')!.value).toBe(PROFESSION_ATTRIBUTE_RULES);
  expect(saved().form.player).toEqual(originalManual);
});

it("职业 TOML 缺少换算规则时显示宿主错误，不猜系数继续计算", async () => {
  await render(); await wait();
  const previousCalls = vi.mocked(api.calculateDamage).mock.calls.length;
  const originalManual = saved().form.player;
  vi.mocked(api.composeGear).mockRejectedValue(new Error("职业 TOML 缺少 [attributes]，请填写并验证50级规则"));
  const select = host.querySelector<HTMLSelectElement>('select[aria-label="属性换算规则"]')!;
  await act(async () => { select.value = PROFESSION_ATTRIBUTE_RULES; select.dispatchEvent(new Event("change", { bubbles: true })); });
  await wait();
  expect(host.textContent).toContain("职业 TOML 缺少 [attributes]");
  expect(vi.mocked(api.calculateDamage).mock.calls).toHaveLength(previousCalls);
  expect(saved().form.player).toEqual(originalManual);
  expect(saved().loadouts.mowen.attribute_rules).toBe(PROFESSION_ATTRIBUTE_RULES);
});

it("历史规则即使有匹配缓存也不能继续驱动伤害或连招，保留输入等待重新选择", async () => {
  const state = saved();
  const loadout = { ...state.loadouts.mowen, attribute_rules: "jx3-130-mowen-20260814" };
  state.loadouts.mowen = loadout;
  state.calculation = { mode: "gear", form: state.form, manualForm: state.form, loadout,
    composition: { ...fixture.cases[0], composed: { ...fixture.cases[0].composed, loadout } },
    inputKey: gearInputKey(state.form, loadout), results: result(100) };
  localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 2, data: state }));
  const draft = defaultComboDraft();
  draft.sequence = [{ kind: "skill", skill: { skill_name: "缓存校验", skill_id: 1, sub_id: 0, base_damage1: 1, base_damage2: 1, atk_xishu: 1, watk_xishu: 0, hit_up: 0, huixin_up: 0, huixiao_up: 0, wushifangyu: 0, wushihuajin: 0, dot_flag: 0, has_critical_strike: false, lost_hp_zhenshishanghai: 0 }, overrides: null }];
  localStorage.setItem(`${STORAGE_KEYS.comboDraft}:mowen`, JSON.stringify({ version: 1, data: draft }));
  await render(); await wait(); await wait();
  expect(host.textContent).toContain("已保存规则已不受支持");
  expect(api.composeGear).not.toHaveBeenCalled();
  expect(api.calculateDamage).not.toHaveBeenCalled();
  expect(api.calculateTimeline).not.toHaveBeenCalled();
  expect(saved().loadouts.mowen.attribute_rules).toBe("jx3-130-mowen-20260814");
});

function persistProfessionSnapshot() {
  const state = saved();
  const loadout = { ...state.loadouts.mowen, attribute_rules: PROFESSION_ATTRIBUTE_RULES };
  const composition: GearComposition = { ...fixture.cases[0], composed: { ...fixture.cases[0].composed, loadout },
    player: { ...fixture.cases[0].player, zhuanhua_gongji: 111 } };
  state.loadouts.mowen = loadout;
  state.calculation = { mode: "gear", form: { ...state.form, player: composition.player }, manualForm: state.form, loadout,
    composition, inputKey: gearInputKey(state.form, loadout), results: result(100) };
  localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 2, data: state }));
  const draft = defaultComboDraft();
  draft.sequence = [{ kind: "skill", skill: { skill_name: "职业规则缓存校验", skill_id: 1, sub_id: 0, base_damage1: 1, base_damage2: 1, atk_xishu: 1, watk_xishu: 0, hit_up: 0, huixin_up: 0, huixiao_up: 0, wushifangyu: 0, wushihuajin: 0, dot_flag: 0, has_critical_strike: false, lost_hp_zhenshishanghai: 0 }, overrides: null }];
  localStorage.setItem(`${STORAGE_KEYS.comboDraft}:mowen`, JSON.stringify({ version: 1, data: draft }));
  return composition;
}

it("重启的职业规则缓存需重新合成；手动重读立即停用旧结果，失败后不再驱动连招", async () => {
  const old = persistProfessionSnapshot();
  let resolveComposition!: (value: GearComposition) => void;
  vi.mocked(api.composeGear).mockReturnValueOnce(new Promise((resolve) => { resolveComposition = resolve; }));
  vi.mocked(api.calculateTimeline).mockResolvedValue({ events: [], steps: [], total_damage: 10000, window_dps: 0, skipped_actions: 0, final_kill_prob: .5, kill_prob_curve: [] });
  await render(); await wait();
  expect(api.composeGear).toHaveBeenCalledTimes(1);
  expect(api.calculateDamage).not.toHaveBeenCalled();
  expect(api.calculateTimeline).not.toHaveBeenCalled();
  expect(section("连招结果").textContent).toContain("先完成当前属性计算");
  await act(async () => resolveComposition({ ...old, player: { ...old.player, zhuanhua_gongji: 777 } }));
  await wait();
  expect(vi.mocked(api.calculateDamage).mock.lastCall?.[0].player.zhuanhua_gongji).toBe(777);
  expect(api.calculateTimeline).toHaveBeenCalledTimes(1);
  const damageCalls = vi.mocked(api.calculateDamage).mock.calls.length;
  let resolveCatalog!: (value: typeof fixture.catalog) => void;
  vi.mocked(api.gearCatalog).mockReturnValueOnce(new Promise((resolve) => { resolveCatalog = resolve; }));
  vi.mocked(api.composeGear).mockRejectedValue(new Error("职业规则校验失败：等级不匹配"));
  await click("重新读取职业规则");
  // 目录读取尚未完成时，旧 DTO 就已不能送给连招。
  expect(section("连招结果").textContent).toContain("先完成当前属性计算");
  expect(api.composeGear).toHaveBeenCalledTimes(1);
  await act(async () => resolveCatalog(fixture.catalog));
  await wait(); await wait();
  expect(api.composeGear).toHaveBeenCalledTimes(2);
  expect(host.textContent).toContain("职业规则校验失败：等级不匹配");
  expect(vi.mocked(api.calculateDamage).mock.calls).toHaveLength(damageCalls);
  expect(api.calculateTimeline).toHaveBeenCalledTimes(1);
  expect(section("连招结果").textContent).toContain("先完成当前属性计算");
});

it("已保存的职业规则结果不能掩盖启动时缺失规则；失败不自动循环重试", async () => {
  persistProfessionSnapshot();
  vi.mocked(api.composeGear).mockRejectedValue(new Error("职业 TOML 缺少 [attributes]"));
  await render(); await wait(); await wait();
  expect(api.composeGear).toHaveBeenCalledTimes(1);
  expect(api.calculateDamage).not.toHaveBeenCalled();
  expect(api.calculateTimeline).not.toHaveBeenCalled();
  expect(host.textContent).toContain("职业 TOML 缺少 [attributes]");
  expect(saved().calculation.results[0].q).toBe(100);
  expect(section("连招结果").textContent).toContain("先完成当前属性计算");
});

function deferred<T>() {
  let resolve!: (value: T) => void;
  let reject!: (reason: Error) => void;
  const promise = new Promise<T>((done, fail) => { resolve = done; reject = fail; });
  return { promise, resolve, reject };
}
async function selectImport(text: string | Promise<string>) {
  const file = new File([], "loadout.toml");
  Object.defineProperty(file, "text", { value: async () => text });
  const input = host.querySelector<HTMLInputElement>('input[type="file"]')!;
  Object.defineProperty(input, "files", { configurable: true, value: [file] });
  await act(async () => input.dispatchEvent(new Event("change", { bubbles: true })));
}
function selectedRingVariant() {
  return saved().loadouts.mowen.choices.find((choice: GearLoadout["choices"][number]) => choice.slot === "jie1").variant;
}

it("导入解析迟到时不覆盖导入后手动选择的配装", async () => {
  const pending = deferred<GearComposition>();
  vi.mocked(api.importGear).mockReturnValueOnce(pending.promise);
  await render(); await wait(); await selectImport("old");
  await click("威望 · 基础 · 属性套2", section("戒指一"));
  await act(async () => pending.resolve(fixture.cases[0]));
  expect(selectedRingVariant()).toBe(2);
  await wait();
  expect(saved().calculation.loadout.choices.find((choice: GearLoadout["choices"][number]) => choice.slot === "jie1").variant).toBe(2);
});

it("读取文件迟到时不启动已被新配装选择取消的导入", async () => {
  const pending = deferred<string>();
  vi.mocked(api.importGear).mockResolvedValue(fixture.cases[0]);
  await render(); await wait(); await selectImport(pending.promise);
  await click("威望 · 基础 · 属性套2", section("戒指一"));
  await act(async () => pending.resolve("old"));
  expect(api.importGear).not.toHaveBeenCalled();
  expect(selectedRingVariant()).toBe(2);
});

it("两次导入逆序完成时保留最后选择的文件", async () => {
  const pending = deferred<GearComposition>();
  vi.mocked(api.importGear).mockReturnValueOnce(pending.promise).mockResolvedValueOnce(fixture.cases[1]);
  await render(); await wait(); await selectImport("old"); await selectImport("new");
  expect(selectedRingVariant()).toBe(2);
  await act(async () => pending.resolve(fixture.cases[0]));
  expect(selectedRingVariant()).toBe(2);
});

it("导入解析期间切换手动模式后不被迟到响应切回配装", async () => {
  const pending = deferred<GearComposition>();
  vi.mocked(api.importGear).mockReturnValueOnce(pending.promise);
  await render(); await wait(); await selectImport("old"); await click("手动属性");
  await act(async () => pending.resolve(fixture.cases[0]));
  expect(saved().mode).toBe("manual");
  expect([...host.querySelectorAll("button")].find((button) => button.textContent === "手动属性")?.getAttribute("aria-pressed")).toBe("true");
});

it("旧导入失败不覆盖较新成功导入的反馈", async () => {
  const pending = deferred<GearComposition>();
  vi.mocked(api.importGear).mockReturnValueOnce(pending.promise).mockResolvedValueOnce(fixture.cases[1]);
  await render(); await wait(); await selectImport("old"); await selectImport("new");
  await act(async () => pending.reject(new Error("旧文件损坏")));
  expect(host.textContent).not.toContain("旧文件损坏");
  expect(selectedRingVariant()).toBe(2);
});

it("当前导入失败仍显示错误且保留原配装", async () => {
  vi.mocked(api.importGear).mockRejectedValue(new Error("当前文件损坏"));
  await render(); await wait(); await selectImport("bad");
  expect(host.textContent).toContain("当前文件损坏");
  expect(selectedRingVariant()).toBe(1);
});


it("后选文件尚在解析时也会使旧导入的值集响应失效", async () => {
  const oldValueSet = deferred<Awaited<ReturnType<typeof api.resolveValueSet>>>();
  const newerImport = deferred<GearComposition>();
  await render(); await wait();
  vi.mocked(api.importGear).mockResolvedValueOnce(fixture.cases[1]).mockReturnValueOnce(newerImport.promise);
  vi.mocked(api.resolveValueSet).mockReturnValueOnce(oldValueSet.promise);
  await selectImport("old"); await selectImport("new");
  await act(async () => oldValueSet.resolve({ id: "live-130", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT }));
  expect(selectedRingVariant()).toBe(1);
  await act(async () => newerImport.resolve(fixture.cases[0]));
  expect(selectedRingVariant()).toBe(1);
});

it("恢复基准后不被旧导入覆盖", async () => {
  const pending = deferred<GearComposition>();
  vi.mocked(api.importGear).mockReturnValueOnce(pending.promise);
  await render(); await wait(); await click("钉住基准"); await selectImport("old"); await click("恢复基准");
  await act(async () => pending.resolve(fixture.cases[1]));
  expect(selectedRingVariant()).toBe(1);
});

it("当前文件读取失败由导入错误提示处理", async () => {
  const pending = deferred<string>();
  await render(); await wait(); await selectImport(pending.promise);
  await act(async () => pending.reject(new Error("文件读取失败")));
  expect(host.textContent).toContain("文件读取失败");
  expect(api.importGear).not.toHaveBeenCalled();
  expect(selectedRingVariant()).toBe(1);
});

it.each(["读取文件", "宿主解析"])("旧值集响应不能取消后选导入（%s 阶段）", async (stage) => {
  const older = deferred<Awaited<ReturnType<typeof api.resolveValueSet>>>();
  const fileRead = deferred<string>();
  const pendingImport = deferred<GearComposition>();
  await render(); await wait();
  vi.mocked(api.resolveValueSet).mockReturnValueOnce(older.promise);
  const valueSelect = host.querySelectorAll<HTMLSelectElement>("select")[1];
  await act(async () => {
    valueSelect.value = "";
    valueSelect.dispatchEvent(new Event("change", { bubbles: true }));
  });
  vi.mocked(api.importGear).mockReturnValueOnce(pendingImport.promise);
  await selectImport(stage === "读取文件" ? fileRead.promise : "newer import");
  await act(async () => older.resolve({ id: "live-130", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT }));
  if (stage === "读取文件") await act(async () => fileRead.resolve("newer import"));
  expect(api.importGear).toHaveBeenCalledWith("newer import");
  await act(async () => pendingImport.resolve(fixture.cases[1]));
  expect(selectedRingVariant()).toBe(2);
});

it("启动时旧心法元数据响应不能取消后选导入", async () => {
  const older = deferred<Awaited<ReturnType<typeof api.loadProfessionConfig>>>();
  const pendingImport = deferred<GearComposition>();
  const state = saved(); state.manualReady = false;
  localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 2, data: state }));
  vi.mocked(api.loadProfessionConfig).mockReturnValueOnce(older.promise);
  await render(); await wait();
  vi.mocked(api.importGear).mockReturnValueOnce(pendingImport.promise);
  await selectImport("newer import");
  await act(async () => older.resolve({ profession: "mowen", xinfa_name: "莫问", xinfa_nom: "gengu", atk_up: 0, pofang_up: 0, huixin_up: 0 }));
  await act(async () => pendingImport.resolve(fixture.cases[1]));
  expect(selectedRingVariant()).toBe(2);
});

it("导入之后的真实数值集选择仍取消旧导入", async () => {
  const pendingImport = deferred<GearComposition>();
  await render(); await wait();
  vi.mocked(api.importGear).mockReturnValueOnce(pendingImport.promise);
  await selectImport("old import");
  const valueSelect = host.querySelectorAll<HTMLSelectElement>("select")[1];
  await act(async () => {
    valueSelect.value = "";
    valueSelect.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await act(async () => pendingImport.resolve(fixture.cases[1]));
  expect(saved().form.value_set).toBeNull();
  expect(selectedRingVariant()).toBe(1);
});

it("首次启动的自动值集匹配不能取消后选导入", async () => {
  localStorage.clear();
  const startup = deferred<Awaited<ReturnType<typeof api.resolveValueSet>>>();
  const pendingImport = deferred<GearComposition>();
  vi.mocked(api.resolveValueSet).mockReturnValueOnce(startup.promise);
  await render(); await wait();
  vi.mocked(api.importGear).mockReturnValueOnce(pendingImport.promise);
  await selectImport("newer import");
  expect(api.importGear).toHaveBeenCalledWith("newer import");
  await act(async () => startup.resolve({ id: "live-130", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT }));
  await act(async () => pendingImport.resolve(fixture.cases[1]));
  expect(selectedRingVariant()).toBe(2);
});



it("无用户操作时首次启动仍自动匹配模板值集", async () => {
  localStorage.clear();
  vi.mocked(api.listValueSets).mockResolvedValue([{ id: "other", name: "其他默认", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT }]);
  await render(); await wait();
  expect(saved().form.value_set).toBe("live-130");
  expect(api.composeGear).toHaveBeenCalled();
});

it("已启动的自动匹配迟到时不覆盖较新的导入", async () => {
  localStorage.clear();
  const automatic = deferred<Awaited<ReturnType<typeof api.resolveValueSet>>>();
  vi.mocked(api.resolveValueSet)
    .mockResolvedValueOnce({ id: "live-130", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT })
    .mockReturnValueOnce(automatic.promise);
  await render(); await wait();
  expect(api.resolveValueSet).toHaveBeenCalledTimes(2);
  vi.mocked(api.importGear).mockResolvedValueOnce(fixture.cases[1]);
  await selectImport("newer import");
  expect(selectedRingVariant()).toBe(2);
  await act(async () => automatic.resolve({ id: "live-130", name: "正式服", level: 130, is_default: true, available: true, source: "data", coefficient: DEFAULT_COEFFICIENT }));
  expect(selectedRingVariant()).toBe(2);
});

it.each([false, true])("调优期间锁定整个编辑区，完成或失败后解锁（失败=%s）", async (fails) => {
  const state = defaultCockpit(); state.form.value_set = "live-130"; state.manualReady = true;
  state.form.hostile.target_hp = "1000";
  state.loadouts.mowen = fixture.cases[0].composed.loadout;
  localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 2, data: state }));
  const draft = defaultComboDraft(); draft.sequence = [{ kind: "flag", flag: "start" },
    {kind: "skill", skill: {skill_id: 1, sub_id: 0, lost_hp_zhenshishanghai: 0, skill_name: "逐步覆盖", base_damage1: 10, base_damage2: 10, atk_xishu: 1, watk_xishu: 0, hit_up: 0, huixin_up: 0, huixiao_up: 0, wushifangyu: 0, wushihuajin: 0, dot_flag: 0, has_critical_strike: false},
    overrides: {base_damage_override: 777, atk_xishu_override: null, jianshang_bili_override: null, wushihuajin_override: null, extra_atk_pct: null, gain_override: null, extra_crit_pct: null, extra_crit_dmg_pct: null}}];
  vi.mocked(api.calculateTimeline).mockResolvedValue({events: [], total_damage: 777, window_dps: 777, skipped_actions: 0});
  localStorage.setItem(`${STORAGE_KEYS.comboDraft}:mowen`, JSON.stringify({ version: 3, data: draft }));
  vi.mocked(api.listenGearOptimizeProgress).mockReturnValue(() => {});
  let resolve!: (value: any) => void; let reject!: (reason: Error) => void;
  vi.mocked(api.optimizeGear).mockReturnValue(new Promise((yes, no) => { resolve = yes; reject = no; }));
  await render(); await wait(); await wait();
  await act(async () => {
    const select = [...host.querySelectorAll("select")].find((s) => [...s.options].some((o) => o.value === "window_dps"))!;
    select.value = "window_dps"; select.dispatchEvent(new Event("change", { bubbles: true }));
  });
  await click("自动调优");
  expect(api.optimizeGear).toHaveBeenCalledTimes(1);
  const request = vi.mocked(api.optimizeGear).mock.lastCall![0];
  expect(request.config.xinfa_config.xinfa_nom).toBe(fixture.cases[0].player.jcsx);
  const objective=request.objective;
  expect(objective.kind).toBe("timeline");
  if (objective.kind === "timeline") {
    expect(objective.request.actions).toEqual(vi.mocked(api.calculateTimeline).mock.lastCall![0].actions);
    expect(objective.request.actions[1]).toMatchObject({overrides: {base_damage_override: 777}});
  }
  const locked = host.querySelector('[inert]');
  expect(locked).not.toBeNull();
  expect(locked!.querySelector('[aria-label="配装"]')).not.toBeNull();
  expect(locked!.querySelector('button[title="排轴器"]')).not.toBeNull();
  expect(host.textContent).toContain("调优期间已锁定配装、属性和连招");
  await click("手动属性");
  expect(saved().mode).toBe("gear");
  await act(async () => { if (fails) reject(new Error("调优失败测试")); else resolve({ best: null, delta: null, complete: true, stop_reason: "exhausted", progress: { evaluated: 1, combinations: 1 }, warnings: [] }); });
  expect(host.querySelector('[inert]')).toBeNull();
  expect(host.textContent).not.toContain("调优期间已锁定配装、属性和连招");
});

async function prepareOptimizeTest(hp: Partial<ReturnType<typeof defaultCockpit>["form"]["hostile"]> = { target_hp: 1000 }, metric = "window_dps") {
  const state = saved();
  Object.assign(state.form.hostile, hp);
  localStorage.setItem(STORAGE_KEYS.cockpit, JSON.stringify({ version: 2, data: state }));
  const draft = defaultComboDraft(); draft.sequence = [{ kind: "flag", flag: "start" }];
  localStorage.setItem(`${STORAGE_KEYS.comboDraft}:mowen`, JSON.stringify({ version: 3, data: draft }));
  vi.mocked(api.calculateTimeline).mockResolvedValue({ events: [], total_damage: 0, window_dps: 0, skipped_actions: 0 });
  vi.mocked(api.listenGearOptimizeProgress).mockReturnValue(() => {});
  await render(); await wait(); await wait();
  await act(async () => {
    const select = section("调优设置").querySelector<HTMLSelectElement>("select")!;
    select.value = metric;
    select.dispatchEvent(new Event("change", { bubbles: true }));
  });
}

it.each([false, true])("准备请求期间立即加锁，双击只启动一次，加载失败也解锁（失败=%s）", async (fails) => {
  await prepareOptimizeTest();
  const bundle = await api.loadCombatBundle("mowen");
  const loading = deferred<typeof bundle>();
  vi.mocked(api.loadCombatBundle).mockReturnValue(loading.promise);
  const running = deferred<any>();
  vi.mocked(api.optimizeGear).mockReturnValue(running.promise);
  const button = [...host.querySelectorAll("button")].find((b) => b.textContent === "自动调优")!;
  await act(async () => { button.click(); button.click(); });
  expect(host.querySelector("[inert]")).not.toBeNull();
  expect(api.optimizeGear).not.toHaveBeenCalled();
  await act(async () => { if (fails) loading.reject(new Error("准备请求失败")); else loading.resolve(bundle); });
  if (fails) {
    expect(api.optimizeGear).not.toHaveBeenCalled();
    expect(host.textContent).toContain("准备请求失败");
  } else {
    expect(api.optimizeGear).toHaveBeenCalledTimes(1);
    const stop = host.querySelector<HTMLButtonElement>('button[title="停止当前调优计算"]')!;
    expect(stop.closest("[inert]")).toBeNull();
    await act(async () => stop.click());
    expect(api.cancelGearOptimize).toHaveBeenCalledTimes(1);
    expect(host.querySelector("[inert]")).not.toBeNull();
    await act(async () => running.resolve({ best: null, delta: null, complete: false, stop_reason: "cancelled", progress: { evaluated: 0, combinations: 1 }, warnings: [] }));
  }
  expect(host.querySelector("[inert]")).toBeNull();
});

it("准备阶段停止后不启动后端调优，空请求也可靠解锁", async () => {
  await prepareOptimizeTest();
  const bundle = await api.loadCombatBundle("mowen");
  const loading = deferred<typeof bundle>();
  vi.mocked(api.loadCombatBundle).mockReturnValue(loading.promise);
  await click("自动调优");
  await click("停止");
  await act(async () => loading.resolve(bundle));
  expect(api.optimizeGear).not.toHaveBeenCalled();
  expect(api.cancelGearOptimize).not.toHaveBeenCalled();
  expect(host.querySelector("[inert]")).toBeNull();
  await act(async () => root.unmount()); root = createRoot(host);
  localStorage.removeItem(`${STORAGE_KEYS.comboDraft}:mowen`);
  await render(); await wait();
  await click("自动调优");
  expect(host.querySelector("[inert]")).toBeNull();
  expect(host.textContent).toContain("请先在排轴器编辑连招");
});

it.each([
  { label: "有最大和当前血量但未填旧目标血量", target_hp: "", max_hp: 2400, current_hp: 1200, expected: true },
  { label: "只有旧版目标血量", target_hp: 2400, max_hp: "", current_hp: "", expected: true },
  { label: "只填写当前血量", target_hp: "", max_hp: "", current_hp: 1200, expected: false },
])("击杀率调优使用时间轴的满血输入：$label", async ({ label: _label, expected, ...hp }) => {
  await prepareOptimizeTest(hp, "kill_probability");
  vi.mocked(api.optimizeGear).mockResolvedValue({
    best: null, baseline: { composed: fixture.cases[0].composed, score: 0 }, pareto: [],
    delta: null, complete: true, stop_reason: "exhausted",
    progress: { visited: 1, evaluated: 1, combinations: 1 }, warnings: [],
  });
  await click("自动调优");
  if (expected) {
    expect(api.optimizeGear).toHaveBeenCalledTimes(1);
    expect(vi.mocked(api.optimizeGear).mock.lastCall?.[0]).toMatchObject({
      objective: { kind: "timeline", metric: "kill_probability",
        request: { hostile: {
          target_hp: Number(hp.target_hp), max_hp: Number(hp.max_hp), current_hp: Number(hp.current_hp),
        } },
      },
    });
  } else {
    expect(api.optimizeGear).not.toHaveBeenCalled();
    expect(host.textContent).toContain("击杀率目标需要先设置目标");
  }
});

it("从调优设置导出的 JSON 包含当前约束和计算平台", async () => {
  vi.mocked(api.listComputeBackends).mockResolvedValue([{ id: "cpu", label: "CPU", available: true, kind: "cpu" }] as never);
  await prepareOptimizeTest();
  const settings = section("调优设置");
  await act(async () => {
    const select = settings.querySelector<HTMLSelectElement>("select")!;
    select.value = "window_dps"; select.dispatchEvent(new Event("change", { bubbles: true }));
    const platform = settings.querySelectorAll<HTMLSelectElement>("select")[1];
    platform.value = "cpu"; platform.dispatchEvent(new Event("change", { bubbles: true }));
    const haste = settings.querySelector<HTMLInputElement>('input[type="number"]')!;
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")!.set!.call(haste, "1234");
    haste.dispatchEvent(new Event("input", { bubbles: true }));
    const arena = settings.querySelector<HTMLInputElement>('input[type="checkbox"]')!;
    if (arena.checked) arena.click();
  });
  let exported!: Blob;
  const create = vi.fn((blob: Blob) => { exported = blob; return "blob:export-test"; });
  const revoke = vi.fn();
  const oldCreate = URL.createObjectURL; const oldRevoke = URL.revokeObjectURL;
  URL.createObjectURL = create; URL.revokeObjectURL = revoke;
  const download = vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
  try {
    await click("导出穷举请求", settings);
    const text = await new Promise<string>((resolve) => { const reader = new FileReader(); reader.onload = () => resolve(reader.result as string); reader.readAsText(exported); });
    const request = JSON.parse(text);
    expect(request.constraints.stats).toEqual({ jiasu: { min: 1234 } });
    expect(request.constraints.required_sets).toEqual({});
    expect(request.objective.metric).toBe("window_dps");
    expect(request.objective.request.samples).toBe(0);
    expect(request.loadout).toEqual(saved().loadouts.mowen);
    expect(request.compute).toBe("cpu");
    expect(download).toHaveBeenCalledTimes(1);
    expect(revoke).toHaveBeenCalledWith("blob:export-test");
    expect(api.optimizeGear).not.toHaveBeenCalled();
  } finally {
    download.mockRestore(); URL.createObjectURL = oldCreate; URL.revokeObjectURL = oldRevoke;
  }
});
