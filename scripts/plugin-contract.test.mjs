import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import Ajv from "ajv";
import { doorsOf, gainedOf, indexOf, numbersOf, pageOf, sourcesOf, typeOf, typesOf, waitsOf } from "./plugin-contract.mjs";
import { straysIn } from "./plugin-contract-standard.mjs";
import { packageOf } from "./plugin-kit.mjs";

const at = (path) => fileURLToPath(new URL(path, import.meta.url));
const json = (path) => JSON.parse(readFileSync(at(path), "utf8"));
const contract = json("../packages/tisty-api/contract/openrpc.json");
const rules = json("../npm/create-plugin/template/sdk/rules.json");
const words = Object.fromEntries(["en", "es", "fr"].map((tongue) => [tongue, json(`../locales/${tongue}/app/plugins.json`)]));

const wholeOf = (said) => Object.values(typesOf(said)).join("\n");

const broken = (change) => {
  const copy = structuredClone(contract);
  change(copy);
  return copy;
};

const undated = (value) => {
  if (value === null || typeof value !== "object") return;
  delete value.deprecated;
  delete value["x-tisty-deprecated"];
  for (const one of Object.values(value)) undated(one);
};

// As the first version said what these tests grow.
const first = broken((it) => {
  undated(it.methods);
  undated(it.components.schemas);
  it.methods = it.methods.filter((one) => one["x-tisty-since"] === "1.0");
  const { DocsDrawArgs, IdeaInstead, StoreListArgs, StoreSetArgs } = it.components.schemas;
  DocsDrawArgs.required = ["id", "print"];
  delete IdeaInstead.properties.gone;
  IdeaInstead.required = IdeaInstead.required.filter((one) => one !== "gone");
  delete StoreListArgs.properties;
  delete StoreSetArgs.properties.of;
});

test("the contract holds to the official OpenRPC schema", () => {
  assert.deepEqual(straysIn(contract), []);
});

test("the official schema refuses a contract that is not one", () => {
  assert.notDeepEqual(straysIn(broken((it) => (it.components.errors.denied.code = "denied"))), []);
  assert.notDeepEqual(straysIn(broken((it) => delete it.methods.find((one) => one.params.length > 0).params[0].schema)), []);
  assert.notDeepEqual(straysIn(broken((it) => (it.methods[0].permission = "docs.read"))), []);
  assert.notDeepEqual(straysIn({}), []);
  assert.deepEqual(straysIn(broken((it) => delete it.methods[0].result)), [], "a call may answer nothing, says OpenRPC");
});

test("what strays from OpenRPC or from JSON Schema is told with its contract, its place and its call", () => {
  const at = contract.methods.findIndex((one) => one.params.length > 0);
  const { name } = contract.methods[at];
  const without = straysIn(broken((it) => delete it.methods[at].params[0].schema));
  assert.ok(without.some((one) => one.startsWith(`the contract ${contract.info.version}, /methods/${at}/params/0 (${name}): `)), without.join("\n"));
  const ofNoDraft = [
    [(it) => (it.components.schemas.TaskCard.type = "thing"), "/components/schemas/TaskCard/type"],
    [(it) => (it.methods[at]["x-tisty-args"] = { required: "id" }), `/methods/${at}/x-tisty-args/required (${name})`],
  ];
  for (const [change, place] of ofNoDraft) {
    const strays = straysIn(broken(change));
    assert.ok(strays.some((one) => one.startsWith(`the contract ${contract.info.version}, ${place}: `)), strays.join("\n"));
  }
});

test("a method that needs one of two permissions and a third besides says so in its type and on its page", () => {
  const blocks = contract.methods.find((one) => one.name === "docs.listBlocks");
  const types = wholeOf(contract).replaceAll(/\n\s+\* /g, " ");
  const said = "Permission `docs.read` (minimal) or `docs.private` (risky), and also `ui.blocks`";
  assert.ok(types.includes(said));
  const page = pageOf(blocks, contract, words);
  assert.ok(page.includes(said));
  for (const id of ["docs.read", "docs.private", "ui.blocks"]) assert.ok(page.includes(`| \`${id}\` | English |`), id);
});

