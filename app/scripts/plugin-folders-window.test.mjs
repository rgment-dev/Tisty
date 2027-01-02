import assert from "node:assert/strict";
import { test } from "node:test";
import { breaksIn } from "./plugin-folders.mjs";
import { askingOutside, asksThePerson, edgesIn, goneFrom, looseIn } from "./plugin-folders-window.mjs";

test("what is loose is in plugins/ and outside the five folders", () => {
  const loose = ["plugins/bridge.ts", "plugins/next/files.ts", "plugins/calls/docs.ts"];
  const inside = ["plugins/door/bridge.ts", "plugins/calls/docs/list.ts", "ui/Docs.tsx", "api/plugins.ts"];
  assert.deepEqual(looseIn([...loose, ...inside]), loose);
});

test("only what is named may stay outside, and a name with no file is told", () => {
  const named = ["plugins/PluginCard.tsx", "plugins/PluginHost.tsx", "plugins/entriesDrawn.ts"];
  assert.deepEqual(looseIn([...named, "plugins/next/PluginHost.tsx"]), ["plugins/next/PluginHost.tsx"]);
  assert.deepEqual(goneFrom(named.slice(1)), ["plugins/PluginCard.tsx"]);
});

test("a file asks the person when it names what opens a question, not when a comment does", () => {
  assert.equal(asksThePerson('import { askPerson as ask } from "../asking";'), true);
  assert.equal(asksThePerson("// askPerson opens it"), false);
  assert.equal(asksThePerson("/* askPerson\n opens it */"), false);
  assert.equal(asksThePerson('const accept = "image/*";\nawait askPerson(asked);\n/** Done. */'), true);
});

test("only asking may ask the person, and tests are exempt", () => {
  const asks = "await askPerson(asked);";
  const files = {
    "plugins/asking/asking.ts": asks,
    "plugins/calls/docs/list.ts": asks,
    "ui/Docs.tsx": asks,
    "tests/asking.test.ts": asks,
  };
  assert.deepEqual(askingOutside(files), ["plugins/calls/docs/list.ts", "ui/Docs.tsx"]);
});

test("the breaks are found by what each file imports, however it does", () => {
  const files = {
    "plugins/kept/own.ts": 'import {\n  a,\n} from "../door/bridge";\nimport "./sites";',
    "plugins/calls/docs/list.ts": 'const x = await import("../tasks/list");\nexport { y } from "../../kept/own";',
    "plugins/asking/noes.ts": 'import type { T } from "../running";',
    "plugins/door/bridge.ts": 'import { b } from "../calls/docs/list";\n// from "../running/open"',
    "plugins/bridge.ts": 'import { c } from "./door/bridge";',
  };
  assert.deepEqual(breaksIn(edgesIn(files)), {
    "kept -> door": ["plugins/kept/own.ts imports plugins/door/bridge"],
    "calls/docs -> calls/tasks": ["plugins/calls/docs/list.ts imports plugins/calls/tasks/list"],
    "asking -> running": ["plugins/asking/noes.ts imports plugins/running"],
  });
});
