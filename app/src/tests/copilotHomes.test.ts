import { beforeEach, describe, expect, it } from "vitest";
import { triggerSaid } from "../hookWords";
import { adopt } from "../locales";
import { HOOK_AGENTS, type HookTrigger, hookAgentNamed } from "../userHooks";

const BY_ID = "GitHub Copilot CLI · copilot@work";

const trigger = (agents: string[], timeout = 10): HookTrigger => ({
  event: "before-tool",
  tools: "shell",
  timeout,
  agents,
});

beforeEach(() => adopt("en"));

describe("hookAgentNamed", () => {
  it("names a listed agent as the list does", () => {
    for (const [id, name] of HOOK_AGENTS) expect(hookAgentNamed(id)).toBe(name);
  });

  it("names Copilot's other home by the name a row gave it, or by its id", () => {
    expect(hookAgentNamed("copilot@work")).toBe(BY_ID);
    expect(hookAgentNamed("copilot@work", [["copilot@work", "Work Copilot"]])).toBe("Work Copilot");
    expect(hookAgentNamed("copilot@work", [["copilot@lab", "Lab"]])).toBe(BY_ID);
  });

  it("keeps the id of an agent it does not know", () => {
    expect(hookAgentNamed("windsurf")).toBe("windsurf");
    expect(hookAgentNamed("copilot@")).toBe("copilot@");
  });
});

describe("a trigger naming Copilot's other home", () => {
  it("is told in one line with the home's id", () => {
    expect(triggerSaid(trigger(["copilot@work", "codex"]))).toContain(`${BY_ID}, Codex`);
  });
});
