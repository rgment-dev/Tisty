import type { TaskCard } from "tisty-api";
import { dragging } from "../../sdk/drag.ts";
import { each, isPlacing, made, place, say } from "../../sdk/draw.ts";
import { type Column, columnOf, DONE } from "../core/columns.ts";
import type { Words } from "../words/index.ts";

interface Actions {
  move(task: TaskCard, column: string): void;
  open(id: string): void;
}

const OPENS_OR_LEAVES: ReadonlySet<string> = new Set([" ", "Enter", "Escape", "Shift", "Tab"]);

const titleOf = ({ id, name }: Column, words: Words): string =>
  name ?? (id === DONE ? words.done : words.noList);

/** Draws the columns, and tells when the person takes a task to another one: by dragging it, or from its list. */
export function board(actions: Actions) {
  const nameOf = new Map<string, string>();
  const cards = dragging(actions.move, (column) => nameOf.get(column) ?? "");

  // The task the person is on, and the button or the list of it that has the focus.
  let at: { readonly id: string; readonly part: HTMLElement } | null = null;

  function card(task: TaskCard) {
    let now = task;
    const onclick = () => actions.open(task.id);
    const title = made("button", { type: "button", className: "plain", onclick });
    const where = made("select");
    const one = made("li", { className: "card task" }, title, where);
    one.dataset.task = task.id;
    cards.take(one, () => now);
    one.addEventListener("focusin", ({ target }) => {
      at = { id: task.id, part: target as HTMLElement };
    });
    one.addEventListener("focusout", () => {
      if (!isPlacing()) at = null;
    });
    let drawn = "";
    where.onchange = () => {
      const wanted = where.value;
      where.value = columnOf(now);
      actions.move(now, wanted);
    };
    // Closed, Windows takes each arrow or letter as a choice, and the task would go through every column on the way.
    where.onkeydown = (event) => {
      if (!event.altKey && !OPENS_OR_LEAVES.has(event.key)) event.preventDefault();
    };
    return (said: TaskCard, columns: readonly Column[], words: Words) => {
      now = said;
      say(title, said.title);
      where.ariaLabel = words.moveTo(said.title);
      const names = columns.map((column) => [column.id, titleOf(column, words)] as const);
      if (JSON.stringify(names) !== drawn) {
        drawn = JSON.stringify(names);
        where.replaceChildren(...names.map(([value, name]) => made("option", { value }, name)));
      }
      where.value = columnOf(said);
      return one;
    };
  }

  function column({ id }: Column) {
    const title = made("h2");
    const rows = made("ul");
    const one = made("section", { className: "column" }, title, rows);
    cards.land(one, id);
    return (now: Column, cardOf: ReadonlyMap<string, HTMLElement>, words: Words) => {
      nameOf.set(id, titleOf(now, words));
      say(title, words.column(titleOf(now, words), now.tasks.length));
      place(
        rows,
        now.tasks.map((task) => cardOf.get(task.id) ?? null),
      );
      return one;
    };
  }

  /** A task that went to another column takes the person with it. */
  function goBack() {
    if (!at || document.activeElement !== document.body) return;
    const { id, part } = at;
    const its = all.querySelector<HTMLElement>(`[data-task="${id}"] button`);
    (part.isConnected ? part : its)?.focus();
  }

  const drawCards = each((task: TaskCard) => task.id, card);
  const drawColumns = each(({ id }: Column) => id, column);
  const lists = made("div", { className: "lists scroller" });
  const last = made("div", { className: "last" });
  // The bar of the lists takes from their height, so the last column gives up as much.
  new ResizeObserver(() => {
    last.style.marginBottom = `${lists.offsetHeight - lists.clientHeight}px`;
  }).observe(lists);
  const all = made("div", { className: "board" }, lists, last);
  return (columns: readonly Column[], words: Words): HTMLElement => {
    const tasks = columns.flatMap((one) => one.tasks);
    const rows = drawCards(tasks, columns, words);
    const cardOf = new Map(tasks.map(({ id }, index) => [id, rows[index] as HTMLElement]));
    const drawn = drawColumns(columns, cardOf, words);
    place(lists, drawn.slice(0, -1));
    place(last, drawn.slice(-1));
    goBack();
    return all;
  };
}
