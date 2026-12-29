import type { FileEvent, FileRead, TaskCard } from "tisty-api";
import { eventually, type Mine } from "../sdk/simulated.mjs";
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

const event = (id: string, startsAt: string): FileEvent => ({
  id,
  title: `Event ${id}`,
  startsAt,
  endsAt: null,
  location: null,
  text: null,
});

const page = (items: FileEvent[], next: string | null): FileRead => ({
  of: { place: "file" },
  content: { form: "events", items },
  print: "0",
  veiled: 0,
  unchecked: false,
  next,
});

const settled = { answer: "done", things: [], print: null, review: null } as const;
const place = {
  place: "file",
  title: "home.ics",
  kind: "files",
  uses: ["read"],
  once: true,
  state: "ready",
} as const;

export const answers = {
  "live.watch": { watch: "tasks" },
  "tasks.update": settled,
  "tasks.close": settled,
  "clock.list": { items: [], next: null },
  "clock.set": { answer: "done" },
  "places.ask": { answer: "done", items: [place] },
  "files.read": ({ after }: { after?: string }) =>
    after ? page([event("b", `${MIDDLE}T18:30`)], null) : page([event("a", MIDDLE)], "2"),
} as const;

/** The month of today, with these tasks. */
export async function showing(mine: Mine, tasks: TaskCard[]): Promise<View> {
  const view = await mine.open("view.html");
  await eventually(() => mine.asked("live.watch").length === 1, "it watches the tasks");
  await told(mine, view, tasks);
  return view;
}

export const told = (mine: Mine, view: View, items: TaskCard[]) =>
  mine.ask(view, "live.changed", { watch: "tasks", kind: "whole", value: { items, next: null } });

export const dayIn = (view: View, day: string) =>
  view.getByRole("gridcell").filter({ has: view.locator(`time[datetime="${day}"]`) });
