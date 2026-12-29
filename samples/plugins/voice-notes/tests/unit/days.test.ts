import assert from "node:assert/strict";
import { test } from "node:test";
import { before, latestOf, withSound, writtenOn } from "../../src/core/days.ts";
import { wordsIn } from "../../src/words/index.ts";
import { entry } from "../notes.ts";

test("the latest twenty days show, the last one first, and what is no day does not", () => {
  const days = Array.from({ length: 25 }, (_, at) => `2026-01-${String(at + 1).padStart(2, "0")}`);
  const latest = latestOf([entry(null), ...days.map((day) => entry(day))]);
  assert.deepEqual(
    [latest.length, latest[0]?.day, latest.at(-1)?.day],
    [20, "2026-01-25", "2026-01-06"],
  );
});

test("two entries of one day are told apart, and stay the same as more come", () => {
  const twice = [entry("2026-01-01", "a"), entry("2026-01-01", "b")];
  const keys = latestOf(twice).map(({ key }) => key);
  assert.deepEqual(keys, ["2026-01-01 2", "2026-01-01 1"]);
  const more = latestOf([...twice, entry("2026-01-02")]).map(({ key }) => key);
  assert.deepEqual(more.slice(1), keys);
});

test("a week back crosses the year", () => {
  assert.equal(before("2026-01-03", 6), "2025-12-28");
});

test("only the days something was written on count", () => {
  const day = { day: "", reads: 3, runs: 0, failed: 0, words: 9 };
  assert.equal(
    writtenOn([
      { ...day, changes: 1 },
      { ...day, changes: 0 },
    ]),
    1,
  );
});

test("a recording goes under the words, and first when there are none", () => {
  assert.equal(withSound("A walk\n", "![](a.mp3)"), "A walk\n\n![](a.mp3)\n\n");
  assert.equal(withSound("  ", "![](a.mp3)"), "![](a.mp3)\n\n");
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.deepEqual(
    ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).week(2)),
    [
      "Days with notes in the last week: 2.",
      "Días con notas en la última semana: 2.",
      "Jours avec des notes la semaine dernière : 2.",
      "Days with notes in the last week: 2.",
    ],
  );
  assert.equal(wordsIn("es").day("2026-01-07"), "miércoles, 7 de enero");
});
