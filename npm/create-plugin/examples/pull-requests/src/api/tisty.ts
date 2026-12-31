import { call, Refused, unminded } from "../../sdk/bridge.ts";
import { watch } from "../../sdk/live.ts";
import { type Pull, titleOf } from "../core/answer.ts";
import { type Settings, settingsIn } from "../core/settings.ts";
import type { State } from "../core/state.ts";

const KEY = "state";
let held: State | null = null;
let isKept = true;

/** How the last check went, here or in the other page. What Tisty could not keep is still known here. */
export async function readState(): Promise<State | null> {
  if (!isKept) return held;
  try {
    held = (await call("store.get", { key: KEY })).value as State | null;
  } catch (why) {
    console.warn("the last check could not be read", why);
  }
  return held;
}

/** Tells how the last check went, now and after each one, whichever page made it. */
export function watchState(hear: (state: State | null) => void): void {
  unminded(
    watch("store.get", { key: KEY }, (stored) => {
      if (stored && isKept) hear(stored.value as State | null);
    }),
  );
}

export async function keepState(state: State): Promise<void> {
  held = state;
  try {
    await call("store.set", { key: KEY, value: state });
    isKept = true;
  } catch (why) {
    isKept = false;
    console.warn("this check could not be kept", why);
  }
}

export const readSettings = async (): Promise<Settings | null> =>
  settingsIn(await call("settings.get", {}));

/**
 * Adds the task of each pull request, the oldest first, and tells whether all have theirs. Tisty
 * knows by `source` which ones already do, so asking again adds nothing.
 */
export async function addTasks(pulls: readonly Pull[], list: string | null): Promise<boolean> {
  try {
    for (const pull of pulls.toSorted((one, other) => one.number - other.number)) {
      const task = { title: titleOf(pull), source: pull.url };
      await call("tasks.create", list === null ? task : { ...task, list });
    }
    return true;
  } catch (error) {
    // Tisty takes a few tasks at a time, and the rest go in the next check.
    if (error instanceof Refused && error.why === "busy") return false;
    throw error;
  }
}

/** Puts a 1 beside the plugin in the sidebar while something is wrong. */
export function markTrouble(isWrong: boolean): void {
  const count = isWrong ? 1 : 0;
  unminded(call("ui.setItems", { items: [{ kind: "view", id: "status", count }] }));
}

export function openSettings(): void {
  unminded(call("ui.open", { kind: "settings" }));
}
