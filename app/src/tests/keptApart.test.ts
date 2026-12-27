import { describe, expect, it } from "vitest";
import { keptApart } from "../keptApart";

const AGENT = "---\nagent: claude/skill/review/SKILL.md\n---\n";
const HEADER = "---\nname: review\ndescription: Reads a diff\n---\n";

describe("the start of a document that its card tells", () => {
  it("is Tisty's own lines alone for a rule, though a header of its own follows", () => {
    const front = "---\nagent: claude/rule/CLAUDE.md\n---\n";
    expect(keptApart(`${front}${HEADER}# Rules\n`)).toBe(front);
  });

  it("takes every line of a hook and none of its script", () => {
    const front = "---\nagent: global/hook/guard.sh\nhook-event: stop\nhook-timeout: 10\n---\n";
    expect(keptApart(`${front}\`\`\`sh\nexit 0\n\`\`\`\n`)).toBe(front);
  });

  it("takes the header of a skill with Tisty's lines", () => {
    expect(keptApart(`${AGENT}${HEADER}# Review\n`)).toBe(`${AGENT}${HEADER}`);
  });

  it("leaves in sight a skill that starts with a rule across the page and has no header", () => {
    const words = "---\n\nFirst part\n\n---\n\nSecond part\n";
    expect(keptApart(`${AGENT}${words}`)).toBe(AGENT);
  });

  it("leaves in sight the header of a skill that lacks its name or what it does", () => {
    for (const lines of [
      "name: review\n",
      "description: Reads a diff\n",
      "name: review\ndescription:\n",
      'name: review\ndescription: ""\n',
    ])
      expect(keptApart(`${AGENT}---\n${lines}---\n# Review\n`)).toBe(AGENT);
  });

  it("takes a header told between quotes", () => {
    const quoted = '---\nname: "review"\ndescription: "Reads: a diff"\n---\n';
    expect(keptApart(`${AGENT}${quoted}# Review\n`)).toBe(`${AGENT}${quoted}`);
  });

  it("leaves in sight a header with no line after it, where the words would join its end", () => {
    expect(keptApart(`${AGENT}${HEADER.trimEnd()}`)).toBe(AGENT);
  });

  it("leaves the header of another file of the skill among its words", () => {
    const other = "---\nagent: claude/skill/review/notes.md\n---\n";
    expect(keptApart(`${other}${HEADER}# Notes\n`)).toBe(other);
  });

  it("keeps the line ends of Windows as they are", () => {
    const front = `${AGENT}${HEADER}`.split("\n").join("\r\n");
    expect(keptApart(`${front}# Review\r\n`)).toBe(front);
  });

  it("keeps the byte order mark with what is apart", () => {
    const front = `\uFEFF${AGENT}${HEADER}`;
    expect(keptApart(`${front}# Review\n`)).toBe(front);
  });

  it("takes nothing of a document that is no agent's", () => {
    expect(keptApart("# Review\n")).toBe("");
  });
});
