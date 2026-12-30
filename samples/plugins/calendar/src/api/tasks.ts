import type { TaskCard } from "tisty-api";
import { call, unminded } from "../../sdk/bridge.ts";

export async function openTasks(): Promise<TaskCard[]> {
  const tasks: TaskCard[] = [];
  let after: string | null = null;
  do {
    const page: { items: readonly TaskCard[]; next: string | null } = await call(
      "tasks.list",
      after === null ? {} : { after },
    );
    tasks.push(...page.items);
    after = page.next;
  } while (after !== null);
  return tasks;
}

/** Leaves the deadline alone: moving a task says when to do it, not when it is due. */
export const putOn = (id: string, day: string) => call("tasks.update", { id, day });

export const complete = (id: string) => call("tasks.close", { id });

export const openTask = (id: string): void => unminded(call("ui.open", { kind: "task", id }));

export const tellOfDay = (text: string) =>
  call("notices.show", { text, open: { kind: "view", id: "month" } });
