import { describe, expect, it } from "vitest";
import type { Wired } from "../core";
import { ownStands } from "../plugins/calls/agents/agentsOwn";
import { skillsFor, wiredOne } from "./knownFor";

const at = "/home/someone/hooks.json";
const hooksOn = { on: true, at, ran: "2026-11-20T10:00:00Z" };
const hooksOff = { on: false, at };
const door = { on: true, called: "espino 3" };
const quiet = { ...door, hooks: false };
const landing = [
  {
    assistant: "claude",
    at: "/h/.claude/skills/tisty/SKILL.md",
    standing: "write" as const,
    readers: ["claude"],
  },
];
const agent = (hooks: Wired["hooks"], more: Partial<Wired> = {}) =>
  wiredOne("claude-code", { wired: true, hooks, ...more });
const skillsOn = skillsFor({ on: true });
const skillsOff = skillsFor({ on: false, landing });

describe("how what Tisty adds to the agents stands", () => {
  it("says nothing with no skills to teach and no hook to run", () => {
    expect(ownStands(door, [], null)).toBeNull();
    expect(ownStands(null, [agent(null)], skillsFor({ on: false }))).toBeNull();
  });

  it("is on with the skills on, or with a hook running", () => {
    expect(ownStands(door, [agent(hooksOff)], skillsOn)).toBe("on");
    expect(ownStands(door, [agent(hooksOn)], skillsOff)).toBe("on");
    expect(ownStands(door, [agent({ on: false, plugged: true, at })], null)).toBe("on");
  });

  it("is off with neither, also when the hooks are kept quiet", () => {
    expect(ownStands(door, [agent(hooksOff)], skillsOff)).toBe("off");
    expect(ownStands(quiet, [agent(hooksOn)], skillsOff)).toBe("off");
    expect(ownStands(quiet, [agent(hooksOn)], null)).toBe("off");
  });

  it("asks when a connection needs the person", () => {
    expect(ownStands(door, [agent(hooksOn, { astray: true })], skillsOn)).toBe("asks");
  });
});
