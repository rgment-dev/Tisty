import type { ListCard, LiveWatchArgs, TaskCard, TasksListArgs } from "tisty-api";
import { eventually, type Mine } from "../sdk/simulated.mjs";
import { dayOf } from "../src/core/day.ts";

export type View = Awaited<ReturnType<Mine["open"]>>;

export const HOME = "01K00000000000000000000001";
export const WORK = "01K00000000000000000000002";
const PAINT = "01K00000000000000000000003";

export const list = (id: string, name: string, archived = false): ListCard => ({
  id,
  name,
  color: null,
  archived,
});

export const TODAY = dayOf(new Date());

export const task = (said: Partial<TaskCard> = {}): TaskCard => ({
  id: PAINT,
  title: "Paint",
  closed: false,
  closedAt: null,
  closedOn: said.closed ? TODAY : null,
  day: null,
  deadline: null,
  list: HOME,
  owner: "person",
  partOf: null,
  priority: null,
  tags: [],
  ...said,
});

const nameOf = ({ method, args }: LiveWatchArgs) =>
  method === "tasks.list" ? String((args as TasksListArgs).status) : "lists";

const settled = { answer: "done", things: [], print: null, review: null } as const;

export const answers = {
  "live.watch": (asked: LiveWatchArgs) => ({ watch: nameOf(asked) }),
  "tasks.update": settled,
  "tasks.close": settled,
};

/** Tells the view what it watches, as Tisty does when it changes. */
export const told = (
  mine: Mine,
  view: View,
  watch: "closed" | "lists" | "open",
  items: unknown[],
) => mine.ask(view, "live.changed", { watch, kind: "whole", value: { items, next: null } });

/** The board, with two lists and this task. */
export async function showing(mine: Mine, one: TaskCard): Promise<View> {
  const view = await mine.open("view.html");
  await eventually(() => mine.asked("live.watch").length === 3, "it watches all it shows");
  await told(mine, view, "lists", [list(HOME, "Home"), list(WORK, "Work")]);
  await told(mine, view, one.closed ? "closed" : "open", [one]);
  if (one.closed) await told(mine, view, "open", []);
  return view;
}

export const columnIn = (view: View, name: string) =>
  view.locator("section").filter({ has: view.getByRole("heading", { name }) });
