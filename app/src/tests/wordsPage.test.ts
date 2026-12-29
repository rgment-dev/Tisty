import { describe, expect, it } from "vitest";
import { headOf, under } from "../ui/wordsPage";

const shown = (body: string) => body.slice(headOf(body).length);

describe("the title of a step's page", () => {
  it.each([
    ["a title alone", "# Uno\n", "# Uno\n", ""],
    ["a title without a final newline", "# Uno", "# Uno", ""],
    ["a title and words", "# Uno\n\nwords\n", "# Uno\n\n", "words\n"],
    ["front matter", "---\na: 1\n---\n# Uno\n\nwords\n", "---\na: 1\n---\n# Uno\n\n", "words\n"],
    ["front matter and no title", "---\na: 1\n---\nwords\n", "---\na: 1\n---\n", "words\n"],
    ["no title", "words\n", "", "words\n"],
    ["a hash with no space", "#uno\nwords\n", "", "#uno\nwords\n"],
    ["a lower heading", "## Uno\nwords\n", "", "## Uno\nwords\n"],
    ["CRLF lines", "# Uno\r\n\r\nwords\r\n", "# Uno\r\n\r\n", "words\r\n"],
    ["code indented under the title", "# Uno\n\n    code\n", "# Uno\n\n", "    code\n"],
    ["a comment in code under the title", "# Uno\n\n    # not it\n", "# Uno\n\n", "    # not it\n"],
  ])("is kept apart from the words with %s", (_, body, head, words) => {
    expect(headOf(body)).toBe(head);
    expect(shown(body)).toBe(words);
    expect(under(headOf(body), shown(body))).toBe(body);
  });

  it.each(["# Uno\n", "# Uno\n\n", "# Uno", "# Uno\r\n\r\n"])(
    "goes back in front of what is typed under %j",
    (head) => {
      const whole = under(head, "typed\n");

      expect(headOf(whole).startsWith("# Uno")).toBe(true);
      expect(shown(whole)).toBe("typed\n");
    },
  );

  it("is put on its own line when the page ended without a newline", () => {
    expect(under("# Uno", "typed")).toBe("# Uno\n\ntyped");
    expect(under("# Uno", "")).toBe("# Uno");
  });
});
