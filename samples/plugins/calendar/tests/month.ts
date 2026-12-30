import type { TaskCard } from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";
import { dayOf, firstOf, plus } from "../src/core/days.ts";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const TODAY = dayOf(new Date());
/** A day of this month with room for a week on each side. */
export const MIDDLE = plus(firstOf(TODAY), 14);
export const PAINT = "01K00000000000000000000003";

export const task = (said: Partial<TaskCard> = {}): TaskCard => ({
  id: PAINT,
  title: "Paint",
  closed: false,
  closedAt: null,
  closedOn: null,
  day: MIDDLE,
  deadline: null,
  list: null,
  owner: "person",
  partOf: null,
  priority: null,
  tags: [],
  ...said,
});

const settled = { answer: "done", things: [], print: null, review: null } as const;

export const answers = {
  "tasks.list": { items: [] as TaskCard[], next: null },
  "tasks.update": settled,
  "tasks.close": settled,
  "clock.list": { items: [], next: null },
  "clock.set": { answer: "done" },
} as const;

/** The month of today, with these tasks. */
export async function showing(mine: Mine, tasks: TaskCard[]): Promise<View> {
  const view = await mine.open("view.html");
  await told(mine, view, tasks);
  return view;
}

export const told = (mine: Mine, view: View, items: TaskCard[]) =>
  mine.change(view, "tasks.list", { items, next: null });

export const dayIn = (view: View, day: string) =>
  view.getByRole("gridcell").filter({ has: view.locator(`time[datetime="${day}"]`) });
