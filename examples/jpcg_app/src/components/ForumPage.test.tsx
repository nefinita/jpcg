import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import ForumPage from "./ForumPage";
import * as api from "../api/commands";
import type { ForumFileInfo } from "../types";

vi.mock("../api/commands", () => ({
  forumListCategories: vi.fn(),
  forumListFiles: vi.fn(),
  forumListDownloaded: vi.fn(),
  forumDownloadFile: vi.fn(),
  forumDeleteDownloaded: vi.fn(),
}));

function deferred<T>() {
  let resolve!: (value: T) => void;
  const promise = new Promise<T>((done) => { resolve = done; });
  return { promise, resolve };
}

const file = (name: string): ForumFileInfo => ({ name, size: 1, modified: "2026-12-17" });
let root: Root;
let host: HTMLDivElement;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.resetAllMocks();
  vi.mocked(api.forumListCategories).mockResolvedValue(["shuxing", "combat"]);
  vi.mocked(api.forumListDownloaded).mockResolvedValue([]);
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

it("切换分类后，旧分类的迟到响应不能覆盖新列表或结束新加载状态", async () => {
  const oldRequest = deferred<ForumFileInfo[]>();
  const newRequest = deferred<ForumFileInfo[]>();
  vi.mocked(api.forumListFiles).mockReturnValueOnce(oldRequest.promise).mockReturnValueOnce(newRequest.promise);
  await act(async () => root.render(<ForumPage />));
  const tab = [...host.querySelectorAll<HTMLButtonElement>("button")].find((button) => button.textContent === "combat")!;
  await act(async () => tab.click());
  await act(async () => newRequest.resolve([file("new.toml")]));
  expect(host.textContent).toContain("new.toml");
  await act(async () => oldRequest.resolve([file("old.toml")]));
  expect(host.textContent).toContain("new.toml");
  expect(host.textContent).not.toContain("old.toml");
  expect(host.textContent).not.toContain("加载中");
});
