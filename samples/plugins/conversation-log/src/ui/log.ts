import type { MirrorCard, PlaceCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import { docOf, emptyOf, fileOf, may, titleOf } from "../core/log.ts";
import type { Words } from "../words/index.ts";

export interface Log {
  readonly source: PlaceCard | null;
  /** The conversations, or null until they are read. */
  readonly cards: readonly MirrorCard[] | null;
  /** Whether the person lets the plugin read documents, and so know the name of a file. */
  readonly mayRead: boolean;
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
  const note = made("p");
  const buttons = made("div", { className: "actions" });
  const rows = made("ul", { className: "rows" });
  const drawRows = each(
    (card: MirrorCard) => fileOf(card) ?? "",
    () => row(actions),
  );

  return ({ source, cards, mayRead }: Log, words: Words): HTMLElement[] => {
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
      // Until they are read, they may be coming already.
      cards?.length === 0 || may(known, "set") ? bring : null,
      may(known, "drop") ? stop : null,
    ]);
    const empty = emptyOf(known);
    const files = known.filter((one) => fileOf(one) !== null);
    const unnamed = known.filter((one) => one.of !== null && fileOf(one) === null);
    // Allowed to read them, a name is missing for another reason, and Tisty says which.
    const why = mayRead ? unnamed[0]?.said : words.unnamed(unnamed.length);
    say(note, empty?.said ?? why ?? "");
    place(rows, drawRows(files));
    return [summary, buttons, ...(empty || unnamed.length > 0 ? [note] : []), rows];
  };
}
