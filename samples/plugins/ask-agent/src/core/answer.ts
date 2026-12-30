import type { TalkPiece } from "tisty-api";

export interface Answer {
  readonly question: string;
  /** What the agent said since, in Markdown. Empty until it says something. */
  readonly text: string;
  /** What Tisty told since, as that the agent stopped, or null. */
  readonly notice: string | null;
}

/** The last question of a conversation and what was said to it, or null when nothing was asked. */
export function lastAnswer(items: readonly TalkPiece[]): Answer | null {
  const at = items.findLastIndex(({ kind }) => kind === "sent");
  const asked = items[at];
  if (asked?.kind !== "sent") return null;
  const since = items.slice(at + 1);
  const said = since.flatMap((one) => (one.kind === "said" ? [one.text] : []));
  const told = since.findLast(({ kind }) => kind === "notice");
  const notice = told?.kind === "notice" ? told.text : null;
  return { question: asked.text, text: said.join("\n\n"), notice };
}

/** The answer as a document, under the first line of its question. */
export function documentOf({ question, text }: Pick<Answer, "question" | "text">): string {
  const [title = ""] = question.trim().split("\n");
  const heading = title.replace(/^#+\s*/, "");
  return heading === "" ? `${text}\n` : `# ${heading}\n\n${text}\n`;
}
