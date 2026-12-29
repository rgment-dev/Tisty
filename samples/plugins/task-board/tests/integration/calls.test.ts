import assert from "node:assert/strict";
import { test } from "node:test";
import { eventually, refuses, tisty } from "../../sdk/simulated.mjs";
import { answers, columnIn, HOME, showing, task, told, WORK } from "../board.ts";

const { id } = task();
const DENIED = "What Tisty says of denied";

test("tasks.update answered: a task dragged to a column goes to its list", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task());
  await view.getByRole("button", { name: "Paint" }).dragTo(columnIn(view, "Work"));
  await eventually(() => mine.asked("tasks.update").length === 1, "its list is changed");
  assert.deepEqual(mine.asked("tasks.update")[0]?.args, { id, list: WORK });
  await columnIn(view, "Home").getByText("Paint", { exact: true }).waitFor();
  await told(mine, view, "open", [task({ list: WORK })]);
  await columnIn(view, "Work").getByText("Paint", { exact: true }).waitFor();
});

test("tasks.close answered: one done is opened again in the column it is taken to", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task({ closed: true }));
  await view.getByRole("combobox", { name: "Column of Paint" }).selectOption("Work");
  await eventually(() => mine.asked("tasks.update").length === 1, "it is moved");
  assert.deepEqual(mine.asked("tasks.close")[0]?.args, { id, reopen: true });
});

for (const [permission, method, column] of [
  ["tasks.change", "tasks.update", "Work"],
  ["tasks.close", "tasks.close", "Done today"],
] as const) {
  test(`without ${permission} the board still shows, and the move says why it cannot`, async (t) => {
    const mine = await tisty(t, { without: [permission], answers });
    const view = await showing(mine, task());
    const where = view.getByRole("combobox", { name: "Column of Paint" });
    await where.selectOption(column);
    await view.getByRole("alert").getByText(DENIED).waitFor();
    assert.equal(mine.asked(method)[0]?.refused, "denied");
    assert.equal(await where.inputValue(), HOME);
    await columnIn(view, "Home").getByText("Paint", { exact: true }).waitFor();
  });
}

test("ui.open answered: a task pressed is opened", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task());
  await view.getByRole("button", { name: "Paint" }).click();
  await eventually(() => mine.asked("ui.open").length === 1, "it is opened");
  assert.deepEqual(mine.asked("ui.open")[0]?.args, { kind: "task", id });
});

test("ui.open denied: the board stays as it was", async (t) => {
  const mine = await tisty(t, { without: ["ui.open"], answers });
  const view = await showing(mine, task());
  await view.getByRole("button", { name: "Paint" }).click();
  await eventually(() => mine.asked("ui.open")[0]?.refused === "denied", "Tisty says no");
  assert.equal(await view.getByRole("alert").count(), 0);
});

for (const method of ["tasks.list", "tasks.listLists"] as const) {
  test(`${method} denied: it says why instead of an empty board`, async (t) => {
    const mine = await tisty(t, { answers: { ...answers, [method]: refuses("denied") } });
    const view = await mine.open("view.html");
    await view.getByRole("alert").getByText(DENIED).waitFor();
    assert.equal(await view.getByRole("heading").count(), 0);
  });
}

test("what was done on another day leaves the board", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task({ closed: true, closedOn: "2026-01-01" }));
  await view.getByRole("heading", { name: "Done today (0)" }).waitFor();
});

test("with the keyboard a task moves only to the column chosen in the open list", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task({ list: null }));
  const where = view.getByRole("combobox", { name: "Column of Paint" });
  for (const key of ["ArrowDown", "End", "W"]) await where.press(key);
  assert.equal(mine.asked("tasks.update").length + mine.asked("tasks.close").length, 0);
  await where.press("Space");
  for (const key of ["ArrowDown", "ArrowDown", "Enter"]) await view.page().keyboard.press(key);
  await eventually(() => mine.asked("tasks.update").length === 1, "it is moved once");
  assert.deepEqual(mine.asked("tasks.update")[0]?.args, { id, list: WORK });
});
