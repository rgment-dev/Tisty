import assert from "node:assert/strict";
import { test } from "node:test";
import { joined } from "../../src/core/joined.ts";
import { quoted } from "../../src/core/quoted.ts";
import { wordsIn } from "../../src/words/index.ts";
import { reading, said } from "../talk.ts";

test("more of a conversation goes after what there was, and what comes again takes its place", () => {
  const before = reading([said("1", "Hel"), said("2", "Bye")], { state: "working" });
  const now = joined(before, "more", reading([said("1", "Hello"), said("3", "Again")]));
  assert.deepEqual(now?.items, [said("1", "Hello"), said("2", "Bye"), said("3", "Again")]);
  assert.equal(now?.state, "resting");
});

test("the whole of it takes the place of all there was", () => {
  const now = reading([said("9", "New")]);
  assert.equal(joined(reading([said("1", "Old")]), "whole", now), now);
  assert.equal(joined(null, "more", now), now);
});

test("one that can no longer be read stays as it was, closed", () => {
  const before = reading([said("1", "Hello")]);
  assert.deepEqual(joined(before, "over", before), { ...before, state: "closed" });
  assert.equal(joined(null, "over", before), null);
});

test("each line of what is quoted wears its mark, with room to answer", () => {
  assert.equal(quoted("One\n\ntwo\n"), "> One\n> \n> two\n\n");
});

test("it speaks each language of Tisty, and English in one it does not know", () => {
  assert.equal(wordsIn("es-CL").quote, "Citar");
  assert.equal(wordsIn("fr").quote, "Citer");
  assert.equal(wordsIn("de"), wordsIn("en"));
});
