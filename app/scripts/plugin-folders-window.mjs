import { readdirSync, readFileSync } from "node:fs";
import { join, posix, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { amissBreaks, amissCount, breaksIn, placeOf, tell } from "./plugin-folders.mjs";

// These counts only go down: whoever moves a file into its folder lowers them here.
const LOOSE_FILES = 0;
const ASK_THE_PERSON_OUTSIDE_ASKING = 11;
const BREAKS_LEFT = {};

// Each of these puts together pieces of several folders, so no folder could hold it without breaking an arrow.
const STAY_OUTSIDE = ["plugins/PluginCard.tsx", "plugins/PluginHost.tsx", "plugins/entriesDrawn.ts"];

const src = fileURLToPath(new URL("../src/", import.meta.url));

const isTest = (path) => /^tests\//.test(path) || /\.test\.tsx?$/.test(path);

const placed = (path) => (path.startsWith("plugins/") ? placeOf(path.slice("plugins/".length)) : null);

export const looseIn = (paths) =>
  paths.filter((path) => path.startsWith("plugins/") && placed(path) === null && !STAY_OUTSIDE.includes(path));

export const goneFrom = (paths) => STAY_OUTSIDE.filter((path) => !paths.includes(path));

const withoutComments = (code) => code.replace(/^\s*\/\*[\s\S]*?\*\/|(?<!:)\/\/[^\n]*/gm, "");

export const asksThePerson = (code) => /\baskPerson\b/.test(withoutComments(code));

export const askingOutside = (files) =>
  Object.keys(files).filter(
    (path) => !isTest(path) && placed(path)?.folder !== "asking" && asksThePerson(files[path]),
  );

const FROM = /\b(?:from|import)\s*\(?\s*["'](\.[^"']*)["']/g;

export const edgesIn = (files) =>
  Object.entries(files).flatMap(([path, code]) => {
    const from = placed(path);
    if (!from || isTest(path)) return [];
    return [...withoutComments(code).matchAll(FROM)].flatMap(([, said]) => {
      const target = posix.join(posix.dirname(path), said);
      const to = placed(target) ?? placed(`${target}/index.ts`);
      return to ? [{ from, to, says: `${path} imports ${target}` }] : [];
    });
  });

const filesOf = (root) =>
  Object.fromEntries(
    readdirSync(root, { recursive: true, withFileTypes: true })
      .filter((entry) => entry.isFile() && /\.tsx?$/.test(entry.name))
      .map((entry) => join(entry.parentPath, entry.name))
      .map((at) => [relative(root, at).split(sep).join("/"), readFileSync(at, "utf8")]),
  );

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const files = filesOf(src);
  const paths = Object.keys(files);
  const loose = looseIn(paths).length;
  const asking = askingOutside(files).length;
  tell(
    [
      ...goneFrom(paths).map((path) => ({ says: `${path} is not there: take it off STAY_OUTSIDE`, fails: true })),
      ...amissCount(loose, LOOSE_FILES, "window files of the plugin API are outside its five folders", "LOOSE_FILES"),
      ...amissCount(
        asking,
        ASK_THE_PERSON_OUTSIDE_ASKING,
        "window files outside plugins/asking/ ask the person",
        "ASK_THE_PERSON_OUTSIDE_ASKING",
      ),
      ...amissBreaks(breaksIn(edgesIn(files)), BREAKS_LEFT),
    ],
    `${loose} window files of the plugin API are left outside its folders, and ${asking} ask the person outside asking/`,
  );
}
