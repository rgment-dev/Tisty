import { made, name, place, say } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";

interface Actions {
  chooseEvents(): void;
  last(): void;
  next(): void;
  setMorning(isWanted: boolean): void;
  today(): void;
}

/** Draws what month shows, how to go to another, and what else the plugin can do. */
export function bar(actions: Actions) {
  const button = (onclick: () => void) => made("button", { type: "button", onclick });
  const [last, today, next, events] = [
    button(actions.last),
    button(actions.today),
    button(actions.next),
    button(actions.chooseEvents),
  ];
  say(last, "‹");
  say(next, "›");
  const title = made("h1");
  const morning = made("input", { type: "checkbox" });
  const words = document.createTextNode("");
  const label = made("label", {}, morning, words);
  morning.onchange = () => {
    const isWanted = morning.checked;
    morning.checked = !isWanted;
    actions.setMorning(isWanted);
  };
  const one = made("div", { className: "actions" });
  return (day: string, isTold: boolean, said: Words): HTMLElement => {
    name(last, said.last);
    name(next, said.next);
    say(today, said.goToday);
    say(events, said.chooseEvents);
    say(title, said.month(day));
    words.data = ` ${said.morning}`;
    morning.checked = isTold;
    place(one, [last, today, next, title, events, label]);
    return one;
  };
}
