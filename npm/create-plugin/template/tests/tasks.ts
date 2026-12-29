import type { Frame } from "playwright-core";
import type { TaskCard } from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";

let made = 0;

/** An open task with this title, and whatever else a test needs of it. */
export function task(title: string, more: Partial<TaskCard> = {}): TaskCard {
  made += 1;
  return {
    id: `task-${made}`,
    title,
    closed: false,
    closedAt: null,
    closedOn: null,
    day: null,
    deadline: null,
    list: null,
    owner: "person",
    partOf: null,
    priority: null,
    tags: [],
    ...more,
  };
}

/** Tells the view its open tasks, as Tisty does each time they change. Null, when they can no longer be read. */
export const told = (mine: Mine, view: Frame, items: readonly TaskCard[] | null) =>
  mine.ask(view, "live.changed", {
    watch: "w-1",
    kind: items ? "whole" : "over",
    value: items && { items, next: null },
  });
