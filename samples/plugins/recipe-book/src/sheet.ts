import type { DocRead, VersionCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { type Draft, draftFor, saveDraft } from "../sdk/draft.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { choosePhoto } from "./api/files.ts";
import { buy, noteCooked } from "./api/recipes.ts";
import { goBackTo, keepVersion, versionsOf } from "./api/versions.ts";
import { ingredientsIn, parted } from "./core/recipe.ts";
import { recipeSheet } from "./ui/recipe.ts";
import { wordsIn } from "./words/index.ts";

let read: DocRead | null = null;
let versions: readonly VersionCard[] = [];
let text = "";
// What the document said when the person began to write.
let from: string | null = null;
let isUnsaved = false;
// What the person wrote does not fit with what somebody else did.
let isClashing = false;
let isBusy = false;

const words = () => wordsIn(document.documentElement.lang);
const said = made("p", { role: "status" });
const why = made("p", { className: "trouble", role: "alert" });

const drawSheet = recipeSheet({
  addPhoto: () =>
    alone(async () => {
      const cite = await choosePhoto();
      if (cite !== null) write(`${text.trimEnd()}\n\n${cite}\n`);
    }),
  buy: () =>
    alone(async () => {
      await buy(words().toBuy(read?.title ?? words().untitled), ingredientsIn(text));
      said.textContent = words().bought;
    }),
  cook: () => alone(() => noteCooked(sheet.doc, sheet.today)),
  discard: () => alone(discard),
  goBack: (version) => alone(() => goBackTo(version.of)),
  insist: () => alone(insist),
  keep: () => alone(keep),
  save: () => alone(saveAll),
  write,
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

/** Nothing else is done meanwhile: pressed twice, it is done once. */
function alone(work: () => Promise<unknown>) {
  isBusy = true;
  draw();
  return tried(() =>
    work().finally(() => {
      isBusy = false;
    }),
  );
}

function write(now: string) {
  // The browser may tell the same change more than once.
  if (now === text) return;
  if (!isUnsaved) from = read?.print ?? null;
  text = now;
  isUnsaved = true;
  draw();
  void tried(hold);
}

const hold = () => draft.hold(parted(read?.body.text ?? "").header + text, from);

async function saveAll() {
  const answer = (await saveDraft(draft))?.answer;
  isClashing = answer === "waiting";
  if (isClashing) said.textContent = words().clash;
  if (answer === "done") letGo(text);
  await readVersions();
}

/** Saves what the person wrote in place of what somebody else did, which they have just seen. */
async function insist() {
  from = read?.print ?? null;
  await draft.drop();
  await hold();
  await saveAll();
}

/** Keeps what is on the page, so what is not saved yet is saved first. */
async function keep() {
  if (isUnsaved) await saveAll();
  if (isUnsaved) return;
  await keepVersion(sheet.doc);
  await readVersions();
}

async function discard() {
  await draft.drop();
  letGo(null);
}

/** Nothing is left to save: it shows these words, or else what the document says. */
function letGo(now: string | null) {
  isUnsaved = false;
  isClashing = false;
  text = now ?? parted(read?.body.text ?? "").words;
}

async function readVersions() {
  versions = await versionsOf(sheet.doc);
}

function draw() {
  const cooked = read?.fields?.cooked;
  const recipe = {
    text,
    ingredients: ingredientsIn(text),
    cooked: typeof cooked === "string" ? cooked : null,
    versions,
    theirs: isClashing ? parted(read?.body.text ?? "").words : null,
    isUnsaved,
    isBusy,
    isOpen: read !== null && sheet.writable && !read.body.cut && !isBusy,
  };
  place(document.body, [
    why.hasChildNodes() ? why : null,
    said.hasChildNodes() ? said : null,
    ...drawSheet(recipe, words()),
  ]);
}

const opened = (await hello).sheet;
if (!opened) throw new Error("this page is only for a recipe");
let sheet = opened;
const draft: Draft = draftFor({ of: { doc: sheet.doc } });
onAsked("look.changed", draw);
onAsked("sheet.changed", (now) => {
  sheet = now;
  draw();
});

draw();
await tried(async () => {
  await watch("docs.get", { id: sheet.doc }, (value) => {
    if (value) read = value;
    if (!isUnsaved) letGo(null);
    draw();
  });
  await readVersions();
  const left = sheet.writable ? await draft.left() : null;
  if (left === null) return;
  text = parted(left).words;
  isUnsaved = true;
});
