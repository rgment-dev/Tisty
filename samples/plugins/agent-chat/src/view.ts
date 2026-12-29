import type { TalkCard, TalkRead } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { isSaved, save } from "./api/saving.ts";
import { choose, close, fill, handOff, openTalk, stop } from "./api/talks.ts";
import { quoted } from "./core/quoted.ts";
import { talkView } from "./ui/talk.ts";
import { talksView } from "./ui/talks.ts";
import { wordsIn } from "./words/index.ts";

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
  start: () => tried(() => begin()),
  open: ({ talk, state }) => tried(() => (state === "closed" ? begin(talk) : show(talk))),
});
const drawTalk = talkView({
  back,
  choose: (option, value) => onShown((talk) => choose(talk, option, value))(),
  close: onShown(close),
  handOff: onShown(handOff),
  quote: (text) => onShown((talk) => fill(talk, quoted(text)))(),
  save: onShown(async (talk) => {
    const isDone = (await save(talk)) === "done";
    if (isDone && shown === talk) saved = true;
  }),
  stop: onShown(stop),
});

function draw() {
  const parts =
    shown === null ? drawTalks(talks, words()) : drawTalk({ talk: read, isSaved: saved }, words());
  place(document.body, [why.hasChildNodes() ? why : null, ...parts]);
}

async function begin(resume?: string) {
  const talk = await openTalk(resume);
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
await hello;
draw();
await tried(() =>
  watch("talks.list", {}, (value) => {
    if (value) talks = value.items;
    draw();
  }),
);
