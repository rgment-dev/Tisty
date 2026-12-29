import type { MirrorCard, PlaceCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import { emptyOf, fileOf, isPaused, keyOf, may } from "../core/mirror.ts";
import type { Words } from "../words/index.ts";

export interface Mirror {
  /** The folder of Tisty, or null until the person chooses one. */
  readonly folder: string | null;
  readonly target: PlaceCard | null;
  /** How each file stands, or null until it is read. */
  readonly cards: readonly MirrorCard[] | null;
}

interface Actions {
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
  const one = made("li", {}, file, said);
  return (card: MirrorCard, words: Words) => {
    review = card.review;
    say(file, fileOf(card));
    // Tisty says how it stands, and why, in the person's language.
    say(said, card.said);
    say(decide, words.decide);
    place(one, [file, said, review === null ? null : decide]);
    return one;
  };
}

/** Draws the two folders, how each file stands and only what can be done now. */
export function mirrorView(actions: Actions) {
  let paused = false;
  const button = (onclick: () => void) => made("button", { type: "button", onclick });
  const [folder, target, begin, run, pause, stop] = [
    button(actions.openSettings),
    button(actions.choosePlace),
    button(actions.begin),
    button(actions.run),
    button(() => actions.pause(!paused)),
    button(actions.stop),
  ];
  begin.className = "main";
  const summary = made("p");
  const nothing = made("p");
  const buttons = made("div", { className: "actions" });
  const rows = made("ul", { className: "rows" });
  const drawRows = each(keyOf, () => row(actions));

  return (mirror: Mirror, words: Words): HTMLElement[] => {
    const cards = mirror.cards ?? [];
    const isOn = cards.length > 0;
    const isReady = mirror.folder !== null && mirror.target?.state === "ready";
    paused = isPaused(cards);
    say(folder, mirror.folder === null ? words.chooseFolder : words.changeFolder);
    say(target, mirror.target === null ? words.chooseTarget : words.changeTarget);
    say(begin, words.begin);
    say(run, words.run);
    say(pause, paused ? words.resume : words.pause);
    say(stop, words.stop);
    const where = mirror.target;
    if (mirror.cards === null) say(summary, words.loading);
    else if (mirror.folder === null) say(summary, words.noFolder);
    else if (where === null) say(summary, words.noTarget);
    else say(summary, words.target[where.state](where.title));
    begin.disabled = !isReady;
    place(buttons, [
      ...(isOn ? [] : [folder, target, begin]),
      may(cards, "place") ? target : null,
      may(cards, "run") ? run : null,
      may(cards, "pause") ? pause : null,
      may(cards, "drop") ? stop : null,
    ]);
    const empty = emptyOf(cards);
    say(nothing, empty?.said ?? "");
    const files = cards.filter((one) => one !== empty);
    place(rows, drawRows(files, words));
    return [summary, buttons, empty ? nothing : rows];
  };
}
