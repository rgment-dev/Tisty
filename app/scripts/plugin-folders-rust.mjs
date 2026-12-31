import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { declaredAt, filesOf, testFiles } from "./core-layers.mjs";
import { amissBreaks, amissCount, breaksIn, placeOf, tell } from "./plugin-folders.mjs";

// These counts only go down: whoever moves a file into its folder lowers them here.
const LOOSE_FILES = 309;
const ASK_PERMISSION_OUTSIDE_DOOR = 92;
const BREAKS_LEFT = {};

const src = fileURLToPath(new URL("../src-tauri/src/", import.meta.url));

const everyFile = (root) =>
  readdirSync(root, { recursive: true, withFileTypes: true })
    .filter((entry) => entry.isFile() && /\.(?:rs|js)$/.test(entry.name))
    .map((entry) => relative(root, join(entry.parentPath, entry.name)).split(sep).join("/"));

const LOOSE = /^(plugin_|answers\/plugins)/;

export const looseIn = (paths) => paths.filter((path) => LOOSE.test(path) || strayIn(path, paths));

const strayIn = (path, paths) =>
  path.startsWith("plugins/") && path !== "plugins/mod.rs" && placed(path, paths) === null;

// `door.rs` beside `door/` is the root of that folder, as `door/mod.rs` would be.
export const placed = (path, paths) => {
  if (!path.startsWith("plugins/")) return null;
  const own = path.replace(/\.rs$/, "/");
  const root = paths.some((one) => one.startsWith(own));
  const inside = (root ? `${own}mod.rs` : path).slice("plugins/".length);
  return inside === "calls/mod.rs" ? { folder: "calls" } : placeOf(inside);
};

const withoutComments = (code) => code.replace(/\/\/[^\n]*/g, "");

const GRANTS = "holds|holds_linked|holds_root|holds_whole|reaches|reaches_root|unlocks";
const HELPERS =
  "admitted|allowed_now|asked_apart|doc_judged|doc_reached|doc_within|doc_writable|next_allowed|task_reached|task_within";
const NAMED = new RegExp(`\\bbridge::(?:\\{[^}]*\\b(?:${GRANTS})\\b|(?:${GRANTS})\\b)`);
const CALLED = new RegExp(`(?<![\\w.:])(${GRANTS})\\s*\\(`, "g");
const HELPED = new RegExp(`(?<![\\w.])(${HELPERS})\\b`, "g");
const LACKED = /\blacks::(?:gives|person|person_of)\b/;
const READ = /\.granted\s*\.iter\(\)\s*\.(?:all|any|filter|find)\(/;

export const asksPermission = (written) => {
  const code = withoutComments(written);
  const itsOwn = (name) => new RegExp(`\\b(?:fn|let) ${name}\\b`).test(code);
  return (
    [NAMED, LACKED, READ].some((one) => one.test(code)) ||
    [CALLED, HELPED].some((one) => [...code.matchAll(one)].some(([, name]) => !itsOwn(name)))
  );
};

const NAME = /\s*([A-Za-z0-9_]+|\*)/y;
const DEEPER = /\s*::\s*/y;
const OPENS = /\s*\{/y;
const PAST_ENTRY = /[^,{}]*,?\s*/y;

const taken = (pattern, code, at) => {
  pattern.lastIndex = at;
  return pattern.exec(code);
};

const pathsAt = (code, start, above) => {
  let at = start;
  let path = above;
  for (;;) {
    const open = taken(OPENS, code, at);
    if (open) return groupAt(code, at + open[0].length, path);
    const name = taken(NAME, code, at);
    if (!name) return { paths: [path], at };
    path = [...path, name[1]];
    at += name[0].length;
    const deeper = taken(DEEPER, code, at);
    if (!deeper) return { paths: [path], at };
    at += deeper[0].length;
  }
};

const groupAt = (code, start, above) => {
  const paths = [];
  let at = start;
  while (at < code.length && !/^\s*\}/.test(code.slice(at, at + 200))) {
    const entry = pathsAt(code, at, above);
    paths.push(...entry.paths);
    at = entry.at + taken(PAST_ENTRY, code, entry.at)[0].length;
    if (entry.at === at && !/^\s*\}/.test(code.slice(at, at + 200))) break;
  }
  return { paths, at: code.indexOf("}", at) + 1 };
};

