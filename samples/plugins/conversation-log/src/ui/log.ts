import type { MirrorCard, PlaceCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import { docOf, emptyOf, fileOf, may, titleOf } from "../core/log.ts";
import type { Words } from "../words/index.ts";

export interface Log {
  readonly source: PlaceCard | null;
  /** The conversations, or null until they are read. */
  readonly cards: readonly MirrorCard[] | null;
}

interface Actions {
  bring(): void;
  chooseFolder(): void;
  open(doc: string): void;
  stop(): void;
}

function row(actions: Actions) {
  let doc: string | null = null;
  const onclick = () => doc !== null && actions.open(doc);
  const title = made("button", { type: "button", className: "plain", onclick });
  const said = made("small");
  const one = made("li", {}, title, said);
  return (card: MirrorCard) => {
    doc = docOf(card);
    title.disabled = doc === null;
    say(title, titleOf(card));
    say(said, card.said);
    return one;
  };
}

/** Draws where the conversations come from and each one, to open it. */
export function logView(actions: Actions) {
  const button = (onclick: () => void) => made("button", { type: "button", onclick });
  const [choose, bring, stop] = [
    button(actions.chooseFolder),
    button(actions.bring),
    button(actions.stop),
  ];
  bring.className = "main";
  const summary = made("p");
  const nothing = made("p");
  const buttons = made("div", { className: "actions" });
  const rows = made("ul", { className: "rows" });
  const drawRows = each(fileOf, () => row(actions));

  return ({ source, cards }: Log, words: Words): HTMLElement[] => {
    const known = cards ?? [];
    say(choose, source === null ? words.choose : words.change);
    say(bring, words.bring);
    say(stop, words.stop);
    bring.disabled = source?.state !== "ready";
    if (cards === null) say(summary, words.loading);
    else if (source === null) say(summary, words.none);
    else say(summary, words.source[source.state](source.title));
    place(buttons, [
      known.length === 0 || may(known, "place") ? choose : null,
      known.length === 0 ? bring : null,
      may(known, "drop") ? stop : null,
    ]);
    const empty = emptyOf(known);
    say(nothing, empty?.said ?? "");
    const files = known.filter((one) => one !== empty);
    place(rows, drawRows(files));
    return [summary, buttons, empty ? nothing : rows];
  };
}
