import type { TaskCard } from "tisty-api";
import { call } from "../../sdk/bridge.ts";
import { watch } from "../../sdk/live.ts";

/**
 * Reads the open tasks, and again each time they change. `hear` gets null when they can no longer be
 * read. What it gives back stops it.
 */
export const watchOpenTasks = (
  hear: (tasks: readonly TaskCard[] | null) => void,
): Promise<() => void> => watch("tasks.list", {}, (value) => hear(value ? value.items : null));

/** How many tasks are open. Tisty gives some at a time, and `next` says where to go on. */
export async function countOpenTasks(): Promise<number> {
  let count = 0;
  let after: string | null = null;
  do {
    const { items, next }: { items: readonly TaskCard[]; next: string | null } = await call(
      "tasks.list",
      after === null ? {} : { after },
    );
    count += items.length;
    after = next;
  } while (after !== null);
  return count;
}

export async function openTask(id: string): Promise<void> {
  await call("ui.open", { kind: "task", id });
}

export async function createTask(title: string): Promise<void> {
  await call("tasks.create", { title });
}
