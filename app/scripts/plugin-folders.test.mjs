import assert from "node:assert/strict";
import { test } from "node:test";
import { amissBreaks, amissCount, breakOf, breaksIn, placeOf } from "./plugin-folders.mjs";

const FOLDERS = ["door", "asking", "calls", "kept", "running"];
const at = (folder) => (folder === "calls" ? { folder, family: "tasks" } : { folder });

test("a file has a place only inside one of the five folders, and one of calls only inside a family", () => {
  assert.deepEqual(placeOf("door/bridge.rs"), { folder: "door" });
  assert.deepEqual(placeOf("calls/tasks/list.rs"), { folder: "calls", family: "tasks" });
  for (const loose of ["bridge.rs", "next/files.ts", "calls/tasks.ts", "constructor/x.ts"]) {
    assert.equal(placeOf(loose), null, loose);
  }
});

test("the folders call each other one way only", () => {
  const allowed = FOLDERS.flatMap((from) =>
    FOLDERS.filter((to) => from !== to && breakOf(at(from), at(to)) === null).map((to) => `${from} ${to}`),
  );
  assert.deepEqual(allowed, [
    "door asking",
    "door calls",
    "door kept",
    "asking kept",
    "calls asking",
    "calls kept",
    "running door",
    "running kept",
  ]);
});

test("a family of calls reaches itself and never another", () => {
  const docs = { folder: "calls", family: "docs" };
  assert.equal(breakOf(at("calls"), at("calls")), null);
  assert.equal(breakOf(at("calls"), docs), "calls/tasks -> calls/docs");
});

test("the same break said twice counts one", () => {
  const edge = { from: at("kept"), to: at("door"), says: "a names b" };
  assert.deepEqual(breaksIn([edge, edge]), { "kept -> door": ["a names b"] });
});

test("a count fails when it grows and only tells when it shrinks", () => {
  assert.deepEqual(amissCount(3, 3, "files are loose", "LOOSE"), []);
  assert.deepEqual(amissCount(4, 3, "files are loose", "LOOSE"), [
    { says: "4 files are loose (allowed 3)", fails: true },
  ]);
  assert.deepEqual(amissCount(2, 3, "files are loose", "LOOSE"), [
    { says: "2 files are loose now: lower LOOSE from 3", fails: false },
  ]);
});

test("the breaks of a pair fail when they grow and only tell when they shrink", () => {
  const found = { "kept -> door": ["a names b", "c names b"] };
  assert.deepEqual(amissBreaks(found, { "kept -> door": 2 }), []);
  assert.deepEqual(amissBreaks(found, {}), [
    { says: "kept -> door is not allowed, 2 times (allowed 0): a names b, c names b", fails: true },
  ]);
  assert.deepEqual(amissBreaks({}, { "kept -> door": 1 }), [
    { says: "kept -> door happens 0 times now: lower its count from 1", fails: false },
  ]);
});
