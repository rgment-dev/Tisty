import type { CommandRunArgs, TalkCard } from "tisty-api";

/** The document or the task a conversation may be about. */
export type Near = { readonly doc: string } | { readonly task: string };

/** What the view was opened beside, as Tisty names it: a document by its file, a task by its id. */
export function nearOf(id: string | undefined): Near | null {
  if (id === undefined) return null;
  return id.endsWith(".md") ? { doc: id } : { task: id };
}

/** What the menu was on, or null when the plugin may not read it. */
export function askedOf({ doc, task }: CommandRunArgs): Near | null {
  if (doc !== undefined) return { doc };
  return task === undefined ? null : { task };
}

const isAbout = ({ of }: TalkCard, near: Near): boolean =>
  of !== null && ("doc" in near ? of.doc === near.doc : of.task === near.task);

/** The latest conversation under way about it, if there is one. */
export const talkAbout = (talks: readonly TalkCard[], near: Near): TalkCard | undefined =>
  talks
    .filter((one) => one.state !== "closed" && isAbout(one, near))
    .sort((one, other) => (one.at < other.at ? 1 : -1))[0];
