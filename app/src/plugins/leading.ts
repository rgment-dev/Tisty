import { addressed, docAimed, ours, TASK } from "../markdown";
import type { Thing } from "./kept/things";

export type Led = Thing | { readonly kind: "web"; readonly href: string };

/** Where a link of a document leads, as pressing it on its page does; nothing for what the page would not open either. */
export function ledTo(to: string): Led | undefined {
  const aimed = docAimed(to);
  if (aimed) return aimed.file ? { kind: "doc", id: aimed.file } : undefined;
  if (to.startsWith(TASK)) {
    const id = to.slice(TASK.length);
    return id ? { kind: "task", id } : undefined;
  }
  if (/^(https?:\/\/|mailto:)\S+$/i.test(to) || addressed(to)) return { kind: "web", href: to };
  return to && ours(to) ? { kind: "file", id: to } : undefined;
}
