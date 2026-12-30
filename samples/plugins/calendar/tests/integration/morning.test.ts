import assert from "node:assert/strict";
import { test } from "node:test";
import type { ClockAlarm, ClockSetArgs } from "tisty-api";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { plus } from "../../src/core/days.ts";
import { answers, showing, TODAY, task } from "../month.ts";

const MORNING = "Tell me each morning";
const EACH_DAY = { count: 1, unit: "day" } as const;
const RANG = { alarm: MORNING, at: `${TODAY}T09:00`, late: false };
const TASKS = [task({ day: TODAY }), task({ id: "b", day: plus(TODAY, 1) }), task({ day: null })];
const DENIED = "What Tisty says of denied";

/** A Tisty that keeps the alarm it is asked for. */
function keeping(off = false) {
  let items: ClockAlarm[] = off ? [{ alarm: MORNING, every: EACH_DAY, next: null, off }] : [];
  return {
    ...answers,
    "clock.list": () => ({ items, next: null }),
    "clock.set": ({ alarm, when }: ClockSetArgs) => {
      if (off) return { answer: "declined" } as const;
      items = when === null ? [] : [{ alarm, every: EACH_DAY, next: when.at, off }];
      return { answer: "done" } as const;
    },
  };
}

test("clock.set answered: the notice is asked for, shows as on, and is taken back", async (t) => {
  const mine = await tisty(t, { answers: keeping() });
  const view = await showing(mine, []);
  await view.getByRole("checkbox", { name: MORNING }).click();
  await view.getByRole("checkbox", { name: MORNING, checked: true }).waitFor();
  assert.deepEqual(mine.asked("clock.set")[0]?.args, {
    alarm: MORNING,
    when: { at: `${TODAY}T09:00`, every: EACH_DAY },
  });
  const again = await mine.open("view.html");
  await again.getByRole("checkbox", { name: MORNING, checked: true }).click();
  await again.getByRole("checkbox", { name: MORNING, checked: false }).waitFor();
  assert.deepEqual(mine.asked("clock.set")[1]?.args, { alarm: MORNING, when: null });
});

test("a notice has its name in the words of the person, and keeps it in another language", async (t) => {
  for (const [off, name] of [
    [false, "Avisarme cada mañana"],
    [true, MORNING],
  ] as const) {
    const mine = await tisty(t, { answers: keeping(off), language: "es" });
    const view = await showing(mine, []);
    await view.getByRole("checkbox", { name: "Avisarme cada mañana" }).click();
    await eventually(() => mine.asked("clock.set").length === 1, "it is asked for");
    const asked = mine.asked("clock.set")[0]?.args as ClockSetArgs | undefined;
    assert.equal(asked?.alarm, name);
  }
});

test("a notice the person turned off in Settings stays off, and it says where to turn it on", async (t) => {
  const mine = await tisty(t, { answers: keeping(true) });
  const view = await showing(mine, []);
  const tick = view.getByRole("checkbox", { name: MORNING, checked: false });
  await tick.click();
  await view.getByRole("alert").getByText("You turned this notice off in Settings").waitFor();
  await tick.waitFor();
});

test("without clock.own the month still shows, with no notice", async (t) => {
  const mine = await tisty(t, { without: ["clock.own"], answers });
  const view = await showing(mine, [task()]);
  await view.getByText("Paint").waitFor();
  assert.equal(mine.asked("clock.list")[0]?.refused, "denied");
  assert.equal(await view.getByRole("alert").count(), 0);
  const tick = view.getByRole("checkbox", { name: MORNING });
  await tick.click();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(mine.asked("clock.set")[0]?.refused, "denied");
  assert.equal(await tick.isChecked(), false);
});

test("notices.show answered: it tells how many tasks the day has, of every page of them", async (t) => {
  const mine = await tisty(t, {
    answers: {
      ...answers,
      "tasks.list": ({ after }) =>
        after ? { items: [task({ day: TODAY })], next: null } : { items: TASKS, next: "2" },
    },
  });
  const index = await mine.open("index.html", { page: "main" });
  assert.ok((await mine.ask(index, "clock.rang", RANG)).ok);
  assert.deepEqual(mine.asked("notices.show")[0]?.args, {
    text: "You have 2 tasks for today.",
    open: { kind: "view", id: "month" },
  });
});

test("a day with no tasks is left in peace", async (t) => {
  const mine = await tisty(t, { answers });
  const index = await mine.open("index.html", { page: "main" });
  assert.ok((await mine.ask(index, "clock.rang", RANG)).ok);
  assert.equal(mine.asked("notices.show").length, 0);
});

test("tasks.list and notices.show denied: nothing is told", async (t) => {
  const list = { items: TASKS, next: null };
  const quiet = await tisty(t, {
    without: ["notices.show"],
    answers: { ...answers, "tasks.list": list },
  });
  const index = await quiet.open("index.html", { page: "main" });
  assert.equal((await quiet.ask(index, "clock.rang", RANG)).ok, false);
  const blind = await tisty(t, { answers: { ...answers, "tasks.list": refuses("denied") } });
  const other = await blind.open("index.html", { page: "main" });
  assert.equal((await blind.ask(other, "clock.rang", RANG)).ok, false);
  assert.equal(blind.asked("notices.show").length, 0);
});
