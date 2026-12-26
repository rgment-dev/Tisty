import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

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

const FENCED = /^```(?:mermaid|mmd)[^\n]*\n([\s\S]*?)^```/gm;

/** Every diagram the guide, the help and the Markdown reference hold, named by its page and its place in it. */
export const guideFences = (): Fence[] =>
  Object.entries(PAGES).flatMap(([page, file]) =>
    Array.from(
      readFileSync(join(root, file), "utf8").replace(/\r/g, "").matchAll(FENCED),
      ([, source], at) => ({ name: `${page}-${at + 1}`, source }),
    ),
  );
