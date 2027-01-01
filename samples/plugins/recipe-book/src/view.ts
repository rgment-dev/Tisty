import type { DocCard } from "tisty-api";
import { hello, onAsked, saidOf } from "../sdk/bridge.ts";
import { made, place } from "../sdk/draw.ts";
import { watch } from "../sdk/live.ts";
import { chooseRecipe } from "./api/files.ts";
import { makeRecipe, openRecipe } from "./api/recipes.ts";
import { KIND, recipeOf } from "./core/recipe.ts";
import { recipeList } from "./ui/recipes.ts";
import { wordsIn } from "./words/index.ts";

let recipes: readonly DocCard[] | null = null;

const words = () => wordsIn(document.documentElement.lang);
const why = made("p", { className: "trouble", role: "alert" });

const add = async (title: string, said: string) =>
  openRecipe(await makeRecipe(words().folder, recipeOf(title, said)));

const drawList = recipeList({
  make: () => tried(() => add(words().fresh, words().blank)),
  bring: () =>
    tried(async () => {
      const file = await chooseRecipe();
      if (file) await add(file.title, file.words);
    }),
  open: openRecipe,
});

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
  place(document.body, [why.hasChildNodes() ? why : null, ...drawList(recipes, words())]);
}

onAsked("look.changed", draw);
await hello;
draw();
await tried(() =>
  watch("docs.list", {}, (value) => {
    if (value) recipes = value.items.filter(({ kind }) => kind === KIND);
    draw();
  }),
);
