import { useSyncExternalStore } from "react";
import { type Kept, pluginKept, pluginsListed, pluginsPaused } from "../../api/pluginKeeping";
import { letBe, shutFor } from "../kept/keeping";
import { openPlugins } from "../kept/opened";
import { drew, type Undrawn } from "./missing";

const TOLD = "tisty.pluginsWaitingTold";
const NONE: readonly Kept[] = [];

export const AGENTS_FOLDER = { folder: "agents" } as const satisfies Undrawn;

let waiting = NONE;
let asked = 0;
const listeners = new Set<() => void>();

const listens = (changed: () => void) => {
  listeners.add(changed);
  return () => void listeners.delete(changed);
};

const changed = (next: readonly Kept[]) => {
  waiting = next;
  for (const one of listeners) one();
};

/** Paused by something the person did not do: not one they turned off, nor one they took a permission from. */
export const awaitsPerson = ({ row, paused }: Pick<Kept, "row" | "paused">): boolean =>
  !row.turnedOff &&
  row.standing !== "short" &&
  shutFor(row, paused).some(({ state }) => state === "pluginPaused");

async function lookFor(): Promise<readonly Kept[]> {
  const { plugins, community } = await pluginsListed();
  const shut = plugins.filter(
    (row) =>
      letBe(row, community) && !row.turnedOff && !openPlugins().some((one) => one.id === row.id),
  );
  if (shut.length === 0) return NONE;
  // Asked once for all: each answer reads every package that came with Tisty.
  const paused = (await pluginsPaused().catch(() => null)) ?? [];
  const waits = shut.filter((row) =>
    awaitsPerson({ row, paused: paused.find(({ id }) => id === row.id) ?? null }),
  );
  const kept = await Promise.all(waits.map(({ id }) => pluginKept(id).catch(() => null)));
  return kept.filter((one): one is Kept => !!one && awaitsPerson(one));
}

/** Only the last answer asked for counts; one that is lost leaves what was known. */
export async function readWaiting(): Promise<readonly Kept[]> {
  asked += 1;
  const mine = asked;
  const found = await lookFor().catch(() => waiting);
  if (mine === asked && (found.length > 0 || waiting.length > 0)) changed(found);
  return found;
}

export const useWaiting = (): readonly Kept[] =>
  useSyncExternalStore(
    listens,
    () => waiting,
    () => waiting,
  );

export const useWaitsFor = (undrawn: Undrawn): boolean =>
  useWaiting().some((one) => drew(one, undrawn));

/** What it waits for: another version, or another reason, is told anew. */
export const waitOf = ({ row, paused }: Kept): string =>
  [row.id, paused?.version ?? row.version, paused ? "asks" : (row.withdrawn?.reason ?? row.why)]
    .filter(Boolean)
    .join(" ");

export const waitsTold = (): readonly string[] => {
  try {
    const said: unknown = JSON.parse(localStorage.getItem(TOLD) ?? "[]");
    return Array.isArray(said) ? said.filter((one): one is string => typeof one === "string") : [];
  } catch {
    return [];
  }
};

export const tellWaits = (told: readonly Kept[]): void => {
  try {
    localStorage.setItem(TOLD, JSON.stringify(told.map(waitOf)));
  } catch {}
};
