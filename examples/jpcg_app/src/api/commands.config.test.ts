import { afterEach, expect, it, vi } from "vitest";
import { defaultManualForm } from "../state/cockpit";
import { toCalculateRequest } from "../utils/normalize";

afterEach(() => {
  delete window.__TAURI__;
  vi.resetModules();
});

it("重新保存配置时保留心法的基础公共调息", async () => {
  const config = toCalculateRequest(defaultManualForm());
  config.xinfa_config.gcd_base = 1;
  const invoke = vi.fn().mockResolvedValueOnce(config).mockResolvedValueOnce(null);
  window.__TAURI__ = { core: { invoke } } as unknown as typeof window.__TAURI__;
  const { loadConfig, saveConfig } = await import("./commands");

  const loaded = await loadConfig();
  if (!loaded) throw new Error("配置未载入");
  await saveConfig({ ...loaded });

  expect(invoke).toHaveBeenNthCalledWith(1, "load_config_cmd", undefined);
  expect(invoke).toHaveBeenNthCalledWith(2, "save_config_cmd", expect.objectContaining({
    xinfa: expect.objectContaining({ gcd_base: 1 }),
  }));
});
