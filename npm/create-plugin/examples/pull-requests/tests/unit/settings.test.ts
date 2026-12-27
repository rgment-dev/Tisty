import assert from "node:assert/strict";
import { test } from "node:test";
import { settingsIn } from "../../src/core/settings.ts";
import { SETTINGS } from "../github.ts";

const READ = { owner: "ana", name: "garden", label: "review", list: "list-1" };

test("filled settings are read", () => {
  assert.deepEqual(settingsIn(SETTINGS), READ);
});

test("spaces around what the person wrote are left out", () => {
  assert.deepEqual(
    settingsIn({ ...SETTINGS, repository: "  ana/garden ", label: " review  " }),
    READ,
  );
});

test("without a repository, a label or a token there are no settings", () => {
  for (const missing of [{ repository: "" }, { label: "   " }, { token: false }])
    assert.equal(settingsIn({ ...SETTINGS, ...missing }), null, JSON.stringify(missing));
  assert.equal(settingsIn({}), null);
});

test("a repository is an owner and a name, and nothing else", () => {
  for (const repository of ["https://github.com/ana/garden", "a/b/c", "garden", "ana/", 7])
    assert.equal(settingsIn({ ...SETTINGS, repository }), null, String(repository));
});

test("without a chosen list the tasks go in none", () => {
  assert.equal(settingsIn({ ...SETTINGS, list: null })?.list, null);
});
