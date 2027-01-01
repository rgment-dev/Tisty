import type { MirrorCard, PlaceCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { goBack, versionsOf } from "./api/history.ts";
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
import { beginsIn, lostOf } from "./core/mirror.ts";
import { mirrorView } from "./ui/files.ts";
import type { Past } from "./ui/versions.ts";
import { wordsIn } from "./words/index.ts";

let folder: string | null = null;
let places: readonly PlaceCard[] = [];
let cards: readonly MirrorCard[] | null = null;
let mayRead = false;
let past: Past = { doc: null, versions: [], mayRead: false, mayGoBack: false };

const target = () => beginsIn(places, cards ?? []);
const words = () => wordsIn(document.documentElement.lang);
const said = made("p", { role: "status" });
const why = made("p", { className: "trouble", role: "alert" });

const drawMirror = mirrorView({
  begin: () =>
    tried(async () => {
      const to = target();
      if (folder === null || to === null) return;
      const answer = await begin(folder, to.place);
      if (answer === "done") said.textContent = words().started;
      if (answer === "waiting") said.textContent = words().waiting;
    }),
  // One that is not on this computer is told where it goes. Any other is chosen anew.
  choosePlace: () =>
    tried(() => {
      const to = target();
      const away = to && to.state !== "ready" ? to.place : null;
      return choosePlace(lostOf(cards ?? []) ?? away);
    }),
  decide: (review) => tried(() => decide(review)),
  goBack: (version) =>
    tried(async () => {
      const answer = await goBack(version);
      if (answer === "waiting") said.textContent = words().waiting;
      if (answer === "done") await showVersions(past.doc);
    }),
  openSettings,
  pause: (isPaused) => tried(() => pause(isPaused)),
  run: () =>
    tried(async () => {
      const answer = await runNow();
      if (answer === "done") said.textContent = words().upToDate;
      if (answer === "waiting") said.textContent = words().waiting;
    }),
  show: (doc) => tried(() => showVersions(doc)),
  stop: () => tried(() => stop()),
});

async function showVersions(doc: string | null) {
  const versions = doc === null ? [] : await versionsOf(doc);
  past = { ...past, doc, versions };
}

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
    ...drawMirror({ folder, target: target(), cards, mayRead }, past, words()),
  ]);
}

async function readFolder() {
  folder = await folderChosen();
  draw();
}

onAsked("look.changed", draw);
onAsked("settings.changed", () => void tried(readFolder));
const { permissions } = await hello;
mayRead = permissions.includes("docs.read");
past = {
  ...past,
  mayRead: permissions.includes("history.read"),
  mayGoBack: permissions.includes("history.restore"),
};
draw();
await tried(() =>
  Promise.all([
    readFolder(),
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