test("a permission only part of a method needs is said apart, in its type and on its page", () => {
  const move = contract.methods.find((one) => one.name === "docs.moveEntry");
  const said = "Permission `docs.write` (medium). Part of it needs `tasks.write` (medium) too.";
  assert.ok(wholeOf(contract).replaceAll(/\n\s+\* /g, " ").includes(said));
  const page = pageOf(move, contract, words);
  assert.ok(page.includes(said));
  assert.ok(page.includes("| `tasks.write` | English |"));
});

// Another call needs it, or the plugin holds it for something else: asked for with this call alone, it is still spare.
const SPOKEN_OF = {
  "files.add": ["files.attached"],
  "history.keep": ["files.hear", "files.read"],
  "history.list": ["docs.read"],
  "mirror.list": ["processes.keep"],
  "permissions.ask": ["docs.read", "docs.private", "activity.read", "agents.read"],
  "permissions.check": ["docs.read", "docs.private", "activity.read", "agents.read"],
  "places.list": ["files.read", "files.pick", "mirror.in", "mirror.out", "mirror.obeyed", "mirror.runnable"],
};

/** The permissions a text names. One that is also the name of a call is it only where the text says it is held. */
const permissionsIn = (text, ids, calls) => {
  const holds = String.raw`\b(?:with|without|has|holds|holding|lacks|needs|takes)\s+(?:none of\s+)?(?:[a-z]+\.[a-z-]+(?:,|\s+and|\s+or|, and|, or)\s+)*`;
  return ids.filter((id) => new RegExp(`${calls.has(id) ? holds : String.raw`\b`}${id.replace(".", String.raw`\.`)}(?![\\w-])`, "i").test(text));
};

test("a permission named as a call is told from the call by whether the text says it is held", () => {
  const [ids, calls] = [["docs.read", "files.read", "reviews.propose"], new Set(["files.read", "reviews.propose"])];
  const named = (text) => permissionsIn(text, ids, calls);
  assert.deepEqual(named("Which one, as reviews.propose named it, given as files.read gives it."), []);
  assert.deepEqual(named("A plugin with reviews.propose leaves it waiting."), ["reviews.propose"]);
  assert.deepEqual(named("It takes docs.read and files.read."), ["docs.read", "files.read"]);
  assert.deepEqual(named("As docs.read reaches it."), ["docs.read"]);
});

test("a call whose words name another permission declares it, so the check of a plugin counts it as used", () => {
  const ids = rules.permissions.map(({ id }) => id);
  const calls = new Set(contract.methods.map(({ name }) => name));
  const said = (one, seen) => {
    if (typeof one === "string") return [one];
    if (one === null || typeof one !== "object") return [];
    return Object.entries(one).flatMap(([key, value]) => {
      if (key !== "$ref") return said(value, seen);
      if (seen.has(value)) return [];
      seen.add(value);
      return said(contract.components.schemas[value.split("/").at(-1)], seen);
    });
  };
  for (const { name, summary, description, result, ...rest } of contract.methods) {
    const { of, also = [], may = [] } = rest["x-tisty-permissions"];
    const declared = new Set([...of, ...also, ...may].map(({ id }) => id));
    const text = said([summary, description, rest["x-tisty-errors"], rest["x-tisty-args"], result.schema], new Set()).join("\n");
    const named = permissionsIn(text, ids, calls).filter((id) => !SPOKEN_OF[name]?.includes(id));
    assert.deepEqual(named.filter((id) => !declared.has(id)), [], name);
  }
});

test("every example is what its own schemas say", () => {
  const ajv = new Ajv({ strict: false, allErrors: true });
  ajv.addSchema({ $id: "contract", components: contract.components });
  const holds = (schema, value) => {
    const text = JSON.stringify(schema).replaceAll('"#/components/', '"contract#/components/');
    const check = ajv.compile(JSON.parse(text));
    return check(value) ? [] : check.errors;
  };
  for (const method of contract.methods) {
    for (const one of method.examples) {
      const args = Object.fromEntries(one.params.map(({ name, value }) => [name, value]));
      assert.deepEqual(holds(method["x-tisty-args"], args), [], `${method.name}, ${one.name}`);
      assert.deepEqual(holds(method.result.schema, one.result.value), [], `${method.name}, ${one.name}`);
    }
  }
  const create = contract.methods.find((one) => one.name === "tasks.create");
  assert.notDeepEqual(holds(create["x-tisty-args"], { title: "x".repeat(501) }), []);
  const open = contract.methods.find((one) => one.name === "ui.open");
  assert.notDeepEqual(holds(open["x-tisty-args"], { task: "a", doc: "b" }), []);
});

