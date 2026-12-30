import type { TalkCard, TalkRead, TalksOpenArgs } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { isSaved, save } from "./api/saving.ts";
import { choose, close, fill, openTalk, stop } from "./api/talks.ts";
import { type Near, nearOf, talkAbout } from "./core/near.ts";
import { quoted } from "./core/quoted.ts";
import { talkView } from "./ui/talk.ts";
import { talksView } from "./ui/talks.ts";
import { wordsIn } from "./words/index.ts";

let near: Near | null = null;
let talks: readonly TalkCard[] | null = null;
let shown: string | null = null;
let read: TalkRead | null = null;
let saved: boolean | null = null;
let visit = 0;
let leave = () => {};

const words = () => wordsIn(document.documentElement.lang);
const why = made("p", { className: "trouble", role: "alert" });

/** Does it, and says why when it could not be done. */
async function tried(work: () => Promise<unknown>) {
  why.replaceChildren();
  try {
    await work();
  } catch (error) {
    why.replaceChildren(saidOf(error) ?? words().failed);
  }
  draw();
}

const onShown = (work: (talk: string) => Promise<unknown>) => () =>
  tried(async () => shown && work(shown));

const drawTalks = talksView({
  start: () => tried(() => begin({})),
  startAbout: (of) => tried(() => begin({ of })),
  open: ({ talk, state }) =>
    tried(() => (state === "closed" ? begin({ resume: { talk } }) : show(talk))),
});
const drawTalk = talkView({
  back,
  choose: (option, value) => onShown((talk) => choose(talk, option, value))(),
  close: onShown(close),
  quote: (text) => onShown((talk) => fill(talk, quoted(text)))(),
  save: onShown(async (talk) => {
    const isDone = (await save(talk)) === "done";
    if (isDone && shown === talk) saved = true;
  }),
  stop: onShown(stop),
});

function draw() {
  const title = talks?.find(({ talk }) => talk === shown)?.title ?? null;
  const parts =
    shown === null
      ? drawTalks(talks, near, words())
      : drawTalk({ talk: read, title, isSaved: saved }, words());
  place(document.body, [why.hasChildNodes() ? why : null, ...parts]);
}

async function begin(asked: TalksOpenArgs) {
  const talk = await openTalk(asked);
  if (talk !== null) await show(talk);
}

async function show(talk: string) {
  back();
  shown = talk;
  const mine = visit;
  draw();
  const drop = await watch("talks.get", { talk }, (value) => {
    if (visit !== mine) return;
    // One that can no longer be read stays as it was, closed.
    read = value ?? (read && { ...read, state: "closed" });
    draw();
  });
  if (visit !== mine) return drop();
  leave = drop;
  const isKept = await isSaved(talk);
  if (visit === mine) saved = isKept;
}

function back() {
  leave();
  visit += 1;
  leave = () => {};
  shown = null;
  read = null;
  saved = null;
  draw();
}

onAsked("look.changed", draw);
// Beside a document, the person may go to another. The conversation they are in stays.
onAsked("view.changed", (now) => {
  near = nearOf(now.near);
  draw();
});
near = nearOf((await hello).near);
draw();
await tried(() =>
  watch("talks.list", {}, (value) => {
    // Opened beside something with a conversation under way, it goes straight to it.
    const under = talks === null && near !== null && talkAbout(value?.items ?? [], near);
    if (value) talks = value.items;
    if (under && shown === null) void tried(() => show(under.talk));
    else draw();
  }),
);
