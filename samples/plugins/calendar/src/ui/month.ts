import type { FileEvent, TaskCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import { daysAround, movedTo, plus, whenOf } from "../core/days.ts";
import type { Words } from "../words/index.ts";

export interface Month {
  /** Any day of the month that shows. */
  readonly day: string;
  readonly today: string;
  readonly tasks: readonly TaskCard[];
  readonly events: readonly FileEvent[];
}

interface Actions {
  complete(id: string): void;
  move(id: string, when: string): void;
  open(id: string): void;
}

const STEPS: Readonly<Record<string, number>> = {
  ArrowLeft: -1,
  ArrowRight: 1,
  ArrowUp: -7,
  ArrowDown: 7,
};

const hourOf = (when: string) => (when.length > 10 ? `${when.slice(11, 16)} ` : "");

/** Draws a month. A task goes to another day by dragging it, or with Alt and the arrows. */
export function monthView(actions: Actions) {
  let held: TaskCard | null = null;

  function row(task: TaskCard) {
    let now = task;
    const tick = made("input", { type: "checkbox" });
    const title = made("button", { type: "button", className: "plain" });
    const one = made("li", { draggable: true }, tick, title);
    tick.onclick = (event) => {
      // It leaves the month once Tisty says it is done.
      event.preventDefault();
      actions.complete(task.id);
    };
    title.onclick = () => actions.open(task.id);
    title.setAttribute(
      "aria-keyshortcuts",
      "Alt+ArrowLeft Alt+ArrowRight Alt+ArrowUp Alt+ArrowDown",
    );
    title.onkeydown = (event) => {
      const days = STEPS[event.key];
      const when = whenOf(now);
      if (!event.altKey || days === undefined || when === null) return;
      event.preventDefault();
      actions.move(now.id, movedTo(when, plus(when.slice(0, 10), days)));
    };
    one.ondragstart = ({ dataTransfer }) => {
      held = now;
      dataTransfer?.setData("text/plain", now.title);
    };
    one.ondragend = () => {
      held = null;
    };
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
    one.ondragover = (event) => {
      if (held) event.preventDefault();
    };
    one.ondrop = (event) => {
      event.preventDefault();
      const when = held && whenOf(held);
      if (held && when && !when.startsWith(day)) actions.move(held.id, movedTo(when, day));
      held = null;
    };
    return ({ day: shown, today, events }: Month, tasks: readonly HTMLElement[], words: Words) => {
      one.className = day.slice(0, 7) === shown.slice(0, 7) ? "day" : "day other";
      one.ariaLabel = words.day(day);
      one.ariaCurrent = day === today ? "date" : null;
      const mine = events.filter(({ startsAt }) => startsAt.startsWith(day));
      const told = mine.map(({ startsAt, title }) =>
        made("li", { className: "event" }, hourOf(startsAt) + title),
      );
      place(rows, [...told, ...tasks]);
      return one;
    };
  }

  const drawCells = new Map<string, ReturnType<typeof cell>>();
  const names = Array.from({ length: 7 }, () => made("small"));
  const grid = made("div", { className: "month" });
  grid.setAttribute("role", "grid");
  for (const one of names) one.setAttribute("role", "columnheader");
  return (month: Month, words: Words): HTMLElement => {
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
    return grid;
  };
}
