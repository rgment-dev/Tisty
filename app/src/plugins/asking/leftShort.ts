import type { AgentsReaders } from "tisty-api";
import { stored } from "../../stored";

const left = stored<readonly string[]>("tisty.agents.shortLeft", (said) =>
  Array.isArray(said) ? said.filter((one) => typeof one === "string") : [],
);

/** The person leaves these skills as they are, on this computer. */
export const leaveShort = (ids: readonly string[]): void => {
  left.put([...new Set([...left.current(), ...ids])]);
};

/** Which of the skills that fall short the person left: only this window keeps it. */
export const withLeft = (value: unknown): unknown => {
  const { short, ...said } = value as AgentsReaders;
  const kept = new Set(left.current());
  return { ...said, short: short.map((one) => ({ ...one, left: kept.has(one.id) })) };
};
