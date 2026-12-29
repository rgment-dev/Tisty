import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { plus } from "../../src/core/days.ts";
import { answers, dayIn, MIDDLE, PAINT, showing, task } from "../month.ts";

const DENIED = "What Tisty says of denied";

test("tasks.update answered: a task dragged to a day goes there with its hour", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, [task({ day: `${MIDDLE}T09:30` })]);
  const paint = view.getByRole("button", { name: "09:30 Paint" });
  await paint.dragTo(dayIn(view, plus(MIDDLE, 2)));
  await eventually(() => mine.asked("tasks.update").length === 1, "its day is changed");
  const day = `${plus(MIDDLE, 2)}T09:30`;
  assert.deepEqual(mine.asked("tasks.update")[0]?.args, { id: PAINT, day });
});

test("a task moves with the keyboard, a day or a week at a time", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, [task({ day: null, deadline: MIDDLE })]);
  const paint = view.getByRole("button", { name: "Paint" });
  await paint.press("ArrowRight");
  await paint.press("Alt+ArrowDown");
  await eventually(() => mine.asked("tasks.update").length === 1, "its day is changed");
  assert.deepEqual(mine.asked("tasks.update")[0]?.args, { id: PAINT, day: plus(MIDDLE, 7) });
});

test("without tasks.change the month still shows, and the move says why it cannot", async (t) => {
  const mine = await tisty(t, { without: ["tasks.change"], answers });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Paint" }).press("Alt+ArrowLeft");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await dayIn(view, MIDDLE).getByText("Paint").waitFor();
});

test("tasks.close answered: a task ticked is completed", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, [task()]);
  await view.getByRole("checkbox", { name: "Complete Paint" }).click();
  await eventually(() => mine.asked("tasks.close").length === 1, "it is completed");
  assert.deepEqual(mine.asked("tasks.close")[0]?.args, { id: PAINT });
});

test("without tasks.close the task stays, unticked", async (t) => {
  const mine = await tisty(t, { without: ["tasks.close"], answers });
  const view = await showing(mine, [task()]);
  const tick = view.getByRole("checkbox", { name: "Complete Paint" });
  await tick.click();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(await tick.isChecked(), false);
});

test("places.ask and files.read answered: every event of the file shows on its day", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await dayIn(view, MIDDLE).getByText("18:30 Event b").waitFor();
  await dayIn(view, MIDDLE).getByText("Event a").waitFor();
  const asked = { kind: "files", uses: ["read"], once: true, endings: ["ics"] };
  assert.deepEqual(mine.asked("places.ask")[0]?.args, asked);
});

test("a person who chooses no file loses nothing", async (t) => {
  const none = { answer: "declined", items: [] } as const;
  const mine = await tisty(t, { answers: { ...answers, "places.ask": none } });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await eventually(() => mine.asked("places.ask").length === 1, "it is asked for");
  assert.equal(await view.getByRole("alert").count(), 0);
  assert.equal(mine.asked("files.read").length, 0);
});

test("without files.pick no file is asked for, and it says why", async (t) => {
  const mine = await tisty(t, { without: ["files.pick"], answers });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.equal(mine.asked("places.ask")[0]?.refused, "denied");
});

test("files.read denied: it says why, and the tasks stay", async (t) => {
  const mine = await tisty(t, { answers: { ...answers, "files.read": refuses("denied") } });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Show a calendar file" }).click();
  await view.getByRole("alert").getByText(DENIED).waitFor();
  await dayIn(view, MIDDLE).getByText("Paint").waitFor();
});

test("ui.open: a task pressed is opened, and a no changes nothing", async (t) => {
  for (const without of [[], ["ui.open"]]) {
    const mine = await tisty(t, { without, answers });
    const view = await showing(mine, [task()]);
    await view.getByRole("button", { name: "Paint" }).click();
    await eventually(() => mine.asked("ui.open").length === 1, "it is asked for");
    assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "task", id: PAINT });
    assert.equal(await view.getByRole("alert").count(), 0);
  }
});

test("tasks.list denied: the month still shows, and it says why it is empty", async (t) => {
  const mine = await tisty(t, { without: ["tasks.read"], answers });
  const view = await mine.open("view.html");
  await view.getByRole("alert").getByText(DENIED).waitFor();
  assert.ok((await view.getByRole("gridcell").count()) > 27);
});