export const pathsIn = (written) => {
  const code = withoutComments(written);
  return [...code.matchAll(/(?<![\w:])(?:crate|super|self|plugins)\s*::/g)].flatMap(
    (one) => pathsAt(code, one.index, []).paths,
  );
};

// The one thing of the door a family names: from `plugins/mod.rs`, where no arrow is drawn.
const HANDED_OUT = "door::pass::Pass";

export const handedOutIn = (written) => {
  const code = withoutComments(written);
  return [...code.matchAll(/\buse\s+(?=[\w:{*])/g)]
    .flatMap((one) => pathsAt(code, one.index + one[0].length, []).paths)
    .map((path) => fromCrate(["self", "crate", "super"].includes(path[0]) ? path : ["self", ...path], ["plugins"]))
    .map((path) => (path[0] === "plugins" ? path.slice(1) : path).join("::"))
    .filter((path) => path !== HANDED_OUT);
};

export const fromCrate = (path, own) => {
  if (path[0] === "plugins") return path;
  let base = path[0] === "crate" ? [] : own;
  let at = path[0] === "super" ? 0 : 1;
  for (; path[at] === "super"; at++) base = base.slice(0, -1);
  return [...base, ...path.slice(at)];
};

const MODULE = /((?:#\[[^\]]*\]\s*)*)(?:pub(?:\([^)]*\))?\s+)?\bmod\s+([a-z0-9_]+)\s*;/g;

export const modulesFrom = (lib) => {
  const files = new Map();
  const walk = (at, own) => {
    if (files.has(own.join("::"))) return;
    files.set(own.join("::"), at);
    for (const [, attributes, name] of withoutComments(readFileSync(at, "utf8")).matchAll(MODULE)) {
      const child = declaredAt(at, attributes, name);
      if (existsSync(child)) walk(child, [...own, name]);
    }
  };
  walk(lib, []);
  return files;
};

const fileOf = (modules, path) => {
  for (let long = path.length; long > 0; long--) {
    const at = modules.get(path.slice(0, long).join("::"));
    if (at) return at;
  }
  return null;
};

export const edgesIn = (root) => {
  const files = filesOf(root);
  const tests = testFiles(files);
  const named = (at) => relative(root, at).split(sep).join("/");
  const paths = files.map(named);
  const modules = modulesFrom(join(root, "lib.rs"));
  return [...modules].flatMap(([own, at]) => {
    const from = placed(named(at), paths);
    if (!from || tests.has(at)) return [];
    const module = own.split("::");
    const children = [...modules.keys()]
      .map((one) => one.split("::"))
      .filter((one) => one.slice(0, -1).join("::") === own);
    const reached = [...pathsIn(readFileSync(at, "utf8")).map((path) => fromCrate(path, module)), ...children];
    return reached.flatMap((path) => {
      const target = fileOf(modules, path);
      const to = target && !tests.has(target) && placed(named(target), paths);
      return to ? [{ from, to, says: `${named(at)} names ${named(target)}` }] : [];
    });
  });
};

export const askingOutsideDoor = (root) => {
  const files = filesOf(root);
  const tests = testFiles(files);
  const named = (at) => relative(root, at).split(sep).join("/");
  const paths = files.map(named);
  return files
    .filter((at) => !tests.has(at) && placed(named(at), paths)?.folder !== "door")
    .filter((at) => asksPermission(readFileSync(at, "utf8")))
    .map(named);
};

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const loose = looseIn(everyFile(src)).length;
  const asking = askingOutsideDoor(src).length;
  tell(
    [
      ...amissCount(loose, LOOSE_FILES, "Rust files of the plugin API are outside its five folders", "LOOSE_FILES"),
      ...amissCount(
        asking,
        ASK_PERMISSION_OUTSIDE_DOOR,
        "Rust files outside plugins/door/ ask whether a plugin may",
        "ASK_PERMISSION_OUTSIDE_DOOR",
      ),
      ...amissBreaks(breaksIn(edgesIn(src)), BREAKS_LEFT),
      ...handedOutIn(readFileSync(join(src, "plugins/mod.rs"), "utf8")).map((path) => ({
        says: `plugins/mod.rs hands out ${path}, and only ${HANDED_OUT} may be`,
        fails: true,
      })),
    ],
    `${loose} Rust files of the plugin API are left outside its folders, and ${asking} ask for a permission outside its door`,
  );
}
