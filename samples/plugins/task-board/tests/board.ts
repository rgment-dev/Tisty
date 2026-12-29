import type { ListCard, TaskCard } from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";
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

const settled = { answer: "done", things: [], print: null, review: null } as const;

export const answers = {
  "tasks.listLists": { items: [list(HOME, "Home"), list(WORK, "Work")], next: null },
  "tasks.list": { items: [] as TaskCard[], next: null },
  "tasks.update": settled,
  "tasks.close": settled,
};

/** Tells the view of its tasks, as Tisty does when they change. */
export const told = (mine: Mine, view: View, status: "closed" | "open", items: TaskCard[]) =>
  mine.change(view, "tasks.list", { items, next: null }, { args: { status } });

/** The board, with two lists and this task. */
export async function showing(mine: Mine, one: TaskCard): Promise<View> {
  const view = await mine.open("view.html");
  await told(mine, view, one.closed ? "closed" : "open", [one]);
  return view;
}

export const columnIn = (view: View, name: string) =>
  view.locator("section").filter({ has: view.getByRole("heading", { name }) });
