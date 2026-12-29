import type { TaskCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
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
  let held: TaskCard | null = null;

  function card(task: TaskCard) {
    let now = task;
    const onclick = () => actions.open(task.id);
    const title = made("button", { type: "button", className: "plain", onclick });
    const where = made("select");
    const one = made("li", { className: "card task", draggable: true }, title, where);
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
    one.ondragstart = ({ dataTransfer }) => {
      held = now;
      // Not every engine drags what carries nothing.
      dataTransfer?.setData("text/plain", now.title);
    };
    one.ondragend = () => {
      held = null;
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
    const drawRows = each((task: TaskCard) => task.id, card);
    one.ondragover = (event) => {
      if (!held) return;
      event.preventDefault();
      one.classList.add("over");
    };
    one.ondragleave = ({ relatedTarget }) => {
      if (!one.contains(relatedTarget as Node | null)) one.classList.remove("over");
    };
    one.ondrop = (event) => {
      event.preventDefault();
      one.classList.remove("over");
      if (held) actions.move(held, id);
      held = null;
    };
    return (now: Column, columns: readonly Column[], words: Words) => {
      say(title, words.column(titleOf(now, words), now.tasks.length));
      place(rows, drawRows(now.tasks, columns, words));
      return one;
    };
  }

  const drawColumns = each(({ id }: Column) => id, column);
  const all = made("div", { className: "board" });
  return (columns: readonly Column[], words: Words): HTMLElement => {
    place(all, drawColumns(columns, columns, words));
    return all;
  };
}
