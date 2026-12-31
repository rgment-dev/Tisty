import { useSyncExternalStore } from "react";
import type { CommandRunArgs } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import { PLUGIN_API_NEXT } from "../../featureFlags";
import { onTongue } from "../../locales";
import { ticketsKept } from "./glanceTickets";
import { pressedAnew } from "./noes";
import { spokenAs } from "./offered";

export const COMMAND_METHOD = "command.run";

/** Whether Tisty itself answers for it, by where it came from and never by its name. */
export const official = ({ provenance }: OpenPlugin): boolean =>
  provenance === "reviewedToChangeTisty";

type Runner = (plugin: string, asked: CommandRunArgs) => Promise<unknown>;

export interface Hosted {
  readonly plugins: readonly OpenPlugin[];
  readonly loaded: boolean;
}

let hosted: Hosted = { plugins: [], loaded: false };
let opened: readonly OpenPlugin[] | null = null;
let runner: Runner | null = null;
const listeners = new Set<() => void>();

const told = () => {
  hosted = { plugins: (opened ?? []).map((one) => spokenAs(one)), loaded: opened !== null };
  for (const one of listeners) one();
};

export function setOpen(plugins: readonly OpenPlugin[] | null) {
  opened = plugins;
  ticketsKept(new Set(plugins?.map(({ id }) => id)));
  told();
}

// A change of language says the plugins again in it, as everything else in the window does.
onTongue(() => {
  if (opened !== null) told();
});

export function setRunner(next: Runner | null) {
  runner = next;
}

export const openPlugins = (): readonly OpenPlugin[] => hosted.plugins;

/** Whether it was made for the next minor: one that was not is told, and may say, only what the first promised. */
export const speaksNext = (plugin: string): boolean =>
  PLUGIN_API_NEXT && (hosted.plugins.find((one) => one.id === plugin)?.speaksNext ?? false);

export const hostedNow = (): Hosted => hosted;

export function useHosted(): Hosted {
  return useSyncExternalStore(
    (changed) => {
      listeners.add(changed);
      return () => listeners.delete(changed);
    },
    hostedNow,
    hostedNow,
  );
}

/** What Tisty's own buttons run: nothing a plugin draws comes through here. */
export function runCommand(plugin: string, asked: CommandRunArgs): Promise<unknown> {
  if (!runner) return Promise.reject(new Error("no plugin host"));
  pressedAnew(plugin);
  return runner(plugin, asked);
}
