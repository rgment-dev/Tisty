import type { TalkDiff, TalkPiece } from "tisty-api";
import { made } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";

type Quote = (text: string) => void;

const change = ({ path, was, now }: TalkDiff) =>
  made(
    "details",
    {},
    made("summary", {}, path),
    ...(was === null ? [] : [made("pre", {}, made("del", {}, was))]),
    made("pre", {}, made("ins", {}, now)),
  );

/** What a piece shows, or nothing for one this view has no use for. */
function insideOf(piece: TalkPiece, words: Words, quote: Quote): (Node | string)[] {
  switch (piece.kind) {
    case "sent":
    case "earlier":
      return [made("strong", {}, words.you), `\n${piece.text}`];
    case "said": {
      const { text } = piece;
      const button = made("button", { type: "button", onclick: () => quote(text) }, words.quote);
      return [`${text}\n`, button];
    }
    case "thought":
      return [made("details", {}, made("summary", {}, words.thought), piece.text)];
    case "tool":
      return [
        `${piece.title} · ${words.step[piece.step]}`,
        ...piece.diffs.map(change),
        ...(piece.output === null ? [] : [made("pre", {}, piece.output)]),
      ];
    case "plan":
      return [piece.steps.map(({ text, step }) => `${text} · ${words.step[step]}`).join("\n")];
    case "notice":
      return [piece.text];
    default:
      return [];
  }
}

/** Draws a piece, and again only when it says something else, so what the person unfolded stays so. */
export function pieceOf(quote: Quote) {
  const one = made("div");
  let drawn = "";
  return (piece: TalkPiece, words: Words): HTMLElement | null => {
    const said = JSON.stringify([piece, words.you]);
    if (said !== drawn) {
      drawn = said;
      one.className = piece.kind === "tool" || piece.kind === "plan" ? "piece quiet" : "piece";
      const wasOpen = [...one.querySelectorAll("details")].map(({ open }) => open);
      one.replaceChildren(...insideOf(piece, words, quote));
      for (const [at, part] of one.querySelectorAll("details").entries())
        part.open = wasOpen[at] ?? false;
    }
    return one.hasChildNodes() ? one : null;
  };
}
