import { beforeEach, describe, expect, it, vi } from "vitest";

const KEY = "tisty:agents-seen";
const PDF = "{home}/.claude/skills/pdf/SKILL.md";
const XLSX = "{home}/.claude/skills/xlsx/SKILL.md";

const loaded = async () => {
  vi.resetModules();
  return import("../plugins/calls/agents/agentsSeen");
};
const fresh = async (files: readonly string[] | null) => {
  const { withFresh } = await loaded();
  return (withFresh({ files, memories: [] }) as { fresh: number }).fresh;
};
const kept = () => JSON.parse(localStorage.getItem(KEY) ?? "null") as unknown;
const seen = (names: readonly string[]) => localStorage.setItem(KEY, JSON.stringify({ names }));

describe("how many files of the agents are new", () => {
  beforeEach(() => localStorage.clear());

  it("counts none the first time and keeps what there is", async () => {
    expect(await fresh([PDF])).toBe(0);
    expect(kept()).toEqual({ names: [PDF] });
  });

  it.each([
    ["Windows", "C:\\Users\\ana\\.claude\\skills\\pdf\\SKILL.md"],
    ["Unix", "/home/ana/.claude/skills/pdf/SKILL.md"],
  ])("knows what the 1.60.0 kept as a whole path of %s", async (_, whole) => {
    seen([whole]);

    expect(await fresh([PDF])).toBe(0);
    expect(await fresh([PDF, XLSX])).toBe(1);
    expect(kept()).toEqual({ names: [whole] });
  });

  it("counts what is new and nothing of what was seen", async () => {
    seen([PDF]);
    expect(await fresh([PDF, XLSX])).toBe(1);
  });

  it("counts none and touches nothing without the yes of this computer", async () => {
    seen([PDF]);
    expect(await fresh(null)).toBe(0);
    expect(kept()).toEqual({ names: [PDF] });
  });

  it("starts over once the person looks again", async () => {
    seen([PDF]);
    const { looksAgain, withFresh } = await loaded();

    looksAgain();

    expect((withFresh({ files: [PDF, XLSX] }) as { fresh: number }).fresh).toBe(0);
    expect(kept()).toEqual({ names: [PDF, XLSX] });
  });
});
