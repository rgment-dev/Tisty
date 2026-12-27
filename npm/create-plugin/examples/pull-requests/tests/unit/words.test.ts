import assert from "node:assert/strict";
import { test } from "node:test";
import type { Trouble } from "../../src/core/state.ts";
import { wordsIn } from "../../src/words/index.ts";

const found = (pulls: number) =>
  ["en", "es", "fr"].map((language) => wordsIn(language).found(pulls, "noon"));

test("one pull request is told in the singular", () => {
  assert.deepEqual(found(1), [
    "1 open pull request has the label. Last check: noon.",
    "1 pull request abierto tiene la etiqueta. Última comprobación: noon.",
    "1 pull request ouverte a l'étiquette. Dernière vérification : noon.",
  ]);
});

test("several are told in the plural", () => {
  assert.deepEqual(found(2), [
    "2 open pull requests have the label. Last check: noon.",
    "2 pull requests abiertos tienen la etiqueta. Última comprobación: noon.",
    "2 pull requests ouvertes ont l'étiquette. Dernière vérification : noon.",
  ]);
});

test("a language it does not have gets English", () => {
  assert.equal(wordsIn("de"), wordsIn("en"));
  assert.equal(wordsIn("es-CL"), wordsIn("es"));
});

test("every trouble has words in every language", () => {
  const troubles: Trouble[] = ["settings", "token", "missing", "limit", "offline", "odd", "denied"];
  for (const language of ["en", "es", "fr"])
    for (const trouble of troubles)
      assert.ok(wordsIn(language).trouble[trouble]("noon"), `${language} ${trouble}`);
});

test("an hour of today is told without its day", () => {
  const { time } = wordsIn("en");
  assert.doesNotMatch(time(Date.now()), /2\d{3}/);
  assert.match(time(Date.UTC(2020, 0, 15, 12)), /2020/);
});
