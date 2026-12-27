import assert from "node:assert/strict";
import { test } from "node:test";
import { againstBase, measuredOf, median, p95 } from "./budgets.mjs";

const rows = (values, measure = "ms") => values.map((value) => ({ [measure]: value }));
const keysOf = (doc, count, ms, work, kind = "type") => Array.from({ length: count }, () => ({ doc, kind, ms, work }));

test("median takes the middle of the sorted values", () => {
  assert.equal(median(rows([5, 1, 3]), "ms"), 3);
  assert.equal(median(rows([4, 1, 3, 2]), "ms"), 3);
  assert.equal(median(rows([7]), "ms"), 7);
});

test("p95 takes the value at the 95th rank", () => {
  assert.equal(p95(rows(Array.from({ length: 100 }, (_, i) => i + 1)), "ms"), 95);
  assert.equal(p95(rows([9, 1, 5]), "ms"), 9);
  assert.equal(p95(rows([4]), "ms"), 4);
});

test("exactly at its base passes", () => {
  const { over, lower } = againstBase("Chromium", [{ name: "a", unit: "key", value: 10 }], { Chromium: { a: 10 } });
  assert.deepEqual(over, []);
  assert.deepEqual(lower, []);
});

test("25 % over but under the floor passes", () => {
  const { over } = againstBase("Chromium", [{ name: "a", unit: "key", value: 1.5 }], { Chromium: { a: 1 } });
  assert.deepEqual(over, []);
});

test("over the margin and the floor fails, blocking only on Chromium", () => {
  const measured = [{ name: "a", unit: "key", value: 20 }];
  const base = { Chromium: { a: 10 }, WebKit: { a: 10 } };
  const chromium = againstBase("Chromium", measured, base);
  assert.equal(chromium.over.length, 1);
  assert.equal(chromium.over[0].blocking, true);
  assert.match(chromium.over[0].said, /over its base/);
  const webkit = againstBase("WebKit", measured, base);
  assert.equal(webkit.over.length, 1);
  assert.equal(webkit.over[0].blocking, false);
});

test("over the margin but not the floor of its unit passes", () => {
  const { over } = againstBase("Chromium", [{ name: "a", unit: "act", value: 40 }], { Chromium: { a: 20 } });
  assert.deepEqual(over, []);
});

test("a measure with no base is reported", () => {
  const { over } = againstBase("Chromium", [{ name: "new", unit: "key", value: 3 }], { Chromium: {} });
  assert.equal(over.length, 1);
  assert.match(over[0].said, /has no base yet/);
  const none = againstBase("Chromium", [{ name: "new", unit: "key", value: 3 }], null);
  assert.match(none.over[0].said, /has no base yet/);
});

test("a much lower value lands in lower", () => {
  const { over, lower } = againstBase("Chromium", [{ name: "a", unit: "key", value: 2 }], { Chromium: { a: 10 } });
  assert.deepEqual(over, []);
  assert.equal(lower.length, 1);
  assert.match(lower[0], /under its base/);
});

test("a lower value inside the floor is not reported", () => {
  const { lower } = againstBase("Chromium", [{ name: "a", unit: "key", value: 1 }], { Chromium: { a: 2.5 } });
  assert.deepEqual(lower, []);
});

test("measuredOf skips kinds with fewer than 20 keys", () => {
  const keys = [...keysOf("short", 19, 5, 1, "type"), ...keysOf("short", 20, 6, 2, "enter")];
  const names = measuredOf(["short"], ["type", "enter"], keys, []).map((one) => one.name);
  assert.ok(!names.includes("short type: work"));
  assert.ok(!names.includes("short type: frame p95"));
  assert.ok(names.includes("short enter: work"));
  assert.ok(!names.includes("short enter: frame p95"));
  assert.ok(names.includes("short every key: work"));
});

test("measuredOf holds a frame p95 only from 100 keys", () => {
  const keys = [...keysOf("short", 99, 5, 1, "type"), ...keysOf("short", 100, 6, 2, "enter")];
  const names = measuredOf(["short"], ["type", "enter"], keys, []).map((one) => one.name);
  assert.ok(names.includes("short type: work"));
  assert.ok(!names.includes("short type: frame p95"));
  assert.ok(names.includes("short enter: frame p95"));
});

test("measuredOf emits the ratio only when short and guide both exist", () => {
  const short = keysOf("short", 20, 5, 2);
  const guide = keysOf("guide", 20, 9, 8);
  const both = measuredOf(["short", "guide"], ["type"], [...short, ...guide], []);
  const ratio = both.find((one) => one.name === "guide over short: work");
  assert.equal(ratio.unit, "ratio");
  assert.equal(ratio.value, 4);
  const onlyShort = measuredOf(["short"], ["type"], short, []);
  assert.ok(!onlyShort.some((one) => one.name === "guide over short: work"));
  const onlyGuide = measuredOf(["guide"], ["type"], guide, []);
  assert.ok(!onlyGuide.some((one) => one.name === "guide over short: work"));
});

