import type { DocCard } from "tisty-api";
import { each, made, place, say } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";

interface Actions {
  bring(): void;
  make(): void;
  open(id: string): void;
}

/** Draws the list of recipes and the two ways to add one. */
export function recipeList({ bring, make, open }: Actions) {
  const fresh = made("button", { type: "button", className: "main", onclick: make });
  const file = made("button", { type: "button", onclick: bring });
  const buttons = made("p", {}, fresh, " ", file);
  const summary = made("p");
  const rows = made("ul", { className: "rows" });
  const drawRows = each(
    ({ id }: DocCard) => id,
    ({ id }) => {
      const title = made("button", { type: "button", className: "plain", onclick: () => open(id) });
      const one = made("li", {}, title);
      return (recipe: DocCard, words: Words) => {
        say(title, recipe.title ?? words.untitled);
        return one;
      };
    },
  );
  return (recipes: readonly DocCard[] | null, words: Words): HTMLElement[] => {
    say(fresh, words.make);
    say(file, words.bring);
    say(summary, recipes === null ? words.loading : words.none);
    place(rows, drawRows(recipes ?? [], words));
    return [buttons, recipes?.length ? rows : summary];
  };
}
