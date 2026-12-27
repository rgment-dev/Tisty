import { act, renderHook } from "@testing-library/react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { useListening } from "../listening";

const ipc = vi.hoisted(() => ({ calls: [] as { cmd: string; way: unknown }[] }));
const bus = vi.hoisted(() => ({ heard: new Map<string, (said: { payload: unknown }) => void>() }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, way: args?.way });
    if (cmd === "settle_in") return Promise.resolve({ ran: false, brought: false, agrees: true });
    if (cmd === "sync_state")
      return Promise.resolve({ asked: true, mode: "folder", chosen: "D:/Shared" });
    if (cmd === "sync_now") return Promise.resolve({ carried: "went", undecided: [] });
    if (cmd === "folder_astir") return Promise.resolve("still");
    return Promise.resolve(null);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (named: string, fn: (said: { payload: unknown }) => void) => {
    bus.heard.set(named, fn);
    return Promise.resolve(() => bus.heard.delete(named));
  },
  emit: () => Promise.resolve(),
}));
vi.mock("@tauri-apps/api/webview", () => ({
  getCurrentWebview: () => ({ onDragDropEvent: () => Promise.resolve(() => {}) }),
}));

const pass = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const said = (named: string, payload: unknown = null) =>
  act(() => bus.heard.get(named)?.({ payload }));
const pushes = () => ipc.calls.filter(({ cmd, way }) => cmd === "sync_now" && way === "push");

const hands = (): Parameters<typeof useListening>[0] => ({
  latest: { current: () => {} },
  lookPapers: () => {},
  chosen: { kind: "view", id: "today" } as never,
  greeted: 0,
  returning: null,
  setReturning: () => {},
  carried: { landed: () => {} } as never,
  setError: () => {},
  noted: () => {},
  carries: { current: null },
  setGreet: () => {},
  setLeaving: () => {},
  setStarring: () => {},
  setOffering: () => {},
  setAfoot: () => {},
});

const listening = async () => {
  const all = hands();
  renderHook(() => useListening(all));
  await pass(5000);
  ipc.calls = [];
};

beforeEach(() => {
  ipc.calls = [];
  bus.heard.clear();
});

describe("what a plugin writes", () => {
  it("is carried though the plugin never stops writing", async () => {
    await listening();

    for (let write = 0; write < 10; write++) {
      said("stirred");
      said("rung");
      await pass(3000);
    }

    expect(pushes().length).toBeGreaterThanOrEqual(3);
    expect(pushes().length).toBeLessThanOrEqual(4);
  });

  it("is told apart from what a round brings, which asks for no other round", async () => {
    await listening();

    said("stirred");
    await pass(10_000);

    expect(pushes()).toHaveLength(0);
  });
});
