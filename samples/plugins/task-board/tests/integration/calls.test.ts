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

test("a task moves to another column with the keys, and stays where it was if they let go of it", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task());
  const paint = view.getByRole("button", { name: "Paint" });
  for (const key of ["Alt+ArrowRight", "Escape"]) await paint.press(key);
  assert.equal(mine.asked("tasks.update").length, 0);
  await paint.press("Alt+ArrowRight");
  assert.equal(await view.getByRole("status").innerText(), "Work");
  await paint.press("Enter");
  await eventually(() => mine.asked("tasks.update").length === 1, "its list is changed");
  assert.deepEqual(mine.asked("tasks.update")[0]?.args, { id, list: WORK });
  assert.equal(mine.asked("ui.open").length, 0);
});

test("the list of a task shows under the pointer or with the focus", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task());
  const where = view.getByRole("combobox", { name: "Column of Paint" });
  const seen = (opacity: string) => () =>
    where.evaluate((one, wanted) => getComputedStyle(one).opacity === wanted, opacity);
  await eventually(seen("0"), "it is out of the way");
  await view.getByRole("button", { name: "Paint" }).hover();
  await eventually(seen("1"), "the pointer shows it");
  await columnIn(view, "Work").hover();
  await eventually(seen("0"), "it goes away again");
  await where.focus();
  await eventually(seen("1"), "the focus shows it");
});

test("who moves a task with the keys goes with it, also when it is told first gone and then done", async (t) => {
  const mine = await tisty(t, { answers });
  const view = await showing(mine, task());
  const paint = view.getByRole("button", { name: "Paint" });
  const where = view.getByRole("combobox", { name: "Column of Paint" });
  const has = (one: typeof paint) => () =>
    one.evaluate((it) => it === document.activeElement).catch(() => false);
  await paint.focus();
  await told(mine, view, "open", [task({ list: WORK })]);
  await columnIn(view, "Work").getByText("Paint", { exact: true }).waitFor();
  await eventually(has(paint), "its title keeps the focus");
  await where.focus();
  await told(mine, view, "open", [task()]);
  await eventually(has(where), "its list keeps the focus");
  await told(mine, view, "open", []);
  await told(mine, view, "closed", [task({ closed: true })]);
  await eventually(has(paint), "it is found again once done");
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
