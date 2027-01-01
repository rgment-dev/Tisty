import { spawnSync } from "node:child_process";
import { existsSync, mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { KIT as LIST, leadTo, printsOf } from "../npm/create-plugin/template/sdk/kit.mjs";
import { doingOf, doorsOf, gainedOf, indexOf, numbersOf, pageOf, sourcesOf, typesOf, waitsOf } from "./plugin-contract.mjs";
import { straysIn } from "./plugin-contract-standard.mjs";
import { compared } from "./plugin-contract-version.mjs";
import { wordsIn } from "./plugin-words.mjs";

const ROOT = fileURLToPath(new URL("..", import.meta.url));
const API = join(ROOT, "packages", "tisty-api");
const KIT = join(ROOT, "npm/create-plugin/template", "sdk");
const IMPORT = /^import type [^;]*? from "\.\/[A-Za-z]+";\n/gm;

/** The types of the API as one file, so a plugin's author needs no package of Tisty's. */
export function typesIn(files, license) {
  const code = Object.keys(files)
    .filter((name) => name !== "index.ts")
    .sort()
    .map((name) => files[name].replaceAll("\r\n", "\n").replace(IMPORT, "").trim());
  const taken = code.find((one) => /^\s*(?:import\s|export\s+(?:type\s+)?(?:\*|\{[^}]*\})[^;]*?\sfrom\s)/m.test(one));
  if (taken) throw new Error(`the API takes something of its own that this does not carry:\n${taken.slice(0, 200)}`);
  return `// What a plugin may know of Tisty, types alone. Written by scripts/plugin-kit.mjs from packages/tisty-api: do not edit.
// SPDX-License-Identifier: ${license}
// An answer may bring more in a later version of the same major number, another field or another word: leave what you do not know.

${code.join("\n\n")}
`;
}

const ABOUT = `# tisty-api-types

What a Tisty plugin may call, and what Tisty answers: types alone, with nothing to run.

- \`index.d.ts\`: the types.
- \`openrpc.json\`: the contract they come from, in OpenRPC.

An answer may bring more in a later version of the same major number: another field, or
another value in a list of words. Read what you know and leave the rest.

\`\`\`ts
import type { PluginManifest, TistyMethods } from "tisty-api-types";
\`\`\`

A plugin made from [Tisty's template](https://github.com/rgment-dev/Tisty/tree/main/npm/create-plugin/template)
already carries these types, and needs no package.
`;

/** The package of the types as it would be published, file by file. */
export function packageOf(types, contract, license) {
  const manifest = {
    name: "tisty-api-types",
    version: JSON.parse(contract).info.version,
    description: "The types of what a Tisty plugin may call, with nothing to run.",
    license,
    homepage: "https://github.com/rgment-dev/Tisty/tree/main/npm/create-plugin/template",
    repository: { type: "git", url: "git+https://github.com/rgment-dev/Tisty.git", directory: "packages/tisty-api" },
    types: "./index.d.ts",
    exports: { ".": { types: "./index.d.ts" }, "./openrpc.json": "./openrpc.json" },
    files: ["index.d.ts", "openrpc.json"],
  };
  return {
    "README.md": ABOUT,
    "index.d.ts": types,
    "openrpc.json": contract,
    "package.json": `${JSON.stringify(manifest, null, 2)}\n`,
  };
}

// The window knows the calls to talk even while they are held back; whoever writes a plugin is told of them once they are not.
const TALKS = "plugin_talks";

function told(what, flags = "") {
  const ran = spawnSync("cargo", ["run", "-q", "-p", "tisty-check-plugin", "--", what], {
    cwd: ROOT,
    env: { ...process.env, TISTY_FLAGS: flags },
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
    maxBuffer: 64 * 1024 * 1024,
  });
  if (ran.status !== 0) throw new Error(`tisty-check-plugin did not answer ${what}`);
  return `${ran.stdout.replaceAll("\r\n", "\n").trim()}\n`;
}

const plain = (at) => readFileSync(at, "utf8").replaceAll("\r\n", "\n");

/** What the window needs to answer: every call, and the types of those still held back, which go to nobody who writes a plugin. */
function windowOf(contract, before) {
  const at = join(ROOT, "app", "src", "plugins", "kept");
  return {
    ...Object.fromEntries(Object.entries(gainedOf(before, contract)).map(([name, code]) => [join(at, "types", name), code])),
    [join(at, "api.ts")]: numbersOf(contract).replace('"tisty-api"', '"./types"') + doorsOf(contract),
  };
}

const listOf = (contract, files) => `${JSON.stringify({ api: contract.info.version, files }, null, 2)}\n`;

// Each API keeps the types it came out with: a plugin that stays in one checks with what Tisty gives it.
const typesAt = (contract) => `types/${contract.info.version.split(".", 2).join(".")}.d.ts`;

