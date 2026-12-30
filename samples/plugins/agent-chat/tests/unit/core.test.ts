import assert from "node:assert/strict";
import { test } from "node:test";
import { quoted } from "../../src/core/quoted.ts";
import { wordsIn } from "../../src/words/index.ts";

test("each line of what is quoted wears its mark, with room to answer", () => {
  assert.equal(quoted("One\n\ntwo\n"), "> One\n> \n> two\n\n");
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.equal(wordsIn("es-CL").quote, "Citar");
  assert.equal(wordsIn("fr").quote, "Citer");
  assert.equal(wordsIn("de"), wordsIn("en"));
});
