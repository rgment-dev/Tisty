import assert from "node:assert/strict";
import { test } from "node:test";
import { fileOf, isPaused, keyOf, may, targetOf } from "../../src/core/mirror.ts";
import { wordsIn } from "../../src/words/index.ts";
import { card, target } from "../mirror.ts";

test("the folder to write in is the last one chosen for it", () => {
  const files = target({ place: "a", kind: "files" });
  const read = target({ place: "b", uses: ["read"] });
  assert.equal(
    targetOf([target({ place: "old" }), target({ place: "new" }), files, read])?.place,
    "new",
  );
  assert.equal(targetOf([files, read]), null);
});

test("it can be done when it can of any file, and is paused only when all are", () => {
  const cards = [card({ may: ["drop"], state: "paused" }), card({ may: ["run"] })];
  assert.ok(may(cards, "run") && may(cards, "drop"));
  assert.equal(may(cards, "review"), false);
  assert.equal(isPaused(cards), false);
  assert.ok(isPaused([card({ state: "paused" })]));
  assert.equal(isPaused([]), false);
});

test("each file is told from the others, also one with no document", () => {
  const cards = [card(), card({}, "Home.md"), card({ of: null })];
  assert.equal(new Set(cards.map(keyOf)).size, 3);
  assert.equal(fileOf(card()), "Trip.md");
  assert.equal(fileOf(card({ ends: [] })), "");
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.deepEqual(
    ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).target.ready("A")),
    [
      "The files go in “A”.",
      "Los archivos van en «A».",
      "Les fichiers vont dans « A ».",
      "The files go in “A”.",
    ],
  );
  for (const one of ["en", "es", "fr"])
    for (const say of Object.values(wordsIn(one).target)) assert.match(say("Notas"), /Notas/);
});
