import { existsSync, readdirSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { printOf } from "../src/guide/picturePrint.ts";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..", "..");
export const PICTURES = join(root, "app", "src", "guide", "pictures");

const GUIDE = "app/src-tauri/resources/guide";
const REFERENCE = "crates/tisty-markdown/reference";
const HELP = "docs/help";

const PAGES: Record<string, string> = {
  "en-guide": `${GUIDE}/en/guide.md`,
  "es-guide": `${GUIDE}/es/guia.md`,
  "en-code": `${GUIDE}/en/code.md`,
  "es-code": `${GUIDE}/es/codigo.md`,
  "en-sample": `${GUIDE}/en/sample.md`,
  "es-sample": `${GUIDE}/es/muestra.md`,
  "en-reference": `${REFERENCE}/en.md`,
  "es-reference": `${REFERENCE}/es.md`,
  "en-tasks": `${HELP}/Tasks.md`,
  "es-tasks": `${HELP}/Tareas.md`,
};

export type Fence = { readonly name: string; readonly source: string };

const FOLDERS = [`${GUIDE}/en`, `${GUIDE}/es`, REFERENCE, HELP];
const OPENS = /^[ \t>]*(?:[-*+][ \t]+|\d+[.)][ \t]+)?(?:`{3,}|~{3,})[ \t]*(?:mermaid|mmd)\b/gm;

const FENCED = /^```(?:mermaid|mmd)[^\n]*\n([\s\S]*?)^```/gm;

/** Every diagram the guide, the help and the Markdown reference hold, named by its page and its place in it. */
export const guideFences = (): Fence[] =>
  Object.entries(PAGES).flatMap(([page, file]) =>
    Array.from(
      readFileSync(join(root, file), "utf8").replace(/\r/g, "").matchAll(FENCED),
      ([, source], at) => ({ name: `${page}-${at + 1}`, source }),
    ),
  );

/** How many diagrams any page of those folders opens, however it is fenced, so none is left with no picture. */
export const diagramsOpened = (): number =>
  FOLDERS.flatMap((folder) =>
    readdirSync(join(root, folder))
      .filter((one) => one.endsWith(".md"))
      .flatMap((one) => readFileSync(join(root, folder, one), "utf8").match(OPENS) ?? []),
  ).length;

const printIn = (name: string, look: string): string | undefined => {
  const at = join(PICTURES, `${name}.${look}.svg`);
  return existsSync(at) ? /^<svg data-print="(\w+)"/.exec(readFileSync(at, "utf8"))?.[1] : undefined;
};

/** The diagrams with a picture missing or drawn from other words, in either look, and the pictures of none. */
export const oldPictures = (fences = guideFences()): string[] => {
  const listed: Record<string, string> = JSON.parse(
    readFileSync(join(PICTURES, "prints.json"), "utf8"),
  );
  const now = new Map(fences.map(({ name, source }) => [name, printOf(source)]));
  return [...new Set([...now.keys(), ...Object.keys(listed)])].filter((name) =>
    [listed[name], printIn(name, "light"), printIn(name, "dark")].some(
      (print) => print === undefined || print !== now.get(name),
    ),
  );
};
