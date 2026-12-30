import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, tisty } from "../../sdk/simulated.mjs";
import { plus } from "../../src/core/days.ts";
import { answers, dayIn, MIDDLE, PAINT, showing, task, told } from "../month.ts";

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

test("a task goes from day to day with the keyboard, and the person with it", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, [task({ day: null, deadline: MIDDLE })]);
  const paint = view.getByRole("button", { name: "Paint" });
  await paint.press("ArrowDown");
  await paint.press("Alt+ArrowUp");
  await paint.press("ArrowDown");
  await paint.press("ArrowDown");
  assert.equal(mine.asked("tasks.update").length, 0);
  await paint.press("Enter");
  await eventually(() => mine.asked("tasks.update").length === 1, "its day is changed");
  assert.deepEqual(mine.asked("tasks.update")[0]?.args, { id: PAINT, day: plus(MIDDLE, 7) });
  await told(mine, view, [task({ day: plus(MIDDLE, 7) })]);
  await dayIn(view, plus(MIDDLE, 7)).getByText("Paint").waitFor();
  const isHeld = () => paint.evaluate((one) => one === document.activeElement);
  await eventually(isHeld, "it keeps the focus");
});

test("without tasks.change the month still shows, and the move says why it cannot", async (t) => {
  const mine = await tisty(t, { without: ["tasks.change"], answers });
  const view = await showing(mine, [task()]);
  await view.getByRole("button", { name: "Paint" }).press("Alt+ArrowUp");
  await view.getByRole("button", { name: "Paint" }).press("Enter");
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
