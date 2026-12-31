import type { MirrorCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place, say } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { bringFolder, placeHere, stop } from "./api/texts.ts";
import { textsOf } from "./core/texts.ts";
import { wordsIn } from "./words/index.ts";

let cards: readonly MirrorCard[] | null = null;

const words = () => wordsIn(document.documentElement.lang);
const button = (press: () => Promise<unknown>) =>
  made("button", { type: "button", onclick: () => void tried(press) });

const summary = made("p", { role: "status" });
const why = made("p", { className: "trouble", role: "alert" });
const choose = button(bringFolder);
choose.className = "main";
const here = button(async () => {
  const lost = textsOf(cards ?? [])?.lost;
  if (lost) await placeHere(lost);
});
const end = button(stop);

async function tried(work: () => Promise<unknown>) {
  why.replaceChildren();
  try {
    await work();
  } catch (error) {
    why.replaceChildren(saidOf(error) ?? words().failed);
  }
  draw();
}

function draw() {
  const texts = textsOf(cards ?? []);
  say(choose, words().choose);
  say(here, words().here);
  say(end, words().stop);
  if (cards === null) say(summary, words().loading);
  else if (texts === null) say(summary, words().none);
  else say(summary, texts.said ?? words().came(texts.count));
  place(document.body, [
    summary,
    why.hasChildNodes() ? why : null,
    cards !== null && texts === null ? choose : null,
    texts?.lost ? here : null,
    texts === null ? null : end,
  ]);
}

onAsked("look.changed", draw);
await hello;
draw();
await tried(() =>
  watch("mirror.list", {}, (value) => {
    if (value) cards = value.items;
    draw();
  }),
);