/** What the template carries of Tisty, over a contract and the rules that go with it. */
function kitOf(contract, rules) {
  const src = join(API, "src");
  const written = sourcesOf(contract);
  const byHand = readdirSync(src).filter((name) => !(name in written));
  const files = Object.fromEntries(byHand.map((name) => [name, readFileSync(join(src, name), "utf8")]));
  const { license } = JSON.parse(readFileSync(join(API, "package.json"), "utf8"));
  const kit = {
    [typesAt(contract)]: typesIn({ ...files, ...typesOf(contract) }, license),
    "api.d.ts": leadTo(typesAt(contract)),
    "patience.ts": waitsOf(contract),
    "rules.json": rules,
    "seal.js": readFileSync(join(ROOT, "app/src-tauri/src/plugins/running/seal.js"), "utf8").replaceAll("\r\n", "\n"),
    "words.css": wordsIn(ROOT),
  };
  const doing = doingOf(contract);
  if (doing) kit["does.ts"] = doing;
  kit[LIST] = listOf(contract, printsOf(KIT, kit));
  return kit;
}

function made() {
  const src = join(API, "src");
  // Asked first, so what cargo leaves built is the one that ships.
  const ahead = JSON.parse(told("--contract", TALKS));
  const said = told("--contract");
  const contract = JSON.parse(said);
  const strays = [contract, ahead].flatMap(straysIn);
  if (strays.length > 0) throw new Error(`it is not OpenRPC 1.3 with JSON Schema draft-07:\n${strays.join("\n")}`);
  const wrong = compared(contract, ahead).breaks;
  if (wrong.length > 0) throw new Error(`what is held back does not keep what this contract promises:\n${wrong.join("\n")}`);
  const written = sourcesOf(contract);
  const kit = kitOf(contract, told("--rules"));
  return {
    [join(API, "contract", "openrpc.json")]: said,
    ...Object.fromEntries(Object.entries(written).map(([name, code]) => [join(src, name), code])),
    [join(API, "patience.ts")]: waitsOf(contract),
    ...windowOf(ahead, contract),
    ...Object.fromEntries(Object.entries(kit).map(([name, text]) => [join(KIT, name), text])),
  };
}

function writePages(folder) {
  const contract = JSON.parse(told("--contract"));
  const words = Object.fromEntries(
    ["en", "es", "fr"].map((tongue) => [tongue, JSON.parse(readFileSync(join(ROOT, "locales", tongue, "app/plugins.json"), "utf8"))]),
  );
  mkdirSync(folder, { recursive: true });
  writeFileSync(join(folder, "index.md"), indexOf(contract));
  for (const one of contract.methods) writeFileSync(join(folder, `${one.name}.md`), pageOf(one, contract, words));
  console.log(`ok ${contract.methods.length} pages of the plugin API written in ${folder}`);
}

function writePackage(folder) {
  const kit = made();
  const { license } = JSON.parse(readFileSync(join(API, "package.json"), "utf8"));
  const said = kit[join(API, "contract", "openrpc.json")];
  const files = packageOf(kit[join(KIT, typesAt(JSON.parse(said)))], said, license);
  mkdirSync(folder, { recursive: true });
  for (const [name, text] of Object.entries(files)) writeFileSync(join(folder, name), text);
  console.log(`ok the package of the types written in ${folder}`);
}

const pagesAt = process.argv.indexOf("--pages");
const packageAt = process.argv.indexOf("--package");
if (process.argv[1] === fileURLToPath(import.meta.url) && pagesAt > 0) {
  if (!process.argv[pagesAt + 1]) throw new Error("name the folder for the pages: node scripts/plugin-kit.mjs --pages <folder>");
  writePages(resolve(process.argv[pagesAt + 1]));
} else if (process.argv[1] === fileURLToPath(import.meta.url) && packageAt > 0) {
  if (!process.argv[packageAt + 1]) throw new Error("name the folder for the package: node scripts/plugin-kit.mjs --package <folder>");
  writePackage(resolve(process.argv[packageAt + 1]));
} else if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const wanted = made();
  const behind = Object.entries(wanted).filter(([at, text]) => !existsSync(at) || plain(at) !== text);
  const named = (at) => relative(ROOT, at).replaceAll("\\", "/");
  if (!process.argv.includes("--check")) {
    for (const [at, text] of behind) {
      mkdirSync(dirname(at), { recursive: true });
      writeFileSync(at, text);
    }
    console.log(`ok the contract and the kit of the template are up to date${behind.map(([at]) => `, ${named(at)} written anew`).join("")}`);
  } else if (behind.length > 0) {
    for (const [at] of behind) console.error(`x  ${named(at)} is behind Tisty: run node scripts/plugin-kit.mjs`);
    process.exitCode = 1;
  } else {
    console.log("ok this contract, and with what is held back, are OpenRPC 1.3 with JSON Schema draft-07");
    console.log("ok the contract and what the template carries of Tisty are what Tisty is now");
  }
}
