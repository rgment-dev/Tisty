import { commandsOf } from "./offered";
import { openPlugins } from "./opened";

let waker: ((plugin: string) => void) | null = null;

export function setWaker(next: ((plugin: string) => void) | null) {
  waker = next;
}

/** Opens the page of a plugin that sleeps before it is asked for anything, or keeps it a while longer. */
export const wake = (plugin: string): void => waker?.(plugin);

export const wakeCommands = (): void => {
  for (const id of new Set(commandsOf(openPlugins()).map(({ plugin }) => plugin.id))) wake(id);
};
