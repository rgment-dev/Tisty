export const KIND = "recipe-book/recipe";

const HEADER = /^---\n[\s\S]*?\n---\n+/;

/** A document in two: the header, which is Tisty's, and the words, which are the person's. */
export function parted(text: string): { readonly header: string; readonly words: string } {
  const header = HEADER.exec(text)?.[0] ?? "";
  return { header, words: text.slice(header.length) };
}

/** The words as a new recipe, with a title when they bring none. */
export function recipeOf(title: string, words: string): string {
  const said = parted(words).words.trim();
  const whole = said.startsWith("# ") ? said : `# ${title}\n\n${said}`;
  return `---\nkind: ${KIND}\n---\n\n${whole.trim()}\n`;
}

/** The items of its first list, whatever its heading is called. A blank line between two does not end it. */
export function ingredientsIn(words: string): string[] {
  const items: string[] = [];
  for (const line of words.split("\n")) {
    const item = /^\s*[-*] +(?:\[.\] +)?(.+)$/.exec(line)?.[1]?.trim();
    const last = items.at(-1);
    if (item) items.push(item);
    else if (last === undefined || /^\s*[-*]?\s*$/.test(line)) continue;
    else if (/^\s/.test(line)) items[items.length - 1] = `${last} ${line.trim()}`;
    else break;
  }
  return items;
}
