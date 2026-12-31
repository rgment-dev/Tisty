import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { amissIn, breaksIn, folderOf, looseIn, usesIn } from "./mcp-folders.mjs";

const breaksOf = (files) => {
  const root = mkdtempSync(join(tmpdir(), "mcp-folders-"));
  try {
    for (const [path, code] of Object.entries(files)) {
      mkdirSync(dirname(join(root, path)), { recursive: true });
      writeFileSync(join(root, path), code);
    }
    return breaksIn(root);
  } finally {
    rmSync(root, { recursive: true });
  }
};

test("a file is in the folder it stands in, and one outside them all is loose", () => {
  for (const [path, folder] of [
    ["mcp/tasks/chores.rs", "tasks"],
    ["mcp/documents/papers/reading.rs", "documents"],
    ["mcp/kept.rs", "kept"],
    ["mcp/chores.rs", null],
    ["mcp/papers/reading.rs", null],
    ["mcp.rs", null],
    ["tasks/chores.rs", null],
  ]) {
    assert.equal(folderOf(path), folder, path);
  }
  const stand = ["mcp.rs", "mcp_test.rs", "hook/left.rs", "mcp/kept.rs", "mcp/tasks/chores.rs"];
  assert.deepEqual(looseIn([...stand, "mcp/new.rs", "mcp/papers/reading.rs"]), ["mcp/new.rs", "mcp/papers/reading.rs"]);
});

test("a use with groups gives each path and the name it takes here", () => {
  assert.deepEqual(usesIn("super::{a::{self, b as c}, d::*,\n  e}"), [
    { path: ["super", "a"], name: "a" },
    { path: ["super", "a", "b"], name: "c" },
    { path: ["super", "d", "*"], name: "*" },
    { path: ["super", "e"], name: "e" },
  ]);
});

const CHORES = `
use super::super::{gone, json, opened, papers};
// super::looking::commented
fn f() {
    let said = "https://a.b super::looking::quoted";
    papers::reading::page(super::seen::standing(said));
    crate::mcp::looking::standing(crate::i18n::said());
}
#[cfg(test)]
#[path = "chores_test.rs"]
mod tests;`;

const TREE = {
  "mcp.rs": `
mod documents;
mod tasks;
mod workspace;
use documents::papers;
use looking::gone;
use looking as seen;
use serde_json::json;
use tasks::chores;
use workspace::looking;
fn opened() {}`,
  "mcp/tasks.rs": "use super::*;\npub mod chores;",
  "mcp/tasks/chores.rs": CHORES,
  "mcp/tasks/chores_test.rs": "use crate::mcp::looking::only_in_tests;",
  "mcp/workspace.rs": "pub mod looking;",
  "mcp/workspace/looking.rs": "use super::super::chores::f;\npub fn gone() {}\npub fn standing() {}",
  "mcp/documents.rs": "pub mod papers;",
  "mcp/documents/papers.rs": "pub mod reading;\npub use reading::page as leaf;",
  "mcp/documents/papers/reading.rs": "use crate::mcp::chores;\npub fn page() { chores::f() }",
};

test("a use counts for the module that has the thing, and a test or a word in a text does not", () => {
  assert.deepEqual(breaksOf(TREE), {
    "tasks -> mcp.rs": ["json of mcp.rs, in mcp/tasks/chores.rs", "opened of mcp.rs, in mcp/tasks/chores.rs"],
    "tasks -> workspace": [
      "gone of mcp/workspace/looking.rs, in mcp/tasks/chores.rs",
      "standing of mcp/workspace/looking.rs, in mcp/tasks/chores.rs",
    ],
    "tasks -> documents": ["page of mcp/documents/papers/reading.rs, in mcp/tasks/chores.rs"],
    "documents -> tasks": ["f of mcp/tasks/chores.rs, in mcp/documents/papers/reading.rs"],
  });
});

test("a file that goes against an arrow counts the same once split in two that name the same", () => {
  const uses = "use crate::mcp::looking::gone;";
  const whole = { ...TREE, "mcp/tasks/chores.rs": uses };
  const split = { ...whole, "mcp/tasks.rs": "pub mod chores;\npub mod chores_more;", "mcp/tasks/chores_more.rs": uses };
  assert.equal(breaksOf(whole)["tasks -> workspace"].length, 1);
  assert.deepEqual(breaksOf(split)["tasks -> workspace"], [
    "gone of mcp/workspace/looking.rs, in mcp/tasks/chores.rs and mcp/tasks/chores_more.rs",
  ]);
});

test("what a glob brings counts where it is used", () => {
  const files = {
    "mcp.rs": "mod tasks;\nmod workspace;",
    "mcp/tasks.rs": "use super::workspace::*;\nfn own() {}\nfn f() { own(); gone(LISTED); one.standing() }",
    "mcp/workspace.rs": "pub const LISTED: u8 = 1;\npub fn gone() {}\npub fn standing() {}",
  };
  assert.deepEqual(breaksOf(files), {
    "tasks -> workspace": ["LISTED of mcp/workspace.rs, in mcp/tasks.rs", "gone of mcp/workspace.rs, in mcp/tasks.rs"],
  });
});

test("what mcp.rs itself has counts against whoever takes it, and a module it only passes on does not", () => {
  const files = {
    "mcp.rs": "mod kept;\nmod tasks;\nuse kept::opened;\nconst LISTED: u8 = 1;\nfn serve() {}",
    "mcp/kept.rs": "pub mod opened {}\nfn f() { crate::mcp::serve() }",
    "mcp/tasks.rs": "use crate::mcp::{LISTED, opened};\nfn f() { super::serve() }",
  };
  assert.deepEqual(breaksOf(files), {
    "kept -> mcp.rs": ["serve of mcp.rs, in mcp/kept.rs"],
    "tasks -> mcp.rs": ["LISTED of mcp.rs, in mcp/tasks.rs", "serve of mcp.rs, in mcp/tasks.rs"],
  });
});

test("one use against the arrows fails, and so does one loose file", () => {
  assert.deepEqual(amissIn(["mcp.rs", "mcp/kept.rs"], {}), []);
  const amiss = amissIn(["mcp/new.rs"], { "tasks -> mcp.rs": ["serve of mcp.rs, in mcp/tasks.rs"] });
  assert.deepEqual(amiss.map((one) => one.fails), [true, true]);
  assert.match(amiss[1].says, /^tasks -> mcp\.rs is not allowed/);
});
