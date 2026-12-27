import { useSyncExternalStore } from "react";

// Whether somebody keeps the folder of the agents: Rust decides it, whichever plugin the person chose.
let kept = true;
const listeners = new Set<() => void>();

export const tellAgentsWork = (next: boolean): void => {
  if (next === kept) return;
  kept = next;
  for (const one of listeners) one();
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
