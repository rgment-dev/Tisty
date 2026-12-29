import type { DocRead, VersionCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { type Draft, draftFor } from "../sdk/draft.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { choosePhoto } from "./api/files.ts";
import { buy, noteCooked } from "./api/recipes.ts";
import { goBackTo, keepVersion, versionsOf } from "./api/versions.ts";
import { fieldOf, ingredientsIn, parted } from "./core/recipe.ts";
import { recipeSheet } from "./ui/recipe.ts";
import { wordsIn } from "./words/index.ts";

let read: DocRead | null = null;
let versions: readonly VersionCard[] = [];
let text = "";
// What the document said when the person began to write.
let from: string | null = null;
let isUnsaved = false;
let isSaving = false;

const words = () => wordsIn(document.documentElement.lang);
const said = made("p", { role: "status" });
const why = made("p", { className: "trouble", role: "alert" });

const drawSheet = recipeSheet({
  addPhoto: () =>
    tried(async () => {
      const cite = await choosePhoto();
      if (cite !== null) write(`${text.trimEnd()}\n\n${cite}\n`);
    }),
  buy: () =>
    tried(async () => {
      const ingredients = ingredientsIn(text);
      await buy(ingredients);
      said.textContent = words().bought(ingredients.length);
    }),
  cook: () => tried(() => noteCooked(sheet.doc, sheet.today)),
  discard: () => tried(discard),
  goBack: (version) => tried(() => goBackTo(version.of)),
  keep: () => tried(() => keepVersion(sheet.doc).then(readVersions)),
  save: () => tried(saveAll),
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

function write(now: string) {
  // The browser may tell the same change more than once.
  if (now === text) return;
  if (!isUnsaved) from = read?.print ?? null;
  text = now;
  isUnsaved = true;
  draw();
  void tried(() => draft.hold(parted(read?.body.text ?? "").header + text, from));
}

async function saveAll() {
  isSaving = true;
  draw();
  try {
    const answer = (await draft.save())?.answer;
    if (answer === "waiting") said.textContent = words().waiting;
    letGo(answer === "done" ? text : null);
    await readVersions();
  } finally {
    isSaving = false;
  }
}

async function discard() {
  await draft.drop();
  letGo(null);
}

/** Nothing is left to save: it shows these words, or else what the document says. */
function letGo(now: string | null) {
  isUnsaved = false;
  text = now ?? parted(read?.body.text ?? "").words;
}

async function readVersions() {
  versions = await versionsOf(sheet.doc);
}

function draw() {
  const { header } = parted(read?.body.text ?? "");
  const recipe = {
    text,
    ingredients: ingredientsIn(text),
    cooked: fieldOf(header, "cooked"),
    versions,
    isUnsaved,
    isOpen: read !== null && sheet.writable && !read.body.cut && !isSaving,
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
});
if (sheet.writable)
  await tried(async () => {
    const left = await draft.left();
    if (left === null) return;
    text = parted(left).words;
    isUnsaved = true;
  });
