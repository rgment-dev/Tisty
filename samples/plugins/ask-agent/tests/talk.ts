import type { TalkPiece, TalkRead } from "tisty-api";
import { eventually, type Mine } from "../sdk/simulated.mjs";

type View = Awaited<ReturnType<Mine["open"]>>;

export const TALK = "01K00000000000000000000001";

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

export const sent = (id: string, text: string): TalkPiece => ({
  kind: "sent",
  id,
  text,
  mine: false,
  things: 0,
});
export const said = (id: string, text: string): TalkPiece => ({ kind: "said", id, text });

const done = { answer: "done" } as const;

export const answers = {
  "talks.open": { ...done, talk: TALK },
  "talks.fill": done,
  "talks.get": reading([]),
  "talks.close": done,
  "texts.draw": ({ text }: { text: string }) => ({
    html: `<p>${text} <a data-link="4" role="link" tabindex="0">more</a></p>`,
  }),
  "texts.openLink": done,
  "docs.create": { id: "2026-01-01-tides.md", print: "p1" },
};

export const press = (view: View, name: string) =>
  view.getByRole("button", { name, exact: true }).click();

/** The view once this was asked, with the conversation open. */
export async function asking(mine: Mine, question = "Why are there tides?"): Promise<View> {
  const view = await mine.open("view.html");
  await view.getByRole("textbox").fill(question);
  await press(view, "Ask");
  await eventually(() => mine.asked("talks.fill").length === 1, "it is in the field");
  return view;
}
