import type { DocEntries } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { draftFor } from "../sdk/draft.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { daysOfWeek, drawn, openLink } from "./api/notes.ts";
import { chooseSound } from "./api/sound.ts";
import { type Day, KIND, latestOf, withSound } from "./core/days.ts";
import { notesSheet } from "./ui/notes.ts";
import { wordsIn } from "./words/index.ts";

let text = "";
let days: readonly Day[] | null = null;
let html: ReadonlyMap<string, string> = new Map();
let print = "";
let week: number | null = null;
let isSaving = false;

const words = () => wordsIn(document.documentElement.lang);
const said = made("p", { role: "status" });
const why = made("p", { className: "trouble", role: "alert" });
// The entry of today may not be there yet: Tisty puts it under its day as it is saved.
const draft = draftFor({ kind: KIND });

const drawNotes = notesSheet({
  addSound: () =>
    tried(async () => {
      const cite = await chooseSound();
      if (cite !== null) write(withSound(text, cite));
    }),
  discard: () => tried(() => draft.drop().then(() => letGo())),
  openLink: (link) => openLink(sheet.doc, print, link),
  save: () => tried(save),
  write,
});

async function tried(work: () => Promise<unknown>) {
  why.replaceChildren();
  said.replaceChildren();
  try {
    await work();
  } catch (error) {
    tell(error);
  }
  draw();
}

function tell(error: unknown) {
  why.replaceChildren(saidOf(error) ?? words().failed);
}

function write(now: string) {
  if (now === text) return;
  text = now;
  draw();
  void tried(() => draft.hold(text));
}

async function save() {
  isSaving = true;
  draw();
  try {
    const answer = (await draft.save())?.answer;
    if (answer === "waiting") said.textContent = words().waiting;
    if (answer === "done") letGo();
  } finally {
    isSaving = false;
  }
}

function letGo() {
  text = "";
}

async function read(value: DocEntries) {
  const latest = latestOf(value.items);
  const now = await drawn(sheet.doc, value.print, latest);
  // Changed while it was drawn, Tisty tells it again.
  if (now === null) return;
  [days, html, print] = [latest, now, value.print];
  draw();
  week = await daysOfWeek(sheet.doc, sheet.today);
}

function draw() {
  const isOpen = sheet.writable && !isSaving;
  place(document.body, [
    why.hasChildNodes() ? why : null,
    said.hasChildNodes() ? said : null,
    ...drawNotes({ text, days, html, week, isOpen }, words()),
  ]);
}

const opened = (await hello).sheet;
if (!opened) throw new Error("this page is only for the voice notes");
let sheet = opened;
onAsked("look.changed", draw);
onAsked("sheet.changed", (now) => {
  sheet = now;
  draw();
});

draw();
// What the notes say now takes nothing away of what the person was told.
let reading: Promise<void> = Promise.resolve();
await tried(() =>
  Promise.all([
    watch("docs.listEntries", { id: sheet.doc }, (value) => {
      if (value)
        reading = reading
          .then(() => read(value))
          .catch(tell)
          .then(draw);
    }),
    draft.left().then((left) => {
      text = left ?? text;
      draw();
    }),
  ]),
);
