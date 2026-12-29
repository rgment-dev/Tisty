import { datesIn } from "./dates.ts";

export const en = {
  ...datesIn("en"),
  weekStart: 0,
  failed: "It could not be done. Try again.",
  last: "Previous month",
  next: "Next month",
  goToday: "Today",
  chooseEvents: "Show a calendar file",
  morning: "Tell me each morning",
  complete: (title: string) => `Complete ${title}`,
  today: (tasks: number) =>
    tasks === 1 ? "You have 1 task for today." : `You have ${tasks} tasks for today.`,
};
