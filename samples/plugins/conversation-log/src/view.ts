import type { MirrorCard, PlaceCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { bring, chooseFolder, openDoc, stop } from "./api/log.ts";
import { bringsFrom, lostOf } from "./core/log.ts";
import { logView } from "./ui/log.ts";
import { wordsIn } from "./words/index.ts";

let places: readonly PlaceCard[] = [];
let cards: readonly MirrorCard[] | null = null;
let mayRead = false;

const source = () => bringsFrom(places, cards ?? []);
const words = () => wordsIn(document.documentElement.lang);
const said = made("p", { role: "status" });
const why = made("p", { className: "trouble", role: "alert" });

const drawLog = logView({
  bring: () =>
    tried(async () => {
      const from = source();
      if (from === null) return;
      const answer = await bring(from.place);
      if (answer !== "declined") said.textContent = words()[answer];
    }),
  // One that is not on this computer is told where it is. Any other is chosen anew.
  chooseFolder: () =>
    tried(() => {
      const from = source();
      const away = from && from.state !== "ready" ? from.place : null;
      return chooseFolder(lostOf(cards ?? []) ?? away);
    }),
  open: openDoc,
  stop: () => tried(() => stop()),
});

async function tried(work: () => Promise<unknown>) {
  why.replaceChildren();
  said.replaceChildren();
  try {
    await work();
  } catch (error) {
    why.replaceChildren(saidOf(error) ?? words().failed);
  }
  draw();
}

function draw() {
  place(document.body, [
    why.hasChildNodes() ? why : null,
    said.hasChildNodes() ? said : null,
    ...drawLog({ source: source(), cards, mayRead }, words()),
  ]);
}

onAsked("look.changed", draw);
mayRead = (await hello).permissions.includes("docs.read");
draw();
await tried(() =>
  Promise.all([
    watch("places.list", {}, (value) => {
      if (value) places = value.items;
      draw();
    }),
    watch("mirror.list", {}, (value) => {
      if (value) cards = value.items;
      draw();
    }),
  ]),
);
