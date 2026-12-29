import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { plus } from "../../src/core/days.ts";
import { answers, showing, TODAY, task } from "../month.ts";

const MORNING = "Tell me each morning";
const RANG = { alarm: "morning", at: `${TODAY}T09:00`, late: false };
const TASKS = [task({ day: TODAY }), task({ id: "b", day: plus(TODAY, 1) }), task({ day: null })];
const DENIED = "What Tisty says of denied";

test("clock.set answered: the notice is asked for, remembered, and taken back", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, []);
  await view.getByRole("checkbox", { name: MORNING }).click();
  await view.getByRole("checkbox", { name: MORNING, checked: true }).waitFor();
  const every = { count: 1, unit: "day" };
  assert.deepEqual(mine.asked("clock.set")[0]?.args, {
    alarm: "morning",
    when: { at: `${TODAY}T09:00`, every },
  });
  const again = await mine.open("view.html");
  const tick = again.getByRole("checkbox", { name: MORNING, checked: true });
  await tick.click();
  await eventually(() => mine.asked("clock.set").length === 2, "it is taken back");
  assert.deepEqual(mine.asked("clock.set")[1]?.args, { alarm: "morning", when: null });
});

for (const without of ["clock.own", "store.own"]) {
  test(`without ${without} the month still shows, with no notice`, async (t) => {
    const mine = await tisty(t, { without: [without], answers });
    const view = await showing(mine, [task()]);
    await view.getByText("Paint").waitFor();
    assert.equal(await view.getByRole("alert").count(), 0);
    const tick = view.getByRole("checkbox", { name: MORNING });
    await tick.click();
    await view.getByRole("alert").getByText(DENIED).waitFor();
    assert.equal(await tick.isChecked(), false);
    assert.equal(mine.asked("clock.set").filter(({ refused }) => refused === null).length, 0);
    const kept = mine.asked("store.set").filter(({ refused }) => refused === null);
    assert.notDeepEqual(kept.at(-1)?.args, { key: "morning", value: true });
  });
}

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
