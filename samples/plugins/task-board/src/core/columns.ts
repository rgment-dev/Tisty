import type { ListCard, TaskCard } from "tisty-api";

/** The column of what is done. No list has this id. */
export const DONE = "done";
/** The column of the tasks that are in no list. */
export const NO_LIST = "none";

export interface Column {
  readonly id: string;
  /** What the list is called, or null for the two columns that are no list. */
  readonly name: string | null;
  readonly tasks: readonly TaskCard[];
}

export const columnOf = ({ closed, list }: TaskCard): string => (closed ? DONE : (list ?? NO_LIST));

/** The columns in the person's order. A list they put away shows only while it has something to do. */
export function columnsOf(lists: readonly ListCard[], tasks: readonly TaskCard[]): Column[] {
  const whole = tasks.filter(({ partOf }) => partOf === null);
  const column = (id: string, name: string | null): Column => ({
    id,
    name,
    tasks: whole.filter((one) => columnOf(one) === id),
  });
  const all = lists.map((one) => ({ archived: one.archived, column: column(one.id, one.name) }));
  const shown = all.filter((one) => !one.archived || one.column.tasks.length > 0);
  return [column(NO_LIST, null), ...shown.map((one) => one.column), column(DONE, null)];
}
