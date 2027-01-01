import type { Outcome } from "tisty-api";
import { call, Refused, unminded } from "../../sdk/bridge.ts";

/** The folder of the recipes, made if it is not there. Without leave to make one, they go loose. */
async function folderOf(name: string): Promise<string | null> {
  try {
    const { things } = await call("docs.createFolder", { name, icon: "book" });
    const [made] = things;
    return made && "folder" in made && made.folder !== undefined ? made.folder : null;
  } catch (error) {
    if (error instanceof Refused && error.why === "denied") return null;
    throw error;
  }
}

/** Makes a recipe and gives back its id. */
export async function makeRecipe(folderName: string, text: string): Promise<string> {
  const folder = await folderOf(folderName);
  return (await call("docs.create", folder === null ? { text } : { text, folder })).id;
}

export const openRecipe = (id: string): void => unminded(call("ui.open", { kind: "doc", id }));

export const noteCooked = async (id: string, day: string): Promise<Outcome> =>
  (await call("docs.setFields", { items: [{ id, fields: { cooked: day } }] })).answer;

/** Adds one task, with a step for each ingredient: a single call, so it is never left halfway. */
export async function buy(title: string, ingredients: readonly string[]): Promise<void> {
  await call("tasks.create", { title, steps: [...ingredients] });
}
