import type { FileEvent, TaskCard } from "tisty-api";
import { hello, onAsked, Refused, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { chooseEvents } from "./api/events.ts";
import { setMorning, wantsMorning } from "./api/morning.ts";
import { complete, openTask, putOn } from "./api/tasks.ts";
import { dayOf, lastMonth, nextMonth } from "./core/days.ts";
import { bar } from "./ui/bar.ts";
import { monthView } from "./ui/month.ts";
import { wordsIn } from "./words/index.ts";

const today = () => dayOf(new Date());
let day = today();
let tasks: readonly TaskCard[] = [];
let events: readonly FileEvent[] = [];
let isTold = false;

const words = () => wordsIn(document.documentElement.lang);
const why = made("p", { className: "trouble", role: "alert" });

const drawBar = bar({
  last: () => show(lastMonth(day)),
  next: () => show(nextMonth(day)),
  today: () => show(today()),
  chooseEvents: () =>
    tried(async () => {
      events = (await chooseEvents()) ?? events;
    }),
  setMorning: (isWanted) =>
    tried(async () => {
      await setMorning(isWanted, today());
      isTold = isWanted;
    }),
});
const drawMonth = monthView({
  complete: (id) => tried(() => complete(id)),
  move: (id, when) => tried(() => putOn(id, when)),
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

function show(other: string) {
  day = other;
  draw();
}

function draw() {
  const month = drawMonth({ day, today: today(), tasks, events }, words());
  place(document.body, [why.hasChildNodes() ? why : null, drawBar(day, isTold, words()), month]);
}

async function readMorning() {
  try {
    isTold = await wantsMorning();
  } catch (error) {
    // Without its own store the month works the same, with no notice.
    if (!(error instanceof Refused)) throw error;
  }
}

onAsked("look.changed", draw);
await hello;
draw();
await tried(() =>
  Promise.all([
    readMorning(),
    watch("tasks.list", {}, (value) => {
      if (value) tasks = value.items;
      draw();
    }),
  ]),
);
