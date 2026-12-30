import { each, made, say } from "../../sdk/draw.ts";
import type { Day } from "../core/days.ts";
import type { Words } from "../words/index.ts";

export interface Notes {
  readonly text: string;
  /** The days that show, or null until they are read. */
  readonly days: readonly Day[] | null;
  readonly html: ReadonlyMap<string, string>;
  /** On how many days of the last week there is a note, or null when it is not known. */
  readonly week: number | null;
  /** Whether the person may write now. */
  readonly isOpen: boolean;
}

interface Actions {
  addSound(): void;
  discard(): void;
  openLink(link: number): void;
  save(): void;
  write(text: string): void;
}

/** Draws where a note is written and, under it, the days there are. */
export function notesSheet(actions: Actions) {
  const field = made("textarea", { oninput: () => actions.write(field.value) });
  const button = (onclick: () => void) => made("button", { type: "button", onclick });
  const [sound, save, discard] = [
    button(actions.addSound),
    button(actions.save),
    button(actions.discard),
  ];
  save.className = "main";
  const buttons = made("div", { className: "actions" }, sound, save, discard);
  const note = made("div", { className: "note" }, field, buttons);
  const week = made("p");
  const summary = made("p");
  const drawDays = each(
    ({ key }: Day) => key,
    () => {
      const title = made("h2");
      const words = made("div", { className: "tisty-words" });
      const one = made("section", { className: "day" }, title, words);
      let drawn = "";
      words.onclick = (event) => {
        const link = (event.target as Element).closest<HTMLElement>("[data-link]");
        if (link === null) return;
        event.preventDefault();
        actions.openLink(Number(link.dataset.link));
      };
      return ({ day, entry }: Day, html: Notes["html"], said: Words) => {
        say(title, said.day(day));
        const now = html.get(entry) ?? "";
        // Put again only when it changes, or a recording would stop as another day is written.
        if (now !== drawn) words.innerHTML = now;
        drawn = now;
        return one;
      };
    },
  );

  return (now: Notes, words: Words): (HTMLElement | null)[] => {
    field.ariaLabel = words.note;
    field.placeholder = words.note;
    field.readOnly = !now.isOpen;
    if (field.value !== now.text) field.value = now.text;
    say(sound, words.addSound);
    say(save, words.save);
    say(discard, words.discard);
    sound.disabled = !now.isOpen;
    for (const one of [save, discard]) one.disabled = !now.isOpen || now.text.trim() === "";
    say(week, now.week === null ? "" : words.week(now.week));
    say(summary, now.days === null ? words.loading : words.none);
    const days = drawDays(now.days ?? [], now.html, words);
    return [note, now.week === null ? null : week, ...(days.length > 0 ? days : [summary])];
  };
}
