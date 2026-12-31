import { readFileSync } from "node:fs";
import { join, relative, sep } from "node:path";
import { fileURLToPath } from "node:url";
import { filesOf, testFiles } from "./core-layers.mjs";
import { modulesFrom } from "./plugin-folders-rust.mjs";
import { amissBreaks, tell } from "./plugin-folders.mjs";

const MODULES = ["tasks", "documents", "links", "programs"];

// What each folder of the MCP may use. A module never uses another.
export const ARROWS = {
  door: ["turns", "workspace", ...MODULES, "kept"],
  turns: ["workspace", ...MODULES, "kept"],
  workspace: [...MODULES, "kept"],
  tasks: ["kept"],
  documents: ["kept"],
  links: ["kept"],
  programs: ["kept"],
  kept: [],
};

// These counts only go down: whoever takes a use away lowers it here.
const BREAKS_LEFT = {
  "turns -> door": 3,
  "workspace -> door": 6,
  "tasks -> door": 5,
  "tasks -> workspace": 13,
  "tasks -> documents": 9,
  "documents -> door": 5,
  "documents -> workspace": 10,
  "documents -> tasks": 12,
  "documents -> links": 4,
  "documents -> programs": 9,
  "links -> door": 2,
  "links -> workspace": 2,
  "links -> tasks": 1,
  "links -> documents": 1,
  "programs -> door": 3,
  "programs -> workspace": 3,
  "programs -> documents": 4,
  "kept -> door": 2,
  "kept -> tasks": 3,
  "kept -> documents": 5,
};

const src = fileURLToPath(new URL("../../crates/tisty-cli/src/", import.meta.url));

const FOLDER = "mcp/";

// `tasks.rs` beside `tasks/` is the root of that folder.
export const folderOf = (path) => {
  const folder = path.startsWith(FOLDER) && path.slice(FOLDER.length).match(/^[^/.]+(?=\/|\.rs$)/)?.[0];
  return folder && Object.hasOwn(ARROWS, folder) ? folder : null;
};

export const looseIn = (paths) => paths.filter((path) => path.startsWith(FOLDER) && folderOf(path) === null);