test("every error a method names has its number, and no two share one", () => {
  const errors = Object.entries(contract.components.errors);
  assert.equal(new Set(errors.map(([, one]) => one.code)).size, errors.length);
  for (const method of [{ name: "any call", "x-tisty-errors": contract["x-tisty-errors"] }, ...contract.methods]) {
    for (const word of Object.keys(method["x-tisty-errors"])) assert.ok(contract.components.errors[word], `${method.name}: ${word}`);
  }
});

test("a type this does not know how to write stops it", () => {
  assert.throws(() => typeOf({ type: "object" }, "somewhere"), /somewhere has a type/);
  assert.throws(() => typeOf({ type: "array" }, "somewhere"), /somewhere has a type/);
});

test("the types name every method with its arguments and its answer", () => {
  const types = wholeOf(contract);
  for (const one of contract.methods) assert.ok(types.replace(/\{\n +/g, "{ ").includes(`  ${/^\w+$/.test(one.name) ? one.name : JSON.stringify(one.name)}: { args: `), one.name);
  assert.match(types, /"settings\.get": \{ args: SettingsGetArgs; value: Readonly<Record<string, unknown>> \};/);
  assert.match(types, /readonly value: unknown;/);
  assert.match(types, /"ui\.open": \{ args: UiOpenArgs; value: null \};/);
  assert.match(types, /readonly list\?: string;/);
  assert.match(types, /readonly title: string \| null;/);
});

test("a page says the permission in the three languages, the errors and an example", () => {
  const page = pageOf(contract.methods.find((one) => one.name === "tasks.create"), contract, words);
  for (const said of ["Create tasks, know whether a web page has one already, and leave notes on yours", "Crear tareas, saber si una página web ya tiene una y dejar notas en las tuyas", "Créer des tâches, savoir si une page web en a déjà une et laisser des notes sur les tiennes", "| `agents-off` | 5 |", 'await call("tasks.create"'])
    assert.ok(page.includes(said), said);
});

test("every method has a page", () => {
  for (const one of contract.methods) assert.ok(pageOf(one, contract, words).startsWith(`# ${one.name}\n`), one.name);
});

test("the reference opens with where the API lives and lists every method", () => {
  const index = indexOf(contract);
  const flat = index.replaceAll("\n", " ");
  assert.ok(flat.startsWith(`# ${contract.info.title}  This API lives in Tisty`), index);
  for (const one of contract.methods) assert.ok(index.includes(`(${one.name}.md)`), one.name);
});

test("a permission with no words in a language stops the page", () => {
  const method = contract.methods.find((one) => one.name === "tasks.create");
  assert.throws(() => pageOf(method, contract, { ...words, fr: {} }), /tasks\.write has no words in fr/);
});

test("a schema of constants alone becomes a union with one comment per word", () => {
  const types = wholeOf(
    broken((it) => {
      it.components.schemas.Colour = {
        description: "A colour.",
        oneOf: [
          { const: "red", description: "Warm." },
          { const: "blue", description: "Cold." },
        ],
      };
    }),
  );
  assert.ok(types.includes('/** A colour. */\nexport type Colour =\n  /** Warm. */\n  | "red"\n  /** Cold. */\n  | "blue";\n'), types);
});

test("a word alone becomes a type with no bar before it", () => {
  const types = wholeOf(
    broken((it) => {
      it.components.schemas.Colour = { oneOf: [{ const: "red", description: "Warm." }] };
    }),
  );
  assert.ok(types.includes('export type Colour =\n  /** Warm. */\n  "red";\n'), types);
});

test("a method that takes nothing takes no argument at all", () => {
  assert.match(wholeOf(contract), /^export type BlockGetArgs = Record<string, never>;$/m);
  assert.doesNotMatch(wholeOf(contract), /interface \w+ \{\s*\}/);
});

test("data a refusal carries is typed under its word", () => {
  const types = wholeOf(broken((it) => (it["x-tisty-error-data"] = { denied: { $ref: "#/components/schemas/Extra" } })));
  assert.ok(types.includes("export interface RefusalData {\n  readonly denied: Extra;\n}\n"), types);
});

test("data that adds to other data is typed as both, and data that may come without it as either", () => {
  const [own, said] = ["Extra", "Said"].map((name) => ({ $ref: `#/components/schemas/${name}` }));
  const types = wholeOf(broken((it) => (it["x-tisty-error-data"] = { denied: { anyOf: [{ allOf: [own, said] }, said] } })));
  assert.ok(types.includes("export interface RefusalData {\n  readonly denied: (Extra & Said) | Said;\n}\n"), types);
});

test("data carried by a word with a dash is typed under it in quotes", () => {
  const types = wholeOf(broken((it) => (it["x-tisty-error-data"] = { "too-big": { $ref: "#/components/schemas/Extra" } })));
  assert.ok(types.includes('export interface RefusalData {\n  readonly "too-big": Extra;\n}\n'), types);
});

test("what the plugin answers is typed apart from what it calls", () => {
  const [asked, heard] = wholeOf(contract).split("export interface PluginMethods {");
  assert.match(heard, /"events\.changed": \{ args: EventsChangedArgs; value: null \};/);
  assert.ok(!asked.includes('"events.changed"'));
  assert.ok(!heard.includes('"ui.open"'));
});

test("the numbers are every word of the contract with its code, and the version without its patch", () => {
  const numbers = numbersOf(broken((it) => (it.info.version = "3.4.5")));
  assert.ok(numbers.includes('export const API_VERSION = "3.4";\n'), numbers);
  assert.ok(numbers.includes('import type { Refusal } from "tisty-api";\n'), numbers);
  const said = [...numbers.matchAll(/^ {2}"?([a-z-]+)"?: (-?\d+),$/gm)].map(([, word, code]) => [word, Number(code)]);
  const published = Object.entries(contract.components.errors).map(([word, { code }]) => [word, code]);
  assert.deepEqual(said, published.sort(([a], [b]) => (a < b ? -1 : 1)));
  assert.match(numbers, /^ {2}"too-big": 9,$/m);
});

test("the page of a method the plugin answers shows what Tisty sends, not a call", () => {
  const method = contract.methods.find((one) => one.name === "events.changed");
  const page = pageOf(method, contract, words);
  const sent = Object.fromEntries(method.examples[0].params.map(({ name, value }) => [name, value]));
  assert.ok(page.includes(`Tisty calls the plugin with:\n\n\`\`\`json\n${JSON.stringify(sent, null, 2)}\n\`\`\``), page);
  assert.ok(!page.includes('call("events.changed"'), page);
});

test("with no data carried by any refusal there is no type for it", () => {
  assert.doesNotMatch(wholeOf(broken((it) => (it["x-tisty-error-data"] = {}))), /RefusalData/);
});

test("arguments with nothing to name are typed as an empty object", () => {
  assert.match(wholeOf(contract), /export type TasksListListsArgs = Record<string, never>;/);
});

test("the package of the types carries them with the contract, at its version, and nothing to run", () => {
  const types = readFileSync(at("../npm/create-plugin/template/sdk/types/1.1.d.ts"), "utf8");
  const files = packageOf(types, JSON.stringify(contract), "MIT");
  const manifest = JSON.parse(files["package.json"]);

  assert.deepEqual(Object.keys(files).sort(), ["README.md", "index.d.ts", "openrpc.json", "package.json"]);
  assert.equal(manifest.version, contract.info.version);
  assert.equal(manifest.license, "MIT");
  assert.deepEqual(manifest.files, ["index.d.ts", "openrpc.json"]);
  for (const one of ["main", "bin", "scripts", "dependencies", "private"]) assert.equal(manifest[one], undefined, one);
  assert.equal(files["index.d.ts"], types);
  assert.doesNotMatch(types, /^(?:export )?(?:const|let|function|class|enum) /m);
});

test("a plugin waits as long as it takes for what asks the person or writes, and for the rest a set time", async () => {
  const code = waitsOf(contract).replaceAll(/: (?:Readonly<Record<string, readonly string\[\]>>|string|number \| null)(?= =|\))/g, "").replace(/\): number \| null =>/, ") =>");
  const { patienceFor } = await import(`data:text/javascript,${encodeURIComponent(code)}`);
  const called = contract.methods.filter((one) => !one["x-implemented-by"].includes("plugin"));
  const endless = called.filter((one) => patienceFor(one.name) === null).map((one) => one.name);
  assert.deepEqual(endless, called.filter((one) => !("timeoutMs" in one["x-tisty-limits"])).map((one) => one.name));
  for (const one of ["agents.keep", "agents.resolveChange", "agents.resolveDraft", "agents.setHeader", "docs.addEntry", "store.set", "ui.save"]) assert.ok(endless.includes(one), one);
  assert.equal(patienceFor("docs.get"), 35_000);
  assert.equal(patienceFor("nobody.knows"), 35_000);
  assert.doesNotMatch(code, /["'`]\w+\.\w+["'`]/);
});

test("each file of the types takes from the others only what it names", () => {
  const files = typesOf(contract);
  assert.deepEqual(Object.keys(files), ["args.ts", "pageArgs.ts", "cards.ts", "hookCards.ts", "agentCards.ts", "fileCards.ts", "historyCards.ts", "pageCards.ts", "shapes.ts", "contract.ts"]);
  assert.match(files["args.ts"], /^import type \{[^}]*\bFilter\b[^}]*\} from "\.\/shapes";$/m);
  assert.doesNotMatch(files["shapes.ts"], /^import /m);
  assert.doesNotMatch(files["shapes.ts"], /^export (?:type|interface) \w+Args\b/m);
  assert.match(files["contract.ts"], /^\} from "\.\/args";$/m);
  for (const [name, code] of Object.entries(sourcesOf(contract))) assert.ok(code.split("\n").length < 1_500, name);
});

