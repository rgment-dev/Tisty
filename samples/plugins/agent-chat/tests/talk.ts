import type { LiveKind, LiveWatchArgs, TalkCard, TalkPiece, TalkRead } from "tisty-api";
import { eventually, type Mine } from "../sdk/simulated.mjs";

type View = Awaited<ReturnType<Mine["open"]>>;

export const TALK = "01K00000000000000000000001";
export const OTHER = "01K00000000000000000000002";
export const TASK = "01K00000000000000000000003";
export const DOC = "2026-01-01-trip.md";

export const card = (said: Partial<TalkCard> = {}): TalkCard => ({
  talk: TALK,
  agent: "Helper",
  title: "Plan the trip",
  of: null,
  state: "resting",
  resumes: true,
  at: "2026-01-01T10:00:00Z",
  ...said,
});

export const reading = (items: TalkPiece[], said: Partial<TalkRead> = {}): TalkRead => ({
  talk: TALK,
  state: "resting",
  items,
  options: [],
  veiled: 0,
  next: null,
  ...said,
});

export const said = (id: string, text: string): TalkPiece => ({ kind: "said", id, text });

const done = { answer: "done" } as const;

/** A Tisty with conversations. What it watches is named after the call that reads it. */
export const answers = {
  "live.watch": ({ method }: LiveWatchArgs) => ({ watch: method }),
  "live.drop": null,
  "mirror.list": { items: [], next: null },
  "mirror.set": { ...done, mirrors: ["chat"], changes: [], more: false },
  "talks.open": { ...done, talk: TALK },
  "talks.fill": done,
  "talks.set": done,
  "talks.stop": done,
  "talks.close": done,
  "talks.handOff": done,
};

/** Tells the view of a change, once it watches that call. */
export async function changed(
  mine: Mine,
  view: View,
  watch: "talks.get" | "talks.list",
  value: unknown,
  kind: LiveKind = "whole",
) {
  await eventually(
    () => mine.asked("live.watch").some(({ args }) => (args as LiveWatchArgs).method === watch),
    `${watch} is watched`,
  );
  await mine.ask(view, "live.changed", { watch, kind, value });
}

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();

/** The view with a conversation open that says this. */
export async function talking(mine: Mine, read: TalkRead): Promise<View> {
  const view = await mine.open("view.html");
  await changed(mine, view, "talks.list", { items: [card()], next: null });
  await press(view, "Plan the trip");
  await changed(mine, view, "talks.get", read);
  return view;
}
