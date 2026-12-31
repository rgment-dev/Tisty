import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { breaksIn } from "./plugin-folders.mjs";
import {
  askingOutsideDoor,
  asksPermission,
  edgesIn,
  fromCrate,
  handedOutIn,
  looseIn,
  pathsIn,
} from "./plugin-folders-rust.mjs";

const inTree = (files, look) => {
  const root = mkdtempSync(join(tmpdir(), "plugin-folders-"));
  try {
    for (const [path, code] of Object.entries(files)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), code);
    }
    return look(root);
  } finally {
    rmSync(root, { recursive: true });
  }
};

test("what is loose is outside the five folders, tests and scripts too", () => {
  const loose = [
    "plugin_own.rs",
    "plugin_own_test.rs",
    "plugin_keys.js",
    "plugin_next/live.rs",
    "answers/plugins_rows.rs",
    "plugins/own.rs",
    "plugins/calls/tasks.rs",
    "plugins/other/own.rs",
  ];
  const inside = ["plugins/mod.rs", "plugins/calls/mod.rs", "plugins/kept/own.rs", "plugins/calls/docs/list.rs"];
  assert.deepEqual(looseIn([...loose, ...inside, "answers/tasks.rs", "session.rs"]), loose);
});

test("the root of a folder may stand beside it", () => {
  const roots = ["plugins/kept.rs", "plugins/calls.rs", "plugins/calls/docs.rs"];
  assert.deepEqual(looseIn([...roots, "plugins/kept/own.rs", "plugins/calls/docs/a.rs"]), []);
});

test("a file asks for a permission by the grants, by a helper of the door or by reading what was granted", () => {
  for (const code of [
    "use tisty_plugin::bridge::holds;",
    "use tisty_plugin::bridge::{Method, holds};",
    "use super::{doc_named, doc_reached};",
    "if holds(record, WRITE) {}",
    "let lacks = lacks::person(record, method);",
    "record\n    .granted\n    .iter()\n    .any(|one| one.id == WRITE)",
  ]) {
    assert.equal(asksPermission(code), true, code);
  }
});

test("a word that only looks like it asks for nothing", () => {
  for (const code of [
    "use tisty_plugin::bridge::Method;",
    "// whoever holds(it) reaches(it)",
    "agents::holds(before, kept)",
    "watch.holds(id)",
    "let holds = |at| at.exists();\nholds(here)",
    "let admitted = gate.admitted();\nplaces(admitted)",
    "record.granted.append(&mut new)",
  ]) {
    assert.equal(asksPermission(code), false, code);
  }
});

test("a use with groups names each path, whatever its shape", () => {
  assert.deepEqual(pathsIn("use crate::{a::{self, b as c}, d::*,\n  e};\nlet x = super::super::f::g(1);"), [
    ["crate", "a", "self"],
    ["crate", "a", "b"],
    ["crate", "d", "*"],
    ["crate", "e"],
    ["super", "super", "f", "g"],
  ]);
});

test("a path is read from where it is written", () => {
  assert.deepEqual(fromCrate(["super", "super", "own"], ["plugins", "kept", "sites"]), ["plugins", "own"]);
  assert.deepEqual(fromCrate(["self", "own"], ["plugins"]), ["plugins", "own"]);
  assert.deepEqual(fromCrate(["crate", "own"], ["plugins"]), ["own"]);
  assert.deepEqual(fromCrate(["plugins", "door"], ["plugins", "kept"]), ["plugins", "door"]);
});

test("plugins/mod.rs hands out the pass and nothing else", () => {
  const right = "pub(crate) mod door;\npub(crate) use door::pass::Pass;\npub use self::door::pass::Pass;";
  assert.deepEqual(handedOutIn(right), []);
  assert.deepEqual(handedOutIn("pub(crate) use door::{pass::{Pass, let_in}, lacks};\nuse crate::plugins::door::reach::*;"), [
    "door::pass::let_in",
    "door::lacks",
    "door::reach::*",
  ]);
});

test("the breaks are found by the file a module lives in, whatever its name, and tests are exempt", () => {
  const files = {
    "lib.rs": 'mod plugins;\n#[path = "plugins/door/bridge.rs"]\nmod plugin_bridge;',
    "plugins/mod.rs": "mod calls;\nmod kept;",
    "plugins/door/bridge.rs": "use crate::plugins::calls::docs::list;\nuse crate::plugins::kept;",
    "plugins/kept/mod.rs": "mod own;\nmod sites;",
    "plugins/kept/own.rs": "use super::sites;\nuse crate::plugin_bridge::json;\n#[cfg(test)]\nmod checks;",
    "plugins/kept/own/checks.rs": "use crate::plugins::calls::docs;",
    "plugins/kept/sites.rs": "use crate::plugins;\nfn f() { plugins::calls::tasks::g() }",
    "plugins/calls/mod.rs": "pub mod docs;\npub mod tasks;\nuse crate::plugin_bridge::json;",
    "plugins/calls/docs/mod.rs": "pub mod list;",
    "plugins/calls/docs/list.rs": "use crate::plugins::{calls::tasks, kept};",
    "plugins/calls/tasks/mod.rs": "",
  };
  assert.deepEqual(inTree(files, (root) => breaksIn(edgesIn(root))), {
    "kept -> door": ["plugins/kept/own.rs names plugins/door/bridge.rs"],
    "kept -> calls": ["plugins/kept/sites.rs names plugins/calls/tasks/mod.rs"],
    "calls -> door": ["plugins/calls/mod.rs names plugins/door/bridge.rs"],
    "calls/docs -> calls/tasks": ["plugins/calls/docs/list.rs names plugins/calls/tasks/mod.rs"],
  });
});

test("only the door may ask for a permission, and tests are exempt", () => {
  const asks = "use tisty_plugin::bridge::holds;";
  const files = {
    "lib.rs": "",
    "plugins/door/bridge.rs": asks,
    "plugins/kept/own.rs": asks,
    "plugin_docs.rs": asks,
    "plugin_docs_test.rs": asks,
  };
  assert.deepEqual(inTree(files, askingOutsideDoor).sort(), ["plugin_docs.rs", "plugins/kept/own.rs"]);
});
