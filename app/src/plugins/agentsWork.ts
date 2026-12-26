import { useSyncExternalStore } from "react";
import { agentsKept } from "../api/plugins";

// Whether somebody keeps the folder of the agents: Rust decides it, whichever plugin the person chose.
let kept = true;
const listeners = new Set<() => void>();

export const tellAgentsWork = (next: boolean): void => {
  if (next === kept) return;
  kept = next;
  for (const one of listeners) one();
};

// Asked again before it answered, only the last answer counts. Unanswered, what was known stands.
let asked = 0;

export const seeAgentsWork = async (): Promise<void> => {
  asked += 1;
  const turn = asked;
  const said = await Promise.resolve()
    .then(() => agentsKept())
    .catch(() => null);
  if (turn === asked && typeof said === "boolean") tellAgentsWork(said);
};

/** Whether Tisty syncs with the files of the agents, and so shows what brings, syncs and approves. */
export const agentsWork = (): boolean => kept;

export const useAgentsWork = (): boolean =>
  useSyncExternalStore(
    (changed) => {
      listeners.add(changed);
      return () => listeners.delete(changed);
    },
    agentsWork,
    agentsWork,
  );
