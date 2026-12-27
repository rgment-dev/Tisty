import assert from "node:assert/strict";
import { test } from "node:test";
import { EVERY, isDue, type Outcome, stateAfter, type Trouble } from "../../src/core/state.ts";

const NOW = 1_000_000;
const MINUTE = 60_000;
const after = (outcome: Outcome) => stateAfter(outcome, NOW);
const waitOf = (outcome: Outcome) => (after(outcome).next ?? Number.NaN) - NOW;

test("a good check is kept with what it found", () => {
  assert.deepEqual(after({ found: 2 }), {
    at: NOW,
    next: NOW + EVERY,
    found: 2,
    trouble: null,
    said: null,
  });
});

test("what only the person can mend waits for them", () => {
  for (const trouble of ["settings", "token", "missing"] satisfies Trouble[])
    assert.equal(after({ trouble }).next, null, trouble);
});

test("a limit waits what GitHub said, or an hour", () => {
  assert.equal(waitOf({ trouble: "limit", waitMs: 90_000 }), 90_000);
  assert.equal(waitOf({ trouble: "limit" }), 60 * MINUTE);
});

test("what may mend by itself is tried again in 15 minutes", () => {
  assert.equal(waitOf({ trouble: "offline" }), 15 * MINUTE);
  assert.equal(waitOf({ trouble: "odd" }), 15 * MINUTE);
  assert.equal(waitOf({ trouble: "denied" }), 15 * MINUTE);
});

test("tasks left to add are tried again in a minute", () => {
  assert.equal(waitOf({ found: 30, isPartial: true }), MINUTE);
});

test("the first check is due", () => {
  assert.equal(isDue(null, NOW, false), true);
});

test("a check is due when its time comes, and not before", () => {
  const state = after({ found: 0 });
  assert.equal(isDue(state, NOW + EVERY - 1, false), false);
  assert.equal(isDue(state, NOW + EVERY, false), true);
});

test("a clock set back does not hold the next check", () => {
  assert.equal(isDue(after({ found: 0 }), NOW - 180 * MINUTE, false), true);
});

test("the person may ask sooner", () => {
  assert.equal(isDue(after({ found: 0 }), NOW, true), true);
  assert.equal(isDue(after({ trouble: "token" }), NOW, true), true);
  assert.equal(isDue(after({ trouble: "token" }), NOW + EVERY, false), false);
});

test("nobody asks sooner than GitHub said", () => {
  const state = after({ trouble: "limit", waitMs: MINUTE });
  assert.equal(isDue(state, NOW, true), false);
  assert.equal(isDue(state, NOW + MINUTE, true), true);
});
