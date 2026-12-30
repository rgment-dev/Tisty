import { dayIn } from "./day.ts";

export const en = {
  loading: "Loading…",
  none: "You have no notes yet.",
  failed: "It could not be done. Try again.",
  note: "What is it about?",
  addSound: "Add a recording",
  save: "Save",
  discard: "Discard",
  waiting: "The note waits for you to decide where it goes.",
  week: (days: number) => `Days with notes in the last week: ${days}.`,
  day: dayIn("en"),
};
