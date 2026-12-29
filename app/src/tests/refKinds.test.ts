import { describe, expect, it } from "vitest";
import { REF_KINDS, type Reference } from "../core";
import { weigh } from "../format";
import { fill, t } from "../locales";
import { detailOf, kindFigure, kindWord, nameOf, wordsOf } from "../refKinds";
import { markup } from "../ui/Glyph";

const HASH = "0123456789abcdef0123456789abcdef01234567";

const one = (more: Partial<Reference>): Reference => ({
  id: "r",
  from: "reference",
  kind: "web",
  ...more,
});

describe("the kinds of a reference", () => {
  it("each have a word and a figure that draws", () => {
    for (const kind of REF_KINDS) {
      expect(kindWord(kind), kind).toBeTruthy();
      expect(markup(kindFigure(kind)), kind).toBeTruthy();
    }
  });
});

describe("the name of a reference", () => {
  it("is its title when it has one", () => {
    expect(nameOf(one({ title: "Spec", target: "https://x.test/a" }))).toBe("Spec");
  });

  it("is the site and path of an address, without www or a closing slash", () => {
    expect(nameOf(one({ target: "https://www.x.test/a/b/" }))).toBe("x.test/a/b");
  });

  it("is the short hash of a commit with no address", () => {
    expect(nameOf(one({ kind: "commit", commit: HASH }))).toBe("0123456");
  });

  it("is the whole name of a branch with no address", () => {
    expect(nameOf(one({ kind: "branch", branch: "feat/x" }))).toBe("feat/x");
  });

  it("is the file of an attachment and the word for a session", () => {
    expect(nameOf(one({ kind: "file", target: "attachments/ab/note.png" }))).toBe("note.png");
    expect(nameOf(one({ kind: "session", session: "abc" }))).toBe(t("refKindSession"));
  });

  it("is copied as its address, then its commit, branch, session or title", () => {
    expect(wordsOf(one({ target: "https://x.test", commit: HASH }))).toBe("https://x.test");
    expect(wordsOf(one({ commit: HASH, branch: "b" }))).toBe(HASH);
    expect(wordsOf(one({ branch: "b" }))).toBe("b");
    expect(wordsOf(one({ session: "s" }))).toBe("s");
    expect(wordsOf(one({ title: "ABC-1" }))).toBe("ABC-1");
  });

  it("is copied as its id for a session that also names a branch", () => {
    expect(wordsOf(one({ kind: "session", session: "s", branch: "feat/x" }))).toBe("s");
  });
});

describe("the few words beside a reference", () => {
  const agents = { codex: "Codex" };

  it("say the number of a pull request, an issue or a discussion", () => {
    for (const kind of ["pr", "issue", "discussion"] as const) {
      const said = one({ kind, title: "Fix", target: "https://x.test/o/r/pull/9#c" });
      expect(detailOf(said, agents), kind).toBe("#9");
    }
  });

  it("say the key of a ticket whose address carries one, and the site when it does not", () => {
    for (const target of [
      "https://jira.test/browse/IMP-12",
      "https://linear.test/team/issue/IMP-12/fix-the-pump",
      "https://jira.test/boards/3?selectedIssue=IMP-12",
    ]) {
      expect(detailOf(one({ kind: "ticket", title: "Pump", target }), agents), target).toBe(
        "IMP-12",
      );
    }
    const bare = one({ kind: "ticket", title: "Pump", target: "https://desk.test/t/991" });
    expect(detailOf(bare, agents)).toBe("desk.test");
  });

  it("say the short hash, the repository or the site", () => {
    expect(detailOf(one({ title: "A", commit: HASH }), agents)).toBe("0123456");
    expect(detailOf(one({ title: "A", repo: "x.test/o/tool" }), agents)).toBe("tool");
    expect(detailOf(one({ title: "A", target: "https://x.test/p" }), agents)).toBe("x.test");
  });

  it("say nothing the name already says", () => {
    expect(detailOf(one({ target: "https://x.test/p" }), agents)).toBe("");
  });

  it("name the agent of a session, or its id when it has no shown name", () => {
    expect(detailOf(one({ kind: "session", agent: "codex" }), agents)).toBe("Codex");
    expect(detailOf(one({ kind: "session", agent: "other" }), agents)).toBe("other");
  });

  it("weigh a file, and say gone or put away over anything else", () => {
    const file = { kind: "file" as const, target: "attachments/ab/n.png" };
    expect(detailOf(one({ ...file, bytes: 2048 }), agents)).toBe(weigh(2048));
    expect(detailOf(one({ ...file, gone: true }), agents)).toBe(t("leftGone"));
    expect(detailOf(one({ ...file, away: true }), agents)).toBe(t("leftAway"));
  });

  it("add the other computer and the step", () => {
    const said = one({ kind: "session", agent: "codex", elsewhere: "laptop" });
    expect(detailOf(said, agents, 2)).toBe(`Codex · laptop · ${fill("layerStepN", "2")}`);
  });
});
