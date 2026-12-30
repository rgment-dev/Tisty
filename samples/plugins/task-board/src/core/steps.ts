import type { TaskCard } from "tisty-api";
import { DONE, NO_LIST } from "./columns.ts";

export type Step =
  | { readonly does: "close" | "reopen"; readonly id: string }
  | { readonly does: "move"; readonly id: string; readonly list: string | null };

/** What takes a task to a column: a closed one opens first, since Tisty changes only what is open. */
export function stepsTo({ id, closed, list }: TaskCard, column: string): Step[] {
  if (column === DONE) return closed ? [] : [{ does: "close", id }];
  const wanted = column === NO_LIST ? null : column;
  return [
    ...(closed ? [{ does: "reopen", id } as const] : []),
    ...(list === wanted ? [] : [{ does: "move", id, list: wanted } as const]),
  ];
}
