import assert from "node:assert/strict";
import { test } from "node:test";
import { docOf, fileOf, keyOf, may, pausedBy, targetOf } from "../../src/core/mirror.ts";
import { wordsIn } from "../../src/words/index.ts";
import { card, DOC, target, unnamed, whole } from "../mirror.ts";

test("the folder of the computer is the last one chosen for it", () => {
  const files = target({ place: "a", kind: "files" });
  const read = target({ place: "b", uses: ["out"] });
  assert.equal(
    targetOf([target({ place: "old" }), target({ place: "new" }), files, read])?.place,
    "new",
  );
  assert.equal(targetOf([files, read]), null);
});

test("it can be done when it can of any file", () => {
  const cards = [card({ may: ["drop"] }), card({ may: ["run"] })];
  assert.ok(may(cards, "run") && may(cards, "drop"));
  assert.equal(may(cards, "review"), false);
});

test("it is paused when the whole mirror is, and not when one file is or was put away", () => {
  const one = { ...whole("person"), of: { doc: "a.md" } };
  assert.equal(
    pausedBy([card({ state: "paused", paused: [one] }), card({ state: "paused" })]),
    null,
  );
  assert.equal(pausedBy([card(), card({ paused: [one, whole("plugin")] })]), "plugin");
  assert.equal(pausedBy([]), null);
});

test("each file is told from the others, also one with no document", () => {
  const cards = [card(), card({}, "Home.md"), card({ of: null })];
  assert.equal(new Set(cards.map(keyOf)).size, 3);
  assert.equal(fileOf(card()), "Trip.md");
  assert.equal(fileOf(card({ ends: [] })), null);
  assert.equal(fileOf(unnamed("a.md")), null);
  assert.deepEqual(cards.map(docOf), [DOC, "Home.md-doc.md", null]);
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.deepEqual(
    ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).target.ready("A")),
    [
      "The files are in “A”.",
      "Los archivos están en «A».",
      "Les fichiers sont dans « A ».",
      "The files are in “A”.",
    ],
  );
  for (const one of ["en", "es", "fr"])
    for (const say of Object.values(wordsIn(one).target)) assert.match(say("Notas"), /Notas/);
  assert.deepEqual(
    [1, 2].map((many) => wordsIn("es").unnamed(many).split(".")[0]),
    ["Un documento va ahí", "2 documentos van ahí"],
  );
});