test("measuredOf takes the median of each act", () => {
  const acts = [
    { doc: "short", act: "open", ms: 100 },
    { doc: "short", act: "open", ms: 300 },
    { doc: "short", act: "open", ms: 200 },
  ];
  const got = measuredOf(["short"], [], [], acts).find((one) => one.name === "short open");
  assert.deepEqual(got, { name: "short open", unit: "act", value: 200 });
});

test("a measure held in the base but missing from this run is reported", () => {
  const { over } = againstBase("Chromium", [], { Chromium: { "short letter: work": 3 } });
  assert.equal(over.length, 1);
  assert.equal(over[0].blocking, true);
  assert.match(over[0].said, /was not measured this run/);
});

test("a frame p95 one frame over its base passes, and a frame and more fails", () => {
  const base = { Chromium: { "guide backspace: frame p95": 57 } };
  const at = (value) => againstBase("Chromium", [{ name: "guide backspace: frame p95", unit: "frame", value }], base).over;
  assert.equal(at(71.6).length, 0);
  assert.equal(at(74).length, 1);
});

const HELD = {
  "short every key: work": 5.1,
  "short enter: work": 5.7,
  "mid enter: work": 14.6,
  "guide enter: work": 37,
  "guide letter: frame p95": 64.4,
  "mid open": 257.1,
  "guide over short: work": 3,
};
const unitOf = (name) => (name.includes(" over ") ? "ratio" : name.endsWith("p95") ? "frame" : name.endsWith("open") ? "act" : "key");
const heldOn = (measured) =>
  againstBase(
    "Chromium",
    Object.entries({ ...HELD, ...measured }).map(([name, value]) => ({ name, value, unit: unitOf(name) })),
    { Chromium: HELD },
  );
const overOn = (measured) => heldOn(measured).over.map((one) => one.said.split(":")[0]);

test("a slow machine, as those that failed with the same code, passes", () => {
  assert.deepEqual(overOn({ "short every key: work": 6.4, "mid enter: work": 18.7, "guide enter: work": 39.5 }), []);
  assert.deepEqual(overOn({ "short every key: work": 6.5, "mid enter: work": 18.5, "guide enter: work": 39.5 }), []);
});

test("a key slower on the long pages alone fails on a slow, a usual and a fast machine", () => {
  for (const [short, enter] of [[6.4, 18.7], [5.6, 13.8], [4.2, 10.6]])
    assert.deepEqual(overOn({ "short every key: work": short, "mid enter: work": enter * 1.6, "guide enter: work": 20 }), ["Chromium mid enter"]);
});

test("a key slower on every page fails on the short one, which no machine excuses", () => {
  assert.deepEqual(overOn({ "short every key: work": 7.3, "mid enter: work": 18.7 }), ["Chromium short every key"]);
});

test("only the work of a key goes by the machine", () => {
  const slow = { "short every key: work": 6.4 };
  assert.deepEqual(overOn({ ...slow, "mid open": 340 }), ["Chromium mid open"]);
  assert.deepEqual(overOn({ ...slow, "short enter: work": 8 }), ["Chromium short enter"]);
  assert.deepEqual(overOn({ ...slow, "guide letter: frame p95": 84 }), ["Chromium guide letter"]);
  assert.deepEqual(overOn({ ...slow, "guide over short: work": 4 }), ["Chromium guide over short"]);
});

test("a key that got 2 ms better on every page fails nothing", () => {
  assert.deepEqual(overOn({ "short every key: work": 3, "short enter: work": 3.7, "mid enter: work": 11.8, "guide enter: work": 28.6 }), []);
});

test("a slow machine is no reason to bring a base down", () => {
  assert.deepEqual(heldOn({ "short every key: work": 6.8, "guide enter: work": 38.6 }).lower, []);
});

test("without the short page measured the base is held as written", () => {
  const { over } = againstBase("Chromium", [{ name: "mid enter: work", unit: "key", value: 18.7 }], { Chromium: { "mid enter: work": 14.6 } });
  assert.equal(over.length, 1);
});

test("what is over its base says the one of this machine too", () => {
  const measured = [
    { name: "short every key: work", unit: "key", value: 6 },
    { name: "mid enter: work", unit: "key", value: 40 },
  ];
  const base = { Chromium: { "short every key: work": 5, "mid enter: work": 15 } };
  const [{ said }] = againstBase("Chromium", measured, base).over;
  assert.equal(said, "Chromium mid enter: work: 40, over its base 15, 18 on this machine, and the 25 % margin");
});
