import type { HookEvent, HookTools } from "./api/linkedFiles";

export {
  type AgentHook,
  type DistroHook,
  type DistroState,
  type FoundHook,
  type FoundUnfit,
  type HookEvent,
  type HookLook,
  type HookState,
  type HookTools,
  hookLook,
  hookRegister,
  type NewHook,
} from "./api/linkedFiles";

export const HOOK_AGENTS: readonly (readonly [string, string])[] = [
  ["claude-code", "Claude Code"],
  ["codex", "Codex"],
  ["cursor", "Cursor"],
  ["copilot", "GitHub Copilot CLI"],
  ["antigravity", "Antigravity CLI"],
  ["gemini-cli", "Gemini CLI"],
  ["qwen", "Qwen Code"],
  ["factory", "Factory Droid"],
  ["devin", "Devin Desktop"],
];

// Copilot in another of its homes: `copilot@work` writes to `~/.copilot-work`.
const COPILOT_HOME = /^copilot@[a-z0-9-]+$/;
const COPILOT_NAME = "GitHub Copilot CLI";

/** The name a hook's agent shows: Copilot's other homes name their folder, or their id when it is not known. */
export const hookAgentNamed = (
  id: string,
  homes: readonly (readonly [string, string])[] = [],
): string =>
  HOOK_AGENTS.find(([known]) => known === id)?.[1] ??
  homes.find(([known]) => known === id)?.[1] ??
  (COPILOT_HOME.test(id) ? `${COPILOT_NAME} · ${id}` : id);

/** When a hook runs: what its `hook-` lines say, and what the windows that approve one show. */
export interface HookTrigger {
  readonly event: HookEvent;
  readonly tools: HookTools;
  readonly timeout: number;
  readonly agents: readonly string[];
}

export const onTools = (event: HookEvent): boolean =>
  event === "before-tool" || event === "after-tool";

/// Under this many seconds a hook on every tool call has little left for its script once a shell starts and a busy
/// computer slows it: the measure of 08-12 gave up to 0.4 s to start a shell and 0.6 s to stop a process tree.
export const SHORT_ON_EVERY_TOOL = 5;

/** A hook that runs around every tool call with a short time: said when it is written or registered, never stopped. */
export const shortOnEveryTool = (trigger: Pick<HookTrigger, "event" | "tools" | "timeout">) =>
  onTools(trigger.event) && trigger.tools === "any" && trigger.timeout < SHORT_ON_EVERY_TOOL;

// The entry is cut from its file mid-line: its first line lost the indent the others keep.
export const entryShown = (raw: string): string => {
  const [first = "", ...rest] = raw.split(/\r?\n/);
  const indents = rest
    .filter((line) => line.trim() !== "")
    .map((line) => line.length - line.trimStart().length);
  const cut = indents.length > 0 ? Math.min(...indents) : 0;
  return [
    first.trimStart(),
    ...rest.map((line) => (line.trim() === "" ? "" : line.slice(cut))),
  ].join("\n");
};
