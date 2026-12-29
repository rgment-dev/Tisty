import assert from "node:assert/strict";
import { test } from "node:test";
import { fieldOf, ingredientsIn, KIND, parted, recipeOf } from "../../src/core/recipe.ts";
import { wordsIn } from "../../src/words/index.ts";

test("the header and the words come apart, and together say the same", () => {
  const text = "---\nkind: a\ncooked: 2026-01-02\n---\n\n# Soup\n\n---\n\nEnd";
  const { header, words } = parted(text);
  assert.equal(words, "# Soup\n\n---\n\nEnd");
  assert.equal(header + words, text);
  assert.equal(fieldOf(header, "cooked"), "2026-01-02");
  assert.equal(fieldOf(header, "cook"), null);
  assert.deepEqual(parted("# Soup"), { header: "", words: "# Soup" });
});

test("a new recipe wears its kind, and a title only when it brings none", () => {
  const header = `---\nkind: ${KIND}\n---\n\n`;
  assert.equal(recipeOf("Stew", "Peas"), `${header}# Stew\n\nPeas\n`);
  assert.equal(recipeOf("Stew", "---\nkind: b\n---\n# Soup"), `${header}# Soup\n`);
});

test("the ingredients are the first list, up to where it ends", () => {
  assert.deepEqual(ingredientsIn("# A\n\n- One\n* [ ] Two\n\n- Later"), ["One", "Two"]);
  assert.deepEqual(ingredientsIn("- Only"), ["Only"]);
  assert.deepEqual(ingredientsIn("No list\n1. Step"), []);
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.deepEqual(
    ["en", "es-CL", "fr", "de"].map((one) => wordsIn(one).bought(1)),
    ["1 task added.", "Se agregó 1 tarea.", "1 tâche ajoutée.", "1 task added."],
  );
  assert.deepEqual(
    ["en", "es", "fr"].map((one) => [wordsIn(one).bought(2), wordsIn(one).cooked("hoy")]),
    [
      ["2 tasks added.", "Last cooked: hoy"],
      ["Se agregaron 2 tareas.", "Última vez: hoy"],
      ["2 tâches ajoutées.", "Dernière fois : hoy"],
    ],
  );
});
