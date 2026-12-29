import type { TalkCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";

interface Actions {
  open(card: TalkCard): void;
  start(): void;
}

function row(actions: Actions) {
  let card: TalkCard;
  const onclick = () => actions.open(card);
  const title = made("button", { type: "button", className: "plain", onclick });
  const state = made("small");
  const one = made("li", {}, title, state);
  return (now: TalkCard, words: Words) => {
    card = now;
    say(title, now.title ?? now.agent);
    say(state, words.state[now.state]);
    return one;
  };
}

/** Draws the conversations there are to go on with, and the button that starts one. */
export function talksView(actions: Actions) {
  const start = made("button", { type: "button", className: "main", onclick: actions.start });
  const buttons = made("div", { className: "actions" }, start);
  const summary = made("p");
  const rows = made("ul", { className: "rows" });
  const drawRows = each(
    ({ talk }: TalkCard) => talk,
    () => row(actions),
  );

  return (talks: readonly TalkCard[] | null, words: Words): HTMLElement[] => {
    const known = (talks ?? []).filter(({ state, resumes }) => state !== "closed" || resumes);
    say(start, words.start);
    say(summary, talks === null ? words.loading : words.none);
    place(rows, drawRows(known, words));
    return [buttons, known.length > 0 ? rows : summary];
  };
}
