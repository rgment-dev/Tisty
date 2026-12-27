import { beforeEach, describe, expect, it, vi } from "vitest";
import { letReader, type SkillReader } from "../skillReaders";
import { AGENTS_CHANGED } from "../ui/AgentsKeeper";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  readers: [] as unknown[],
  failing: false,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    if (ipc.failing) return Promise.reject(new Error("no"));
    if (cmd === "agents_skill_readers" || cmd === "agents_skill_reader_let")
      return Promise.resolve(ipc.readers);
    return Promise.resolve(null);
  },
}));

const reader = (said: SkillReader["said"], more: Partial<SkillReader> = {}): SkillReader => ({
  id: "kiro",
  named: "Kiro",
  folder: "/home/me/.kiro/skills",
  said,
  clashes: [],
  ...more,
});

beforeEach(() => {
  ipc.calls = [];
  ipc.readers = [];
  ipc.failing = false;
});

describe("the calls behind it", () => {
  it("lets a reader and tells the window", async () => {
    const changed = vi.fn();
    window.addEventListener(AGENTS_CHANGED, changed);
    ipc.readers = [reader("yes")];
    expect(await letReader("kiro", true)).toEqual(ipc.readers);
    expect(changed).toHaveBeenCalledTimes(1);
    window.removeEventListener(AGENTS_CHANGED, changed);
  });

  it("does not tell the window when the call fails", async () => {
    const changed = vi.fn();
    window.addEventListener(AGENTS_CHANGED, changed);
    ipc.failing = true;
    await expect(letReader("kiro", true)).rejects.toThrow();
    expect(changed).not.toHaveBeenCalled();
    window.removeEventListener(AGENTS_CHANGED, changed);
  });
});
