import { beforeEach, describe, expect, it } from "vitest";
import { BridgeRefusal } from "../plugins/kept/refusal";
import { landed, letUnlandedGo, unlanded } from "../plugins/running/unlanded";

const who = { id: "acme", name: "Acme" };
const why = new BridgeRefusal("failed");
const kept = () => JSON.parse(localStorage.getItem("tisty.unlanded") ?? '{"all":[]}').all;
const wordsLeft = () => kept().map(({ words }: { words: string }) => words);

describe("words that could not be held, with their page gone", () => {
  beforeEach(() => letUnlandedGo("acme"));

  it("stay told when another new entry of the same type is held", () => {
    const to = { kind: "diary" };
    unlanded(who, "drafts.hold", { to, text: "the first entry" }, why);
    landed("acme", "drafts.hold", { to, text: "another entry" });
    expect(wordsLeft()).toContain("the first entry");
  });

  it("are told no more once the same page holds them with what came after", () => {
    const to = { kind: "diary" };
    unlanded(who, "drafts.hold", { to, text: "the first" }, why);
    unlanded(who, "drafts.hold", { to, text: "the first entry" }, why);
    expect(wordsLeft()).toEqual(["the first entry"]);
    landed("acme", "drafts.hold", { to, text: "the first entry\n\nand more" });
    expect(wordsLeft()).toEqual([]);
  });

  it("stay told when the words of another block are held", () => {
    const to = { block: "open" };
    unlanded(who, "drafts.hold", { to, text: "the first block" }, why);
    landed("acme", "drafts.hold", { to, text: "another block" });
    expect(wordsLeft()).toContain("the first block");
  });

  it("stay told when another page of the same document holds without them", () => {
    const to = { of: { doc: "d1" } };
    unlanded(who, "drafts.hold", { to, text: "one, mine", draft: "a" }, why);
    landed("acme", "drafts.hold", { to, text: "one, of another", draft: "b" });
    expect(wordsLeft()).toContain("one, mine");
  });
});
