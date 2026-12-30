import assert from "node:assert/strict";
import { test } from "node:test";
import {
  dayOf,
  daysAround,
  lastMonth,
  movedTo,
  nextMonth,
  plus,
  whenOf,
} from "../../src/core/days.ts";
import { wordsIn } from "../../src/words/index.ts";

test("a day is the one it is here, and the next one crosses the month and the year", () => {
  assert.equal(dayOf(new Date(2026, 0, 5, 23, 59)), "2026-01-05");
  assert.equal(plus("2026-12-31", 1), "2027-01-01");
  assert.equal(plus("2028-03-01", -1), "2028-02-29");
});

test("from any day of a month, the next and the last begin on their first", () => {
  assert.equal(nextMonth("2026-01-31"), "2026-02-01");
  assert.equal(nextMonth("2026-12-05"), "2027-01-01");
  assert.equal(lastMonth("2026-03-31"), "2026-02-01");
  assert.equal(lastMonth("2026-01-01"), "2025-12-01");
});

test("a month shows in whole weeks, from the day its language begins them", () => {
  const monday = daysAround("2026-12-09", 1);
  assert.deepEqual([monday[0], monday.at(-1), monday.length], ["2026-11-30", "2027-01-03", 35]);
  const sunday = daysAround("2026-12-09", 0);
  assert.deepEqual([sunday[0], sunday.at(-1), sunday.length], ["2026-11-29", "2027-01-02", 35]);
  assert.equal(daysAround("2026-02-10", 0).length, 28);
});

test("a task moved keeps its hour, and shows on its day before the one it is due by", () => {
  assert.equal(movedTo("2026-12-21T09:30", "2026-12-24"), "2026-12-24T09:30");
  assert.equal(movedTo("2026-12-21", "2026-12-24"), "2026-12-24");
  assert.equal(whenOf({ day: "2026-12-21", deadline: "2026-12-24" }), "2026-12-21");
  assert.equal(whenOf({ day: null, deadline: "2026-12-24" }), "2026-12-24");
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.deepEqual(
    ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).today(1)),
    [
      "You have 1 task for today.",
      "Tienes 1 tarea para hoy.",
      "Vous avez 1 tâche pour aujourd'hui.",
      "You have 1 task for today.",
    ],
  );
  assert.deepEqual(
    ["en", "es", "fr"].map((one) => wordsIn(one).today(2)),
    [
      "You have 2 tasks for today.",
      "Tienes 2 tareas para hoy.",
      "Vous avez 2 tâches pour aujourd'hui.",
    ],
  );
  assert.equal(wordsIn("fr").complete("A"), "Terminer A");
  assert.equal(wordsIn("es").month("2026-12-01"), "diciembre de 2026");
});
