import type { MirrorCard, PlaceCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import {
  begin,
  choosePlace,
  decide,
  folderChosen,
  openSettings,
  pause,
  runNow,
  stop,
} from "./api/mirror.ts";
import { targetOf } from "./core/mirror.ts";
import { mirrorView } from "./ui/files.ts";
import { wordsIn } from "./words/index.ts";

let folder: string | null = null;
let target: PlaceCard | null = null;
let cards: readonly MirrorCard[] | null = null;

const words = () => wordsIn(document.documentElement.lang);
const said = made("p", { role: "status" });
const why = made("p", { className: "trouble", role: "alert" });

const drawMirror = mirrorView({
  begin: () =>
    tried(async () => {
      if (folder === null || target === null) return;
      const answer = await begin(folder, target.place);
      if (answer === "done") said.textContent = words().started;
      if (answer === "waiting") said.textContent = words().waiting;
    }),
  // One that is not on this computer is told where it goes. Any other is chosen anew.
  choosePlace: () =>
    tried(() => choosePlace(target && target.state !== "ready" ? target.place : null)),
  decide: (review) => tried(() => decide(review)),
  openSettings,
  pause: (isPaused) => tried(() => pause(isPaused)),
  run: () =>
    tried(async () => {
      said.textContent = (await runNow()) === "waiting" ? words().waiting : words().upToDate;
    }),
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
    ...drawMirror({ folder, target, cards }, words()),
  ]);
}

const readFolder = () =>
  tried(async () => {
    folder = await folderChosen();
  });

onAsked("look.changed", draw);
onAsked("settings.changed", () => void readFolder());
await hello;
draw();
await readFolder();
await tried(() =>
  Promise.all([
    watch("places.list", {}, (value) => {
      if (value) target = targetOf(value.items);
      draw();
    }),
    watch("mirror.list", {}, (value) => {
      if (value) cards = value.items;
      draw();
    }),
  ]),
);
