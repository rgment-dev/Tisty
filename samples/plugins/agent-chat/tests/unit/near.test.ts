import assert from "node:assert/strict";
import { test } from "node:test";
import { askedOf, nearOf, talkAbout } from "../../src/core/near.ts";
import { card, DOC, OTHER, TALK, TASK } from "../talk.ts";

test("a document is told from a task by how Tisty names it", () => {
  assert.deepEqual(nearOf(DOC), { doc: DOC });
  assert.deepEqual(nearOf(TASK), { task: TASK });
  assert.equal(nearOf(undefined), null);
});

test("a command run on nothing the plugin may read is about nothing", () => {
  assert.deepEqual(askedOf({ command: "talk", doc: DOC }), { doc: DOC });
  assert.deepEqual(askedOf({ command: "talk", task: TASK }), { task: TASK });
  assert.equal(askedOf({ command: "talk" }), null);
});

test("the conversation about it is the latest one under way, and never a closed one", () => {
  const of = { doc: DOC };
  const talks = [
    card({ of, at: "2026-01-01T10:00:00Z", talk: OTHER }),
    card({ of, at: "2026-01-02T10:00:00Z" }),
    card({ of, at: "2026-01-03T10:00:00Z", state: "closed" }),
    card({ of: { task: TASK }, at: "2026-01-04T10:00:00Z" }),
    card(),
  ];
  assert.equal(talkAbout(talks, { doc: DOC })?.talk, TALK);
  assert.equal(talkAbout(talks, { task: TASK })?.at, "2026-01-04T10:00:00Z");
  assert.equal(talkAbout(talks, { doc: "other.md" }), undefined);
});
