import assert from "node:assert/strict";
import { test } from "node:test";
import { documentOf, lastAnswer } from "../../src/core/answer.ts";
import { wordsIn } from "../../src/words/index.ts";
import { said, sent } from "../talk.ts";

test("the answer is what the agent said since the last question, and only that", () => {
  const thought = { kind: "thought", id: "4", text: "Hm" } as const;
  const items = [
    sent("1", "One?"),
    said("2", "1"),
    sent("3", "Two?"),
    thought,
    said("5", "2"),
    said("6", "3"),
  ];
  assert.deepEqual(lastAnswer(items), { question: "Two?", text: "2\n\n3" });
  assert.deepEqual(lastAnswer([sent("1", "One?")]), { question: "One?", text: "" });
  assert.equal(lastAnswer([said("1", "Hello")]), null);
  assert.equal(lastAnswer([]), null);
});

test("a document is named by the first line of its question", () => {
  const document = documentOf({ question: "\n# Why tides?\nIn short.", text: "The moon." });
  assert.equal(document, "# Why tides?\n\nThe moon.\n");
  assert.equal(documentOf({ question: " ", text: "The moon." }), "The moon.\n");
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.equal(wordsIn("es-CL").ask, "Preguntar");
  assert.equal(wordsIn("fr").ask, "Demander");
  assert.equal(wordsIn("de"), wordsIn("en"));
});
