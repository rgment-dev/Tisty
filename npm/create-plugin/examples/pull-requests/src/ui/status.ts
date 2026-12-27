import { made, place, say } from "../../sdk/draw.ts";
import type { State } from "../core/state.ts";
import type { Words } from "../words/index.ts";

export interface Status {
  /** Null until the first check. */
  readonly state: State | null;
  readonly isChecking: boolean;
}

interface Actions {
  checkNow(): void;
  openSettings(): void;
}

const troubleOf = ({ trouble, said, next }: State, words: Words): string | null =>
  trouble && (said ?? words.trouble[trouble](next === null ? "" : words.time(next)));

/** Draws how the last check went, and what the person can do about it. */
export function status(into: Element, { checkNow, openSettings }: Actions) {
  const summary = made("p");
  const why = made("p", { className: "trouble", role: "alert" });
  const check = made("button", { type: "button", className: "main", onclick: checkNow });
  const settings = made("button", { type: "button", onclick: openSettings });
  const buttons = made("div", { className: "actions" }, check, settings);

  return ({ state, isChecking }: Status, words: Words): void => {
    const trouble = state && troubleOf(state, words);
    say(check, words.checkNow);
    say(settings, words.openSettings);
    say(why, trouble ?? "");
    if (isChecking) say(summary, words.checking);
    else say(summary, state ? words.found(state.found, words.time(state.at)) : words.never);
    into.setAttribute("aria-busy", String(isChecking));
    place(into, [trouble && !isChecking ? why : summary, buttons]);
  };
}