test("the package keeps each call in the file of its family, once, and the contract puts them together", () => {
  const files = sourcesOf(contract);
  const callsIn = (code) => [...code.matchAll(/^ {2}"?([\w.]+)"?: \{/gm)].map(([, name]) => name);
  const kept = Object.keys(files).filter((name) => name.endsWith("Methods.ts"));
  assert.deepEqual(kept.flatMap((name) => callsIn(files[name])).sort(), contract.methods.map((one) => one.name).sort());
  assert.deepEqual(callsIn(files["contract.ts"]), []);
  for (const name of kept.filter((one) => one !== "pluginMethods.ts")) {
    const family = files[name].match(/^export interface (\w+) \{$/m)[1];
    assert.match(files["contract.ts"], new RegExp(`^import type \\{ ${family} \\} from "\\./${name.replace(".ts", "")}";$`, "m"));
    assert.match(files["contract.ts"], new RegExp(`^(?: {4}| {2}extends )${family}(?:,| \\{\\})$`, "m"));
  }
});

test("what only tasks, documents and links use goes apart from what the rest share", () => {
  const files = typesOf(contract);
  const declares = (name, type) => new RegExp(`^export (?:type|interface) ${type}\\b`, "m").test(files[name]);
  for (const one of ["TaskCard", "DocCard", "LinkCard"]) {
    assert.ok(declares("cards.ts", one), one);
    assert.ok(!declares("shapes.ts", one), one);
  }
  for (const one of ["Body", "Lacks", "LinkedStatus", "Refusal"]) {
    assert.ok(declares("shapes.ts", one), one);
    assert.ok(!declares("cards.ts", one), one);
  }
});

test("each shape a value may take says what it means", () => {
  const { oneOf } = contract.components.schemas.LinkedState;
  const code = typesOf(contract)["shapes.ts"].replaceAll(/\s*\n\s*\* /g, " ");
  assert.equal(oneOf.length, 7);
  for (const { description } of oneOf) assert.ok(code.includes(description), description);
});

test("the page of a call that answers a map or may answer null shows it, and only null is nothing", () => {
  const page = (name) => pageOf(contract.methods.find((one) => one.name === name), contract, words);
  assert.match(page("settings.get"), /One `Readonly<Record<string, [^`]+>>`\./);
  assert.match(page("settings.get"), /const settings = await call\("settings\.get"/);
  assert.match(page("settings.get"), /It answers:\n\n```json\n\{\n {2}"columns": 3/);
  assert.match(page("links.getCard"), /One `LinkCard \| null`\./);
  assert.match(page("store.set"), /Nothing: it answers `null`\./);
  assert.doesNotMatch(page("store.set"), /It answers:\n/);
});

test("the page of a call that asks the person gives no time limit, and any other keeps it", () => {
  const method = (name) => contract.methods.find((one) => one.name === name);
  const page = (name) => pageOf(method(name), contract, words).replaceAll("\n", " ");

  assert.ok(page("ui.save").includes("Tisty answers once the person has"), page("ui.save"));
  assert.ok(!page("ui.save").includes("| `timeout` |"), page("ui.save"));
  assert.ok(!page("ui.save").includes("`timeoutMs`"), page("ui.save"));

  const most = method("tasks.list")["x-tisty-limits"].timeoutMs.toLocaleString("en");
  assert.ok(page("tasks.list").includes(`| \`timeoutMs\` | ${most} |`), page("tasks.list"));
  assert.ok(page("tasks.list").includes("| `timeout` |"), page("tasks.list"));
  assert.ok(!page("tasks.list").includes("Tisty answers once the person has"), page("tasks.list"));
});

const going = (said) => {
  const copy = structuredClone(said);
  const old = { deprecated: true, "x-tisty-deprecated": { since: "1.1", instead: "docs.search" } };
  Object.assign(copy.methods.find((one) => one.name === "docs.list"), old);
  Object.assign(copy.components.schemas.DocsListArgs.properties.folder, { ...old, "x-tisty-deprecated": { since: "1.2", instead: "folders" } });
  return copy;
};

test("what goes away is struck out where it is written: its call and its argument, with what to use", () => {
  const types = Object.values(typesOf(going(first))).join("\n");
  const call = /export interface TistyCall \{\n([\s\S]*?)\n\}/;
  assert.match(types, /\* @deprecated Since 1\.1: use docs\.search\.\n\s+\*\/\n\s+"docs\.list"/);
  assert.match(types, /\* @deprecated Since 1\.2: use folders\.\n\s+\*\/\n\s+readonly folder/);
  assert.ok(call.exec(types)[1].startsWith('  /** @deprecated Since 1.1: use docs.search. */\n  (method: "docs.list", args: DocsListArgs): Promise<'));
  assert.doesNotMatch(wholeOf(first), /@deprecated/);
  assert.equal(call.exec(wholeOf(first))[1].match(/method: /g).length, 1);
});

test("an editor marks a call that goes away and no other", async () => {
  const { default: ts } = await import("typescript-api");
  const files = {
    "api.ts": `${Object.values(typesOf(going(first))).join("\n").replaceAll(/^import type [^;]*;$/gm, "")}
interface Look {}
interface LinkGroup {}`,
    "plugin.ts": 'import type { TistyCall } from "./api";\ndeclare const call: TistyCall;\ncall("docs.list", {});\ncall("docs.get", { id: "" });\ncall("docs.list", { folder: "x" });\n',
  };
  const host = {
    getScriptFileNames: () => Object.keys(files),
    getScriptVersion: () => "1",
    getScriptSnapshot: (name) => {
      const text = files[name] ?? ts.sys.readFile(name);
      return text === undefined ? undefined : ts.ScriptSnapshot.fromString(text);
    },
    getCurrentDirectory: () => "",
    getCompilationSettings: () => ({ strict: true, target: ts.ScriptTarget.ES2022, types: [] }),
    getDefaultLibFileName: ts.getDefaultLibFilePath,
    fileExists: (name) => name in files || ts.sys.fileExists(name),
    readFile: (name) => files[name] ?? ts.sys.readFile(name),
  };
  const editor = ts.createLanguageService(host);
  const lines = editor
    .getSuggestionDiagnostics("plugin.ts")
    .filter((one) => one.reportsDeprecated)
    .map((one) => files["plugin.ts"].slice(0, one.start).split("\n").length);
  assert.deepEqual(lines, [3, 5]);
});

test("the page of what goes away says it, with what to use", () => {
  const said = going(contract);
  const page = pageOf(said.methods.find((one) => one.name === "docs.list"), said, words);
  assert.ok(page.includes("**It keeps working in every Tisty 1.** Since 1.1: use docs.search."));
  assert.ok(page.includes("**It keeps working in every Tisty 1.** Since 1.2: use folders."));
});

const grown = (change = () => {}) =>
  broken((it) => {
    Object.assign(it, structuredClone(first));
    const some = it.methods.find((one) => !one["x-implemented-by"].includes("plugin"));
    it.methods.push({ ...structuredClone(some), name: "clock.look", "x-tisty-since": "1.1", "x-tisty-args": { $ref: "#/components/schemas/ClockLookArgs" } });
    it.components.schemas.ClockLookArgs = { type: "object", description: "Nothing.", properties: {} };
    change(it);
  });

test("what the next minor gained is told over the one before, and nothing of that one is told twice", () => {
  const files = gainedOf(first, grown());
  assert.deepEqual(Object.keys(files).sort(), ["calls.ts", "clock.ts", "index.ts"]);
  assert.match(files["clock.ts"], /^export (?:interface|type) ClockLookArgs/m);
  const said = files["calls.ts"];
  assert.match(said, /^import type \{ ClockLookArgs \} from "\.\/clock";$/m);
  assert.match(said, /^import type \* as Before from "tisty-api";$/m);
  assert.match(said, /^export interface TistyMethods extends Before\.TistyMethods \{$/m);
  const calls = [...said.matchAll(/^ {2}"([a-z]+\.\w+)":/gm)].map(([, name]) => name);
  assert.deepEqual(calls, ["clock.look"]);
  assert.ok(!said.includes("TistyCall"), said);
});

test("a call whose arguments grew takes them as they are now, one that took nothing included", () => {
  const more = grown((it) => {
    const of = { type: "string", description: "What it hangs from." };
    for (const name of ["StoreSetArgs", "StoreListArgs"]) it.components.schemas[name].properties = { ...it.components.schemas[name].properties, of };
  });
  const files = gainedOf(first, more);
  assert.match(files["store.ts"], /^export interface StoreSetArgs extends Before\.StoreSetArgs \{$/m);
  assert.match(files["store.ts"], /^export interface StoreListArgs \{$/m);
  const said = files["calls.ts"];
  assert.match(said, /^import type \{ StoreListArgs, StoreSetArgs \} from "\.\/store";$/m);
  assert.match(said, /extends Omit<Before\.TistyMethods, "store\.list" \| "store\.set"> \{$/m);
  assert.match(said, /^ {2}"store\.set": \{ args: StoreSetArgs;/m);
});

test("a call the next minor takes away is an error of the types, not a call less", () => {
  const less = grown((it) => it.methods.splice(it.methods.findIndex((one) => !one["x-implemented-by"].includes("plugin")), 1));
  assert.throws(() => gainedOf(first, less), /no longer says what the minor before it does/);
});

test("what the next minor no longer asks for is written anew, with all that holds a shape it changed", () => {
  const next = grown((it) => {
    const { schemas } = it.components;
    schemas.DocsDrawArgs.required = schemas.DocsDrawArgs.required.filter((one) => one !== "print");
    schemas.IdeaInstead.properties.gone = { type: "boolean" };
    schemas.IdeaInstead.required.push("gone");
  });
  const files = gainedOf(first, next);
  const said = Object.values(files).join("\n");
  assert.match(said, /^export interface DocsDrawArgs extends Omit<Before\.DocsDrawArgs, "print"> \{$/m);
  assert.match(said, /^ {2}readonly print\?: string;$/m);
  assert.match(said, /^export interface IdeaInstead extends Before\.IdeaInstead \{$/m);
  assert.match(said, /^export interface IdeaMark extends Omit<Before\.IdeaMark, "instead"> \{$/m);
  assert.match(files["calls.ts"], /^ {2}"docs\.get": /m);
  assert.doesNotMatch(files["calls.ts"], /^ {2}"tasks\.list": /m);
});

test("a named object of any keys says what each of them holds", () => {
  const next = grown((it) => {
    it.components.schemas.Held = { type: "object", additionalProperties: { type: "number" } };
    it.components.schemas.Bare = { type: "object", additionalProperties: false };
  });
  assert.match(wholeOf(next), /^export type Held = Readonly<Record<string, number>>;$/m);
  assert.match(wholeOf(next), /^export type Bare = Record<string, never>;$/m);
});

test("only a call that already answers is a door the window lets through", () => {
  assert.match(doorsOf(grown()), /^ {2}"clock\.look": \{ any: \[.*\], does: "\w+" \},$/m);
  const waiting = grown((it) => (it.methods.at(-1)["x-tisty-not-yet"] = true));
  assert.match(doorsOf(waiting), /DOORS: Readonly<Record<string, Door>> = \{\r?\n {2}\/\/ clock\r?\n\};/);
});
