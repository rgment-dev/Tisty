export const KIND = "recipe-book/recipe";

const HEADER = /^---\n[\s\S]*?\n---\n+/;

/** A document in two: the header, which is Tisty's, and the words, which are the person's. */
export function parted(text: string): { readonly header: string; readonly words: string } {
  const header = HEADER.exec(text)?.[0] ?? "";
  return { header, words: text.slice(header.length) };
}

/** What a field of the header says, or null. */
export const fieldOf = (header: string, name: string): string | null =>
  header
    .split("\n")
    .find((line) => line.startsWith(`${name}: `))
    ?.slice(name.length + 2)
    .trim() ?? null;

/** The words as a new recipe, with a title when they bring none. */
export function recipeOf(title: string, words: string): string {
  const said = parted(words).words.trim();
  const whole = said.startsWith("# ") ? said : `# ${title}\n\n${said}`;
  return `---\nkind: ${KIND}\n---\n\n${whole.trim()}\n`;
}

/** The items of its first list, whatever its heading is called. */
export function ingredientsIn(words: string): string[] {
  const lines = words.split("\n").map((line) => /^[-*] +(?:\[.\] +)?(.+)$/.exec(line.trim())?.[1]);
  const from = lines.findIndex((one) => one !== undefined);
  if (from < 0) return [];
  const rest = lines.slice(from);
  const end = rest.indexOf(undefined);
  return rest.slice(0, end < 0 ? undefined : end) as string[];
}
