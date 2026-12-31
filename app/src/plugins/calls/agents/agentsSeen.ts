import type { AgentsWaiting } from "tisty-api";
import { stored } from "../../../stored";

const seenNames = stored<{ names: string[] } | null>("tisty:agents-seen", (said) =>
  Array.isArray(said.names)
    ? { names: said.names.filter((one): one is string => typeof one === "string") }
    : null,
);

const slashed = (at: string) => at.replace(/\\/g, "/");

// The 1.60.0 kept whole paths, and a file is told from its base on, as {home}/.codex/AGENTS.md.
const afterBase = (named: string) => named.replace(/^\{other\}\/[^/]+|^\{[^}]*\}/, "");

const newOf = (now: readonly string[]): number => {
  const seen = seenNames.current();
  if (!seen) {
    seenNames.put({ names: [...now] });
    return 0;
  }
  const known = new Set(seen.names);
  const whole = seen.names.filter((one) => !one.startsWith("{")).map(slashed);
  return now.filter((one) => !known.has(one) && !whole.some((at) => at.endsWith(afterBase(one))))
    .length;
};

/** Without this computer's yes there is nothing to compare, so what was seen stays as it was. */
export const withFresh = (value: unknown): unknown => {
  const said = value as AgentsWaiting;
  return { ...said, fresh: said.files ? newOf(said.files) : 0 };
};

/** The person looked again: what there is next counts as seen. */
export const looksAgain = (): void => {
  seenNames.put(null);
};
