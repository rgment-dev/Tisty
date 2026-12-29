import type { ListCard, TaskCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "./api/live.ts";
import { openTask, take } from "./api/tasks.ts";
import { columnsOf } from "./core/columns.ts";
import { dayOf } from "./core/day.ts";
import { stepsTo } from "./core/steps.ts";
import { board } from "./ui/board.ts";
import { wordsIn } from "./words/index.ts";

let lists: readonly ListCard[] | null = null;
let open: readonly TaskCard[] | null = null;
let done: readonly TaskCard[] = [];

const words = () => wordsIn(document.documentElement.lang);
const why = made("p", { className: "trouble", role: "alert" });
const loading = made("p");

const drawBoard = board({
  move: (task, column) => tried(() => take(stepsTo(task, column))),
  open: openTask,
});

async function tried(work: () => Promise<unknown>) {
  why.replaceChildren();
  try {
    await work();
  } catch (error) {
    why.replaceChildren(saidOf(error) ?? words().failed);
  }
  draw();
}

function draw() {
  const today = dayOf(new Date());
  // It was asked for once, and the board may stay open past midnight.
  const doneToday = done.filter(({ closedOn }) => closedOn === today);
  const isRead = lists !== null && open !== null;
  loading.textContent = words().loading;
  const shown = isRead
    ? drawBoard(columnsOf(lists ?? [], [...(open ?? []), ...doneToday]), words())
    : null;
  const isWaiting = !isRead && !why.hasChildNodes();
  place(document.body, [why.hasChildNodes() ? why : null, isWaiting ? loading : null, shown]);
}

onAsked("look.changed", draw);
await hello;
draw();
await tried(() =>
  Promise.all([
    watch("tasks.listLists", {}, (kind, value) => {
      if (kind !== "over") lists = value.items;
      draw();
    }),
    watch("tasks.list", { status: "open" }, (kind, value) => {
      if (kind !== "over") open = value.items;
      draw();
    }),
    watch("tasks.list", { status: "closed", from: dayOf(new Date()) }, (kind, value) => {
      if (kind !== "over") done = value.items;
      draw();
    }),
  ]),
);
