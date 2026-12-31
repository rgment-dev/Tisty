import { useSyncExternalStore } from "react";
import { pluginUndo, pluginUndoForget } from "../../api/plugins";
import { saidPlainly } from "../../refusal";
import { queued } from "../../saving";

export type Did =
  | "file-kept"
  | "task-changed"
  | "task-closed"
  | "task-reopened"
  | "doc-made"
  | "doc-changed"
  | "doc-moved"
  | "doc-archived"
  | "folder-made"
  | "entries-gone";

export interface Done {
  readonly did: Did;
  readonly title: string;
  /** How many, of what comes by several at once. */
  readonly count?: number;
}

/** Something a plugin did, and the ticket that takes it back. */
export interface Undoable {
  readonly plugin: string;
  readonly ticket: string;
  readonly done: readonly Done[];
}

export interface Notice {
  readonly plugin: string;
  readonly offers: readonly Undoable[];
  readonly at: number;
  readonly busy: boolean;
  /** Why what is left could not be undone. */
  readonly trouble?: string;
}

let shown: readonly Notice[] = [];
const listeners = new Set<() => void>();

const noticeOf = (plugin: string) => shown.find((one) => one.plugin === plugin);

// Each notice stays where it stands, so a press never lands on that of another plugin.
function put(plugin: string, next?: Notice) {
  const at = shown.findIndex((one) => one.plugin === plugin);
  const instead = next ? [next] : [];
  shown =
    at < 0 ? [...shown, ...instead] : [...shown.slice(0, at), ...instead, ...shown.slice(at + 1)];
  for (const one of listeners) one();
}

// A plugin that does several things in a row gets one notice that grows, and one press undoes all it tells.
export function offered(undoable: Undoable, at = Date.now()) {
  const had = noticeOf(undoable.plugin);
  put(undoable.plugin, {
    plugin: undoable.plugin,
    offers: [...(had?.offers ?? []), undoable],
    at,
    busy: had?.busy ?? false,
  });
}

export function letGo(plugin: string) {
  const had = noticeOf(plugin);
  if (!had || had.busy) return;
  put(plugin);
  void pluginUndoForget(had.offers.map((one) => one.ticket)).catch(() => undefined);
}

// The last thing first, as each was done over the one before. One that cannot be undone never keeps the others.
export async function undoAll(plugin: string): Promise<void> {
  const had = noticeOf(plugin);
  if (!had || had.busy) return;
  put(plugin, { ...had, busy: true });
  const undone = new Set<string>();
  let trouble: string | undefined;
  for (const { ticket } of [...had.offers].reverse()) {
    try {
      await queued("plugin undo", () => pluginUndo(ticket));
      undone.add(ticket);
    } catch (problem) {
      trouble ??= saidPlainly(problem);
    }
  }
  const { offers, at } = noticeOf(plugin) ?? had;
  const left = offers.filter((one) => !undone.has(one.ticket));
  put(
    plugin,
    left.length > 0
      ? { plugin, offers: left, at, busy: false, ...(trouble !== undefined && { trouble }) }
      : undefined,
  );
}

export function useUndoing(): readonly Notice[] {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => listeners.delete(listener);
    },
    () => shown,
    () => shown,
  );
}
