import type { VersionCard } from "tisty-api";
import { made, place, say } from "../../sdk/draw.ts";
import type { Words } from "../words/index.ts";

export interface Recipe {
  readonly text: string;
  readonly ingredients: readonly string[];
  readonly cooked: string | null;
  readonly versions: readonly VersionCard[];
  /** What somebody else wrote, while the person has to choose between that and theirs. */
  readonly theirs: string | null;
  readonly isUnsaved: boolean;
  readonly isBusy: boolean;
  /** Whether the person may write now. */
  readonly isOpen: boolean;
}

interface Actions {
  addPhoto(): void;
  buy(): void;
  cook(): void;
  discard(): void;
  goBack(version: VersionCard): void;
  insist(): void;
  keep(): void;
  save(): void;
  write(text: string): void;
}

/** Draws a recipe: its words, which the person changes, and at the side what it takes and what to do with it. */
export function recipeSheet(actions: Actions) {
  const button = (onclick: () => void) => made("button", { type: "button", onclick });
  const field = made("textarea", { oninput: () => actions.write(field.value) });
  const [save, discard, photo, cook, buy, keep, insist] = [
    button(actions.save),
    button(actions.discard),
    button(actions.addPhoto),
    button(actions.cook),
    button(actions.buy),
    button(actions.keep),
    button(actions.insist),
  ];
  save.className = "main";
  const buttons = made("div", { className: "actions" });
  const cooked = made("p");
  const takes = made("h2");
  const list = made("ul");
  const past = made("h2");
  const versions = made("ul", { className: "rows" });
  const side = made("aside", { className: "side" });
  const now = made("h2");
  const other = made("pre");
  const clash = made("section", { className: "clash" }, now, other, insist);
  const page = made("div", { className: "recipe" }, field, side);

  return (recipe: Recipe, words: Words): HTMLElement[] => {
    const { ingredients, isBusy, isOpen, isUnsaved, theirs } = recipe;
    field.ariaLabel = words.recipe;
    field.readOnly = !isOpen;
    for (const one of [photo, cook]) one.disabled = !isOpen;
    for (const one of [save, discard, buy, keep, insist]) one.disabled = isBusy;
    // Written only when it differs, or the cursor would go to the end.
    if (field.value !== recipe.text) field.value = recipe.text;
    say(save, words.save);
    say(discard, words.discard);
    say(photo, words.addPhoto);
    say(cook, words.cook);
    say(buy, words.buy);
    say(keep, words.keep);
    say(insist, words.insist);
    say(now, words.theirs);
    say(other, theirs ?? "");
    say(cooked, recipe.cooked === null ? "" : words.cooked(recipe.cooked));
    say(takes, words.ingredients);
    say(past, words.versions);
    list.replaceChildren(...ingredients.map((one) => made("li", {}, one)));
    versions.replaceChildren(
      ...recipe.versions.map((one) => {
        const back = button(() => actions.goBack(one));
        back.disabled = isBusy;
        say(back, words.goBack);
        return made("li", {}, one.name ?? words.time(one.at), back);
      }),
    );
    place(buttons, [isUnsaved ? save : null, isUnsaved ? discard : null, photo, cook, keep]);
    place(side, [
      theirs === null ? null : clash,
      recipe.cooked === null ? null : cooked,
      ...(ingredients.length > 0 ? [takes, list, buy] : []),
      ...(recipe.versions.length > 0 ? [past, versions] : []),
    ]);
    return [buttons, page];
  };
}
