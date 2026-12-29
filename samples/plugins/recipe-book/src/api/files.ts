import type { PlaceCard } from "tisty-api";
import { call } from "../../sdk/bridge.ts";

/** The file the person chooses, for this time alone, or null. */
async function chosen(endings: readonly string[]): Promise<PlaceCard | null> {
  const asked = { kind: "files", uses: ["read"], once: true, endings } as const;
  return (await call("places.ask", asked)).items[0] ?? null;
}

/** What the file the person chooses says, as Markdown whatever its format, or null when they choose none. */
export async function chooseRecipe(): Promise<{ title: string; words: string } | null> {
  const file = await chosen(["docx", "html", "htm", "md", "txt"]);
  if (file === null) return null;
  const asked = { of: { place: file.place }, form: "markdown" } as const;
  let words = "";
  let after: string | null = null;
  do {
    const { content, next }: Awaited<ReturnType<typeof read>> = await read(after);
    if (content.form === "markdown") words += content.text;
    after = next;
  } while (after !== null);
  return { title: file.title.replace(/\.\w+$/, ""), words };

  function read(from: string | null) {
    return call("files.read", from === null ? asked : { ...asked, after: from });
  }
}

/** Keeps in Tisty the photo the person chooses, and gives the Markdown that shows it. Null when they choose none. */
export async function choosePhoto(): Promise<string | null> {
  const file = await chosen(["png", "jpg", "jpeg", "webp"]);
  if (file === null) return null;
  return (await call("files.add", { name: file.title, from: { place: file.place } })).cite;
}
