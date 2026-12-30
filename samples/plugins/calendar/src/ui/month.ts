import type { TaskCard } from "tisty-api";
import { dragging } from "../../sdk/drag.ts";
import { each, made, place, say } from "../../sdk/draw.ts";
import { daysAround, movedTo, whenOf } from "../core/days.ts";
import type { Words } from "../words/index.ts";

export interface Month {
  /** Any day of the month that shows. */
  readonly day: string;
  readonly today: string;
  readonly tasks: readonly TaskCard[];
}

interface Actions {
  complete(id: string): void;
  move(id: string, when: string): void;
  open(id: string): void;
}

const hourOf = (when: string) => (when.length > 10 ? `${when.slice(11, 16)} ` : "");

/** Draws a month. A task goes to another day by dragging it, or with the keys. */
export function monthView(actions: Actions) {
  let dayName = (day: string) => day;
  const moving = dragging<TaskCard, string>(
    (task, day) => {
      const when = whenOf(task);
      if (when) actions.move(task.id, movedTo(when, day));
    },
    (day) => dayName(day),
  );

  function row(task: TaskCard) {
    let now = task;
    const tick = made("input", { type: "checkbox" });
    const title = made("button", { type: "button", className: "plain" });
    const one = made("li", {}, tick, title);
    moving.take(one, () => now);
    tick.onclick = (event) => {
      // It leaves the month once Tisty says it is done.
      event.preventDefault();
      actions.complete(task.id);
    };
    title.onclick = () => actions.open(task.id);
    return (said: TaskCard, words: Words) => {
      now = said;
      tick.ariaLabel = words.complete(said.title);
      say(title, hourOf(whenOf(said) ?? "") + said.title);
      return one;
    };
  }

  const drawTasks = each(({ id }: TaskCard) => id, row);

  function cell(day: string) {
    const number = made("time", { dateTime: day }, String(Number(day.slice(8))));
    const rows = made("ul");
    const one = made("div", {}, number, rows);
    one.setAttribute("role", "gridcell");
    moving.land(one, day);
    return ({ day: shown, today }: Month, here: readonly HTMLElement[], words: Words) => {
      one.className = day.slice(0, 7) === shown.slice(0, 7) ? "day" : "day other";
      one.ariaLabel = words.day(day);
      one.ariaCurrent = day === today ? "date" : null;
      place(rows, here);
      return one;
    };
  }

  const drawCells = new Map<string, ReturnType<typeof cell>>();
  const names = Array.from({ length: 7 }, () => made("small"));
  const grid = made("div", { className: "month" });
  grid.setAttribute("role", "grid");
  for (const one of names) one.setAttribute("role", "columnheader");
  return (month: Month, words: Words): HTMLElement => {
    dayName = words.day;
    const focused = document.activeElement;
    const days = daysAround(month.day, words.weekStart);
    const shown = month.tasks.filter((one) => days.includes(whenOf(one)?.slice(0, 10) ?? ""));
    const rows = drawTasks(shown, words);
    const cells = days.map((day) => {
      const draw = drawCells.get(day) ?? cell(day);
      drawCells.set(day, draw);
      return draw(
        month,
        rows.filter((_, at) => whenOf(shown[at] as TaskCard)?.startsWith(day)),
        words,
      );
    });
    for (const [at, one] of names.entries()) say(one, words.weekday(days[at] as string));
    place(grid, [...names, ...cells]);
    // A task that went to another day takes the person with it.
    if (
      focused instanceof HTMLElement &&
      focused !== document.activeElement &&
      grid.contains(focused)
    )
      focused.focus();
    return grid;
  };
}
