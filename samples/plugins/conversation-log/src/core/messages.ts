import type { Shaped } from "tisty-api";

// What a tool gave is left out: it is long, and a document holds 500 KB.
const SPEAKERS = ["user", "assistant"];

interface Message {
  readonly role: string;
  readonly text: string;
}

// A message may hold what a terminal wrote or half an emoji, where it was cut, and Tisty takes neither.
const plain = (text: string): string =>
  text.replaceAll(/\r\n?/g, "\n").replaceAll(/[^\P{Cc}\n\t]|\p{Cs}/gu, "");

/** The message a line holds, or null: a program writes there more than what was said. */
function messageIn(line: string): Message | null {
  try {
    const { role, text } = (JSON.parse(line) ?? {}) as Partial<Message>;
    if (typeof role !== "string" || typeof text !== "string") return null;
    return SPEAKERS.includes(role) ? { role, text: plain(text).trim() } : null;
  } catch {
    return null;
  }
}

const quoted = (text: string): string =>
  text
    .split("\n")
    .map((line) => (line === "" ? ">" : `> ${line}`))
    .join("\n");

/** What the person said goes as a quote and what they were answered as it is, so it reads in any language. */
const wordsOf = ({ role, text }: Message): string => (role === "user" ? quoted(text) : text);

/** A piece of a conversation as Markdown, or nothing when nobody speaks in it. Tisty cuts the file, joins the pieces and keeps them. */
export function shapedOf(piece: string): Shaped {
  const said = piece.split("\n").flatMap((line) => {
    const message = messageIn(line);
    return message === null || message.text === "" ? [] : [wordsOf(message)];
  });
  const text = said.map((one) => `${one}\n\n`).join("");
  return { items: text === "" ? [] : [{ key: null, text, fields: {} }] };
}
