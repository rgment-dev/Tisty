import type { TalkPiece } from "tisty-api";

export interface Answer {
  readonly question: string;
  /** What the agent said since, in Markdown. Empty until it says something. */
  readonly text: string;
}

/** The last question of a conversation and what was said to it, or null when nothing was asked. */
export function lastAnswer(items: readonly TalkPiece[]): Answer | null {
  const at = items.findLastIndex(({ kind }) => kind === "sent");
  const asked = items[at];
  if (asked?.kind !== "sent") return null;
  const said = items.slice(at + 1).flatMap((one) => (one.kind === "said" ? [one.text] : []));
  return { question: asked.text, text: said.join("\n\n") };
}

/** The answer as a document, under the first line of its question. */
export function documentOf({ question, text }: Answer): string {
  const [title = ""] = question.trim().split("\n");
  const heading = title.replace(/^#+\s*/, "");
  return heading === "" ? `${text}\n` : `# ${heading}\n\n${text}\n`;
}
