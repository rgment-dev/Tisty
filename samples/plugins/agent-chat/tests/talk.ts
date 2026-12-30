import type { TalkCard, TalkPiece, TalkRead } from "tisty-api";
import type { Mine } from "../sdk/simulated.mjs";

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
  asks: true,
  resumes: true,
  at: "2026-01-01T10:00:00Z",
  ...said,
});

export const reading = (items: TalkPiece[], said: Partial<TalkRead> = {}): TalkRead => ({
  talk: TALK,
  state: "resting",
  asks: true,
  items,
  options: [],
  veiled: 0,
  next: null,
  ...said,
});

export const said = (id: string, text: string): TalkPiece => ({ kind: "said", id, text });

const done = { answer: "done" } as const;

/** A Tisty with no conversations yet. */
export const answers = {
  "talks.list": { items: [] as TalkCard[], next: null },
  "talks.get": reading([]),
  "mirror.list": { items: [], next: null },
  "mirror.set": { ...done, mirrors: ["chat"], changes: [], more: false },
  "talks.open": { ...done, talk: TALK },
  "talks.fill": done,
  "talks.set": done,
  "talks.stop": done,
  "talks.close": done,
  "talks.handOff": done,
};

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();

/** The view with a conversation open that says this. */
export async function talking(mine: Mine, read: TalkRead): Promise<View> {
  const view = await mine.open("view.html");
  await mine.change(view, "talks.list", { items: [card()], next: null });
  await press(view, "Plan the trip");
  await mine.change(view, "talks.get", read);
  return view;
}
