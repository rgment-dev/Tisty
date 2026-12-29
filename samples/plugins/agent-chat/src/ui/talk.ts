import type { TalkOption, TalkPiece, TalkRead } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";
import { pieceOf } from "./piece.ts";

export interface Shown {
  /** Null until it is read. */
  readonly talk: TalkRead | null;
  /** What it is about, in a few words, or null. */
  readonly title: string | null;
  /** Null until it is known. */
  readonly isSaved: boolean | null;
}

export interface TalkActions {
  back(): void;
  choose(option: string, value: string): void;
  close(): void;
  handOff(): void;
  quote(text: string): void;
  save(): void;
  stop(): void;
}

function choice({ option }: TalkOption, choose: TalkActions["choose"]) {
  const list = made("select");
  const label = made("label", {}, list);
  const title = document.createTextNode("");
  label.prepend(title);
  let value = "";
  let drawn = "";
  list.onchange = () => {
    const wanted = list.value;
    // Nothing changes until the person confirms it to Tisty.
    list.value = value;
    choose(option, wanted);
  };
  return (now: TalkOption) => {
    const said = JSON.stringify(now);
    // Made again under the pointer, a list the person has open would lose their place.
    if (said === drawn) return label;
    drawn = said;
    title.data = `${now.title} `;
    list.replaceChildren(
      ...now.values.map((one) => made("option", { value: one.value }, one.title)),
    );
    value = now.value;
    list.value = value;
    return label;
  };
}

/** Draws a conversation: what was said and done, what it is doing, and what the person can do with it. */
export function talkView(actions: TalkActions) {
  const button = (onclick: () => void) => made("button", { type: "button", onclick });
  const [back, stop, save, handOff, close] = [
    button(actions.back),
    button(actions.stop),
    button(actions.save),
    button(actions.handOff),
    button(actions.close),
  ];
  const heading = made("h1");
  const state = made("p", { className: "quiet", role: "status" });
  const saved = made("p", { className: "quiet" });
  const buttons = made("div", { className: "actions" });
  const pieces = made("div");
  const drawPieces = each(
    ({ id }: TalkPiece) => id,
    () => pieceOf(actions.quote),
  );
  const drawChoices = each(
    ({ option }: TalkOption) => option,
    (one) => choice(one, actions.choose),
  );

  return ({ talk, title, isSaved }: Shown, words: Words): (HTMLElement | null)[] => {
    const isOpen = talk !== null && talk.state !== "closed";
    say(heading, title ?? "");
    say(back, words.back);
    say(stop, words.stop);
    say(save, words.save);
    say(saved, words.saved);
    say(handOff, words.handOff);
    say(close, words.close);
    say(state, talk ? words.state[talk.state] : words.loading);
    place(buttons, [
      back,
      talk?.state === "working" ? stop : null,
      isSaved === false ? save : null,
      isOpen ? handOff : null,
      isOpen ? close : null,
      ...drawChoices(isOpen ? talk.options : []),
    ]);
    place(pieces, drawPieces(talk?.items ?? [], words));
    return [buttons, title === null ? null : heading, isSaved ? saved : null, pieces, state];
  };
}
