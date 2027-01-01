import assert from "node:assert/strict";
import { test } from "node:test";
import { ingredientsIn, KIND, parted, recipeOf } from "../../src/core/recipe.ts";
import { wordsIn } from "../../src/words/index.ts";

test("the header and the words come apart, and together say the same", () => {
  const text = "---\nkind: a\ncooked: 2026-01-02\n---\n\n# Soup\n\n---\n\nEnd";
  const { header, words } = parted(text);
  assert.equal(words, "# Soup\n\n---\n\nEnd");
  assert.equal(header + words, text);
  assert.deepEqual(parted("# Soup"), { header: "", words: "# Soup" });
});

test("a new recipe wears its kind, and a title only when it brings none", () => {
  const header = `---\nkind: ${KIND}\n---\n\n`;
  assert.equal(recipeOf("Stew", "Peas"), `${header}# Stew\n\nPeas\n`);
  assert.equal(recipeOf("Stew", "---\nkind: b\n---\n# Soup"), `${header}# Soup\n`);
});

test("the ingredients are the first list, up to where it ends", () => {
  assert.deepEqual(ingredientsIn("# A\n\n- One\n* [ ] Two\n\nEnd\n- Later"), ["One", "Two"]);
  assert.deepEqual(ingredientsIn("- One\n\n- Two,\n  chopped\n- \n\n- Three\n\n## Steps\n- Boil"), [
    "One",
    "Two, chopped",
    "Three",
  ]);
  assert.deepEqual(ingredientsIn("- Only"), ["Only"]);
  assert.deepEqual(ingredientsIn("No list\n1. Step"), []);
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.deepEqual(
    ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).toBuy("A")),
    ["Buy for “A”", "Comprar para «A»", "Acheter pour « A »", "Buy for “A”"],
  );
  assert.deepEqual(
    ["en", "es", "fr"].map((one) => wordsIn(one).cooked("hoy")),
    ["Last cooked: hoy", "Última vez: hoy", "Dernière fois : hoy"],
  );
});
