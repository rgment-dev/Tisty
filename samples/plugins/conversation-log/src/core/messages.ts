import type { Shaped } from "tisty-api";

interface Message {
  readonly role: string;
  readonly text: string;
}

/** The message a line holds, or null: a program writes there more than what was said. */
function messageIn(line: string): Message | null {
  try {
    const { role, text } = (JSON.parse(line) ?? {}) as Partial<Message>;
    return typeof role === "string" && typeof text === "string" ? { role, text } : null;
  } catch {
    return null;
  }
}

const quoted = (text: string): string => text.replace(/^/gm, "> ").replaceAll(/^> $/gm, ">");

/** What the person said goes as a quote and what they were answered as it is, so it reads in any language. */
const wordsOf = ({ role, text }: Message): string =>
  role === "user" ? quoted(text.trim()) : text.trim();

/** A piece of a conversation as Markdown. Tisty cuts the file, joins the pieces and keeps them. */
export function shapedOf(piece: string): Shaped {
  const said = piece.split("\n").flatMap((line) => {
    const message = messageIn(line);
    return message === null || message.text.trim() === "" ? [] : [wordsOf(message)];
  });
  const text = said.map((one) => `${one}\n\n`).join("");
  return { items: [{ key: null, text, fields: {} }] };
}
