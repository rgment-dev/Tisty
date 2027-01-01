import assert from "node:assert/strict";
import { test } from "node:test";
import { textsOf } from "../../src/core/texts.ts";
import { card } from "../texts.ts";

test("with no mirror there is nothing to tell", () => assert.equal(textsOf([]), null));

test("a mirror with nothing in it yet says what Tisty says of it", () =>
  assert.deepEqual(textsOf([card(null)]), {
    count: 0,
    said: "Nothing came yet",
    lost: null,
    asked: null,
  }));

test("each document counts once, and a folder this computer does not know is told", () => {
  const away = card("b.md", { may: ["place", "drop"], state: "unplaced" });
  assert.deepEqual(textsOf([card("a.md"), away]), {
    count: 2,
    said: null,
    lost: "notes",
    asked: null,
  });
});

test("until the first document comes it says what Tisty says of the files on their way", () => {
  const coming = { ...card("a.md", { said: "On its way" }), of: null };
  assert.equal(textsOf([coming, coming])?.said, "On its way");
});

test("a file whose document is gone does not hide how many came", () => {
  const left = { ...card("b.md"), of: null };
  assert.deepEqual(textsOf([card("a.md"), left]), {
    count: 1,
    said: null,
    lost: null,
    asked: null,
  });
});

test("one set on another computer says what it waits for, also once some came", () => {
  const waits = {
    ...card(null, { may: ["set", "drop"], said: "It waits for your yes" }),
    of: null,
  };
  const asked = { ...waits, ends: card("a.md").ends };
  assert.deepEqual(textsOf([card("a.md"), asked]), {
    count: 1,
    said: "It waits for your yes",
    lost: null,
    asked: "notes",
  });
});
