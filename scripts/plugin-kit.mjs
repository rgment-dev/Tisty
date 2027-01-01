import { spawnSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, isAbsolute, join, relative, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { KIT as LIST, printsOf } from "../npm/create-plugin/template/sdk/kit.mjs";
import { doingOf, doorsOf, gainedOf, indexOf, numbersOf, pageOf, sourcesOf, typesOf, waitsOf } from "./plugin-contract.mjs";
import { straysIn } from "./plugin-contract-standard.mjs";
import { judged } from "./plugin-contract-version.mjs";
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

const FLAG = "plugin_api_next";
// The window knows the calls to talk even while they are held back; whoever writes a plugin is told of them once they are not.
const WHOLE = `${FLAG},plugin_talks`;

function told(what, flags = `-${FLAG}`) {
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

/** What the window needs of the minor still behind its flag. It goes to nobody who writes a plugin until the flag is on. */
function nextOf(contract, before) {
  const at = join(ROOT, "app", "src", "plugins");
  return {
    ...Object.fromEntries(Object.entries(gainedOf(before, contract)).map(([name, code]) => [join(at, "kept", "types", name), code])),
    [join(at, "kept", "apiNext.ts")]: numbersOf(contract).replace('"tisty-api"', '"./types"') + doorsOf(contract, before),
  };
}

const listOf = (contract, files) => `${JSON.stringify({ api: contract.info.version, files }, null, 2)}\n`;

/** What the template carries of Tisty, over a contract and the rules that go with it. */
function kitOf(contract, rules) {
  const src = join(API, "src");
  const written = sourcesOf(contract);
  const byHand = readdirSync(src).filter((name) => !(name in written));
  const files = Object.fromEntries(byHand.map((name) => [name, readFileSync(join(src, name), "utf8")]));
  const { license } = JSON.parse(readFileSync(join(API, "package.json"), "utf8"));
  const kit = {
    "api.d.ts": typesIn({ ...files, ...typesOf(contract) }, license),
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
  const ahead = JSON.parse(told("--contract", WHOLE));
  const said = told("--contract");
  const contract = JSON.parse(said);
  const strays = [contract, ahead].flatMap(straysIn);
  if (strays.length > 0) throw new Error(`it is not OpenRPC 1.3 with JSON Schema draft-07:\n${strays.join("\n")}`);
  const wrong = judged(contract, ahead);
  if (wrong.length > 0) throw new Error(`the next minor does not keep what this one promises:\n${wrong.join("\n")}`);
  const next = nextOf(ahead, contract);
  const written = sourcesOf(contract);
  const kit = kitOf(contract, told("--rules"));
  return {
    [join(API, "contract", "openrpc.json")]: said,
    ...Object.fromEntries(Object.entries(written).map(([name, code]) => [join(src, name), code])),
    [join(API, "patience.ts")]: waitsOf(contract),
    ...next,
    [join(ROOT, "app", "src", "plugins", "kept", "api.ts")]: numbersOf(contract),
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
  const files = packageOf(kit[join(KIT, "api.d.ts")], kit[join(API, "contract", "openrpc.json")], license);
  mkdirSync(folder, { recursive: true });
  for (const [name, text] of Object.entries(files)) writeFileSync(join(folder, name), text);
  console.log(`ok the package of the types written in ${folder}`);
}

// What the kit learns with the next minor. The one npm carries does not change without a version, so it takes this in when the flag goes on.
const PATCH = join(ROOT, "scripts", "plugin-kit-next.patch");

function patched(folder) {
  const before = JSON.stringify(printsOf(folder));
  // Told of a repository that is not there: within the one it finds, git leaves out these files without a word.
  const env = { ...process.env, GIT_DIR: join(folder, "no-repository") };
  const ran = spawnSync("git", ["apply", "--whitespace=nowarn", PATCH], { cwd: folder, encoding: "utf8", env });
  if (ran.status !== 0 || JSON.stringify(printsOf(folder)) === before) throw new Error(`scripts/plugin-kit-next.patch no longer fits the kit:\n${ran.stderr}`);
}

/** The sdk/ of the template with the next minor in it, for whoever builds a plugin over what is not out yet. Never the one npm carries. */
async function writeNext(folder) {
  const within = relative(join(ROOT, "npm"), folder);
  if (!within.startsWith("..") && !isAbsolute(within)) throw new Error("the kit of the next minor goes nowhere npm publishes from");
  if (existsSync(folder) && readdirSync(folder).length > 0 && !existsSync(join(folder, LIST))) throw new Error(`${folder} holds something that is not a kit`);
  const contract = JSON.parse(told("--contract", FLAG));
  const { [LIST]: _, "api.d.ts": types, ...kit } = kitOf(contract, told("--rules", FLAG));
  const minorOf = (version) => version.split(".", 2).join(".");
  // Each API keeps the types it came out with: a plugin that stays in one checks with what Tisty gives it.
  const before = minorOf(JSON.parse(plain(join(KIT, LIST))).api);
  Object.assign(kit, { [`types/${before}.d.ts`]: plain(join(KIT, "api.d.ts")), [`types/${minorOf(contract.info.version)}.d.ts`]: types });
  // The patch brings files of its own, and does not go over those of an older kit.
  rmSync(folder, { recursive: true, force: true });
  cpSync(KIT, folder, { recursive: true });
  mkdirSync(join(folder, "types"));
  for (const [name, text] of Object.entries(kit)) writeFileSync(join(folder, name), text);
  patched(folder);
  const { lay } = await import(pathToFileURL(join(folder, "kit.mjs")).href);
  lay(folder, before);
  writeFileSync(join(folder, LIST), listOf(contract, printsOf(folder)));
  console.log(`ok the kit of ${contract.info.version} written in ${folder}`);
}

const nextAt = process.argv.indexOf("--next");
const pagesAt = process.argv.indexOf("--pages");
const packageAt = process.argv.indexOf("--package");
if (process.argv[1] === fileURLToPath(import.meta.url) && pagesAt > 0) {
  if (!process.argv[pagesAt + 1]) throw new Error("name the folder for the pages: node scripts/plugin-kit.mjs --pages <folder>");
  writePages(resolve(process.argv[pagesAt + 1]));
} else if (process.argv[1] === fileURLToPath(import.meta.url) && nextAt > 0) {
  if (!process.argv[nextAt + 1]) throw new Error("name the folder for the kit: node scripts/plugin-kit.mjs --next <folder>");
  await writeNext(resolve(process.argv[nextAt + 1]));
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
    console.log("ok this contract and the next are OpenRPC 1.3 with JSON Schema draft-07");
    console.log("ok the contract and what the template carries of Tisty are what Tisty is now");
  }
}
