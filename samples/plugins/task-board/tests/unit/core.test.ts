import assert from "node:assert/strict";
import { test } from "node:test";
import { columnsOf, DONE, NO_LIST } from "../../src/core/columns.ts";
import { dayOf } from "../../src/core/day.ts";
import { stepsTo } from "../../src/core/steps.ts";
import { wordsIn } from "../../src/words/index.ts";
import { HOME, list, task, WORK } from "../board.ts";

test("each task is in the column of its list, and what is done in the last", () => {
  const tasks = [task(), task({ id: "b", list: null }), task({ id: "c", closed: true })];
  const columns = columnsOf([list(HOME, "Home"), list(WORK, "Work")], tasks);
  assert.deepEqual(
    columns.map(({ id, tasks: some }) => [id, some.length]),
    [
      [NO_LIST, 1],
      [HOME, 1],
      [WORK, 0],
      [DONE, 1],
    ],
  );
});

test("a list put away shows only while it has tasks, and a part goes with its whole", () => {
  const away = [list(HOME, "Home", true), list(WORK, "Work", true)];
  const columns = columnsOf(away, [task(), task({ id: "b", list: WORK, partOf: "a" })]);
  assert.deepEqual(
    columns.map(({ id }) => id),
    [NO_LIST, HOME, DONE],
  );
});

test("a task goes to a column in the fewest steps", () => {
  const { id } = task();
  assert.deepEqual(stepsTo(task(), HOME), []);
  assert.deepEqual(stepsTo(task(), WORK), [{ does: "move", id, list: WORK }]);
  assert.deepEqual(stepsTo(task(), NO_LIST), [{ does: "move", id, list: null }]);
  assert.deepEqual(stepsTo(task(), DONE), [{ does: "close", id }]);
  assert.deepEqual(stepsTo(task({ closed: true }), DONE), []);
  assert.deepEqual(stepsTo(task({ closed: true }), HOME), [{ does: "reopen", id }]);
  assert.deepEqual(stepsTo(task({ closed: true }), WORK), [
    { does: "reopen", id },
    { does: "move", id, list: WORK },
  ]);
});

test("a day is the one it is here, with two digits for each part", () => {
  assert.equal(dayOf(new Date(2026, 0, 5, 23, 59)), "2026-01-05");
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  const said = ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).column(wordsIn(one).done, 2));
  assert.deepEqual(said, [
    "Done today (2)",
    "Hechas hoy (2)",
    "Faites aujourd'hui (2)",
    "Done today (2)",
  ]);
  assert.deepEqual(
    ["en", "es", "fr"].map((one) => wordsIn(one).moveTo("A")),
    ["Column of A", "Columna de A", "Colonne de A"],
  );
});
