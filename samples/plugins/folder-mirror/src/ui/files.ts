import type { MirrorCard, PlaceCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import { docOf, emptyOf, fileOf, keyOf, may, pausedBy } from "../core/mirror.ts";
import type { Words } from "../words/index.ts";
import { type Past, type PastActions, versionsView } from "./versions.ts";

export interface Mirror {
  /** The folder of Tisty, or null until the person chooses one. */
  readonly folder: string | null;
  readonly target: PlaceCard | null;
  /** How each file stands, or null until it is read. */
  readonly cards: readonly MirrorCard[] | null;
  /** Whether the person lets the plugin read documents, and so know the name of a file. */
  readonly mayRead: boolean;
}

interface Actions extends PastActions {
  begin(): void;
  choosePlace(): void;
  decide(review: string): void;
  openSettings(): void;
  pause(isPaused: boolean): void;
  run(): void;
  stop(): void;
}

function row(actions: Actions) {
  let review: string | null = null;
  const file = made("span");
  const said = made("small");
  const onclick = () => review !== null && actions.decide(review);
  const decide = made("button", { type: "button", onclick });
  const drawVersions = versionsView(actions);
  const one = made("li", {}, file, said);
  return (card: MirrorCard, past: Past, words: Words) => {
    review = card.review;
    say(file, fileOf(card) ?? "");
    // Tisty says how it stands, and why, in the person's language.
    say(said, card.said);
    say(decide, words.decide);
    place(one, [
      file,
      said,
      review === null ? null : decide,
      ...drawVersions(docOf(card), past, words),
    ]);
    return one;
  };
}

/** Draws the two folders, how each file stands and only what can be done now. */
export function mirrorView(actions: Actions) {
  let isPaused = false;
  const button = (onclick: () => void) => made("button", { type: "button", onclick });
  const [folder, target, begin, run, pause, stop] = [
    button(actions.openSettings),
    button(actions.choosePlace),
    button(actions.begin),
    button(actions.run),
    button(() => actions.pause(!isPaused)),
    button(actions.stop),
  ];
  begin.className = "main";
  const summary = made("p");
  const note = made("p");
  const buttons = made("div", { className: "actions" });
  const rows = made("ul", { className: "rows" });
  const drawRows = each(keyOf, () => row(actions));

  return (mirror: Mirror, past: Past, words: Words): HTMLElement[] => {
    const cards = mirror.cards ?? [];
    const isOff = cards.length === 0;
    const isReady = mirror.folder !== null && mirror.target?.state === "ready";
    const by = pausedBy(cards);
    isPaused = by !== null;
    say(folder, mirror.folder === null ? words.chooseFolder : words.changeFolder);
    say(target, mirror.target === null ? words.chooseTarget : words.changeTarget);
    say(begin, words.begin);
    say(run, words.run);
    say(pause, isPaused ? words.resume : words.pause);
    say(stop, words.stop);
    const where = mirror.target;
    if (mirror.cards === null) say(summary, words.loading);
    else if (mirror.folder === null) say(summary, words.noFolder);
    else if (where === null) say(summary, words.noTarget);
    else say(summary, words.target[where.state](where.title));
    begin.disabled = !isReady;
    place(buttons, [
      ...(isOff ? [folder, target] : []),
      // Until they are read, there may be one already.
      mirror.cards?.length === 0 ? begin : null,
      // The yes it lacks here is asked for with the same folder, which this computer may not know yet.
      ...(may(cards, "set") ? [mirror.folder === null ? folder : null, begin] : []),
      may(cards, "place") ? target : null,
      may(cards, "run") ? run : null,
      may(cards, "pause") && by !== "person" ? pause : null,
      may(cards, "drop") ? stop : null,
    ]);
    const empty = emptyOf(cards);
    const files = cards.filter((one) => fileOf(one) !== null);
    const unnamed = cards.filter((one) => one.of !== null && fileOf(one) === null);
    // Allowed to read them, a name is missing for another reason, and Tisty says which.
    const why = mirror.mayRead ? unnamed[0]?.said : words.unnamed(unnamed.length);
    say(note, empty?.said ?? why ?? "");
    place(rows, drawRows(files, past, words));
    return [summary, buttons, ...(empty || unnamed.length > 0 ? [note] : []), rows];
  };
}