const QUIET =
  /\/\/[^\n]*|\/\*[\s\S]*?\*\/|\br(#*)"[\s\S]*?"\1|"(?:\\[\s\S]|[^"\\])*"|'(?:\\[^\n']+|\\'|[^'\\])'/g;

const codeIn = (written) => written.replace(QUIET, (one) => (one.startsWith("/") ? " " : '""'));

const entriesOf = (group) => {
  const entries = [""];
  let depth = 0;
  for (const one of group) {
    if (one === "{") depth += 1;
    if (one === "}") depth -= 1;
    if (one === "," && depth === 0) entries.push("");
    else entries[entries.length - 1] += one;
  }
  return entries.map((entry) => entry.trim()).filter(Boolean);
};

export const usesIn = (tree, above = []) => {
  const open = tree.indexOf("{");
  if (open >= 0) {
    const path = [...above, ...tree.slice(0, open).split("::").map((one) => one.trim()).filter(Boolean)];
    return entriesOf(tree.slice(open + 1, tree.lastIndexOf("}"))).flatMap((entry) => usesIn(entry, path));
  }
  const [said, renamed] = tree.trim().split(/\s+as\s+/);
  const path = [...above, ...said.split("::").map((one) => one.trim()).filter(Boolean)];
  if (path.length > 1 && path.at(-1) === "self") path.pop();
  return [{ path, name: renamed ?? path.at(-1) }];
};

const USE = /\buse\s+([^;]+);/g;
const DEFINED = /\b(?:fn|struct|enum|union|const|static|type|trait)\s+(?:mut\s+)?([A-Za-z_]\w*)/g;
const PATH = /(?<![\w:.$])[A-Za-z_]\w*(?:::[A-Za-z_]\w*)+/g;
const BARE = /(?<![\w:.$]|\bfn\s)(?:[A-Z]\w*|[a-z_]\w*(?=\())/g;

const read = (written) => {
  const code = codeIn(written);
  const uses = [...code.matchAll(USE)].flatMap(([, tree]) => usesIn(tree));
  const body = code.replace(USE, "");
  const globs = uses.filter(({ name }) => name === "*").map(({ path }) => path.slice(0, -1));
  return {
    named: new Map(uses.filter(({ name }) => name !== "*").map(({ path, name }) => [name, path])),
    globs,
    defined: new Set([...body.matchAll(DEFINED)].map(([, name]) => name)),
    paths: [
      ...uses.map(({ path, name }) => (name === "*" ? path.slice(0, -1) : path)),
      ...[...body.matchAll(PATH)].map(([path]) => path.split("::")),
      ...(globs.length > 0 ? [...body.matchAll(BARE)].map(([name]) => [name]) : []),
    ],
  };
};

const ROOT = "";
const under = (module, name) => (module === ROOT ? name : `${module}::${name}`);
const parentOf = (module) => module.split("::").slice(0, -1).join("::");

// Follows a path as the compiler does, through aliases and globs, to the module that has the thing it names.
export const resolver = (modules) => {
  const lookUp = (module, name, seen) => {
    const key = `${module} ${name}`;
    if (seen.has(key)) return null;
    const past = new Set(seen).add(key);
    if (modules.has(under(module, name))) return { module: under(module, name) };
    const { named, globs, defined } = modules.get(module);
    if (named.has(name)) return follow(module, named.get(name), past) ?? { module, item: name };
    if (defined.has(name)) return { module, item: name };
    for (const glob of globs) {
      const from = follow(module, glob, past);
      const found = from && from.item === undefined && lookUp(from.module, name, past);
      if (found) return found;
    }
    return null;
  };

  const follow = (own, path, seen = new Set()) => {
    let module = own;
    let at = 0;
    if (path[0] === "crate") {
      if (path[1] !== "mcp") return null;
      module = ROOT;
      at = 2;
    } else {
      if (path[0] === "self") at = 1;
      for (; path[at] === "super"; at++) {
        if (module === ROOT) return null;
        module = parentOf(module);
      }
    }
    for (; at < path.length; at++) {
      const found = lookUp(module, path[at], seen);
      if (!found) return at === 0 ? null : { module, item: path[at] };
      if (found.item !== undefined) return found;
      module = found.module;
    }
    return { module };
  };

  return follow;
};

// A name counts once for each folder that uses it, so splitting a file never moves the count.
export const breaksIn = (root) => {
  const tests = testFiles(filesOf(root));
  const files = new Map([...modulesFrom(join(root, "mcp.rs"))].filter(([, at]) => !tests.has(at)));
  const modules = new Map([...files].map(([module, at]) => [module, read(readFileSync(at, "utf8"))]));
  const named = (module) => relative(root, files.get(module)).split(sep).join("/");
  const follow = resolver(modules);
  const breaks = {};
  for (const [module, { paths }] of modules) {
    const from = folderOf(named(module));
    for (const path of from ? paths : []) {
      const found = follow(module, path);
      const to = found?.item !== undefined && folderOf(named(found.module));
      if (!to || to === from || ARROWS[from].includes(to)) continue;
      const users = ((breaks[`${from} -> ${to}`] ??= {})[`${found.item} of ${named(found.module)}`] ??= new Set());
      users.add(named(module));
    }
  }
  const says = (uses) => Object.entries(uses).map(([what, users]) => `${what}, in ${[...users].sort().join(" and ")}`);
  return Object.fromEntries(Object.entries(breaks).map(([pair, uses]) => [pair, says(uses).sort()]));
};

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const loose = looseIn(filesOf(src).map((at) => relative(src, at).split(sep).join("/")));
  const breaks = breaksIn(src);
  const left = Object.values(breaks).reduce((sum, says) => sum + says.length, 0);
  const folders = Object.keys(ARROWS).join("/, ");
  tell(
    [
      ...loose.map((path) => ({ says: `${path} is outside the folders of the MCP: ${folders}/`, fails: true })),
      ...amissBreaks(breaks, BREAKS_LEFT),
    ],
    `every file of the MCP is in one of its folders, and ${left} names are used against the arrows`,
  );
}
