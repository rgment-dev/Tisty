import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";
import ts from "typescript-api";
import { laidOut } from "./plugin-guide-site.mjs";
import { LABELS, LIMITS, TOPICS } from "./plugin-reference-words.mjs";
import { amissAhead, amissIn, coded, declaredIn, handlersIn, markedWith, referenceOf, sourcesOf, waitsFor, withoutSilentTopics, wordsAsOf, wordsIn } from "./plugin-reference.mjs";

const root = resolve(import.meta.dirname, "..", "..");
const sources = sourcesOf(root);
const { api, rules, contract, handlers } = sources;

// Words for all the API declares, so these tests hold whatever the written ones say.
const every = (names, said) => Object.fromEntries(names.map((name) => [name, said(name)]));
const wordsFor = () => ({
  calls: every([...api.calls.keys()], (call) => ({
    does: `${call} does it.`,
    notes: ["One note."],
    params: every((api.types.get(api.calls.get(call).args).fields ?? []).map((one) => one.name), (name) => `The ${name}.`),
    errors: every(rules.calls[call].refusals, (why) => `Because ${why}.`),
  })),
  types: every([...api.types.keys()], (type) => {
    const { fields, values } = api.types.get(type);
    return { is: `A ${type}.`, ...(fields && { fields: every(fields.map((one) => one.name), (name) => `Its ${name}.`) }), ...(values && { values: every(values, (value) => `When ${value}.`) }) };
  }),
  errors: every(Object.keys(rules.refusals), (why) => ({ is: `It is ${why}.`, do: "Try again." })),
  permissions: every(rules.permissions.map(({ id }) => id), (id) => `Allows ${id}.`),
});
const drawn = referenceOf({ ...sources, words: wordsFor(), code: "en" });
const written = Object.fromEntries(["en", "es"].map((code) => [code, wordsIn(join(root, "docs", "plugins", "reference", code))]));
const areaOf = (call) => call.split(".")[0];
const limitsIn = (calls) => new Set(calls.flatMap(({ limits }) => Object.keys(limits)).filter((one) => one !== "whileMs" && one !== "callsInAWhile"));

test("the types, the rules and the contract speak of the same API", () => {
  const calls = [...api.calls.keys()].sort();
  assert.deepEqual(Object.keys(rules.calls).sort(), calls);
  assert.deepEqual(contract.methods.map(({ name }) => name).sort(), calls);
  assert.equal(contract.info.version, rules.api);
  assert.deepEqual(api.types.get("Refusal").values.toSorted(), Object.keys(rules.refusals).sort());
  for (const { name, "x-implemented-by": by } of contract.methods) assert.equal(api.calls.get(name).by === "tisty", by.includes("plugin"), name);
});

test("a type is read as the reference tells it", () => {
  const { types, calls } = declaredIn(`
    export interface TistyMethods { "a.get": { args: AArgs; value: Row | null } }
    export interface PluginMethods { ping: { args: PingArgs; value: null } }
    export interface RefusalData { readonly failed: Kind }
    export interface Hello { readonly kind: "hello" }
    export type Refusal = "failed";
    export type AArgs = { readonly id: string; readonly page?: never } | { readonly page: number; readonly id?: never };
    export type PingArgs = Record<string, never>;
    export type Kind = /** One. */ "one" | "two";
    export interface Row { readonly rows: readonly Row[]; readonly kind?: Kind | null; readonly of: Readonly<Record<string, string>> }
  `);
  assert.deepEqual(calls.get("a.get"), { by: "plugin", args: "AArgs", value: ["Row", "null"], refs: ["AArgs", "Row"] });
  assert.equal(calls.get("ping").by, "tisty");
  assert.deepEqual(types.get("AArgs").fields, [
    { name: "id", types: ["string"], optional: true },
    { name: "page", types: ["number"], optional: true },
  ]);
  assert.deepEqual(types.get("Kind").values, ["one", "two"]);
  assert.deepEqual(types.get("Row").fields, [
    { name: "rows", types: ["Row[]"], optional: false },
    { name: "kind", types: ["Kind", "null"], optional: true },
    { name: "of", types: ["Record<string, string>"], optional: false },
  ]);
});

test("words that say it all have nothing amiss, and every lack or leftover is told", () => {
  assert.deepEqual(amissIn(api, rules, wordsFor()), []);
  const words = wordsFor();
  delete words.calls["tasks.get"];
  delete words.calls["tasks.create"].params.title;
  delete words.calls["tasks.create"].errors.busy;
  delete words.types.TaskCard.fields.title;
  delete words.types.Owner.values.agent;
  words.errors.denied = { is: "It is denied." };
  words.types.Gone = { is: "Gone." };
  delete words.permissions["ui.copy"];
  words.permissions["ui.gone"] = "Gone.";
  words.calls["tasks.addNote"].params.text = "The note. Maximum 500 characters.";
  assert.deepEqual(amissIn(api, rules, words).sort(), [
    "calls says nothing of tasks.get",
    "types says Gone, which is not there",
    "permissions says nothing of ui.copy",
    "permissions says ui.gone, which is not there",
    'tasks.addNote, params: text says "Maximum 500", which rules.json does not',
    "tasks.create, params says nothing of title",
    "tasks.create, errors says nothing of busy",
    "Owner says nothing of agent",
    "TaskCard says nothing of title",
    "the error denied does not say what it is and what to do",
  ].sort());
});

test("a limit is told with the number and the unit of the rules", () => {
  const words = wordsFor();
  words.calls["tasks.create"].params.title = "Título. Máximo 500 caracteres.";
  words.calls["docs.update"].params.text = "Texto. Máximo 500 KB.";
  assert.deepEqual(amissIn(api, rules, words), []);
});

test("a limit goes out unless the text already tells that very number", () => {
  const titled = (title) => {
    const words = wordsFor();
    words.calls["tasks.create"].params.title = title;
    const [, card] = referenceOf({ ...sources, words, code: "en" }).pages.get("api-tasks").split("\n## tasks.create\n");
    return /\| `title` \|.*\|/.exec(card)[0];
  };
  assert.match(titled("Not 5000 nor 1500."), /Maximum: 500 characters\./);
  assert.doesNotMatch(titled("At most 500."), /Maximum/);
});

test("every call has its card, with its permission, its example and its limits", () => {
  const pages = [...drawn.pages.values()].join("\n");
  for (const call of api.calls.keys()) assert.equal(pages.split(`\n## ${call}\n`).length, 2, call);
  const [, card] = drawn.pages.get("api-tasks").split("\n## tasks.create\n");
  const [create] = card.split("\n## ");
  assert.match(create, /\*\*Permission:\*\* `tasks\.write` \(medium\) · \*\*Since:\*\* API 1\.0 \(Tisty 1\.61\.0\)/);
  assert.match(create, /\| `title` \| `string` \| Yes \| The title\. Maximum: 500 characters\. \|/);
  assert.match(create, /\| Frequency \| 20 calls every 10 seconds \|/);
  assert.match(drawn.pages.get("api-documents"), /`docs\.read` \(minimal\) or `docs\.private` \(risky\)/);
  assert.match(drawn.pages.get("api-events"), /Tisty makes this call\. The plugin receives it with `onCommands`/);
});

test("what is replaced says so in its card, in its permission and in the list of what changed, with links to what to use", () => {
  const deprecated = {
    calls: { "tasks.get": { since: "1.1", instead: "tasks.list and docs.get, with try" } },
    permissions: { "links.read": { since: "1.1", instead: "docs.read" } },
  };
  const { pages, marks } = referenceOf({ ...sources, rules: { ...rules, deprecated }, words: wordsFor(), code: "es" });
  const [, card] = pages.get("api-tareas").split("\n## tasks.get\n");
  assert.match(card, /^\n\*\*Sigue funcionando en todo Tisty 1, y desde la API 1\.1 puedes usar \[`tasks\.list`\]\(#taskslist\), \[`docs\.get`\]\(api-documentos\.md#docsget\) en su lugar\.\*\*\n/);
  assert.match(marks.permissions, /Allows links\.read\. Sigue funcionando en todo Tisty 1, y desde la API 1\.1 existe `docs\.read` para usar en su lugar\./);
  assert.ok(marks.replaced.includes("| [`tasks.get`](api-tareas.md#tasksget) | [`tasks.list`](api-tareas.md#taskslist), [`docs.get`](api-documentos.md#docsget) |"));
  assert.ok(marks.replaced.includes("| `links.read` | `docs.read` |"));
  const lost = { calls: { "tasks.get": { since: "1.1", instead: "tasks.burn" } }, permissions: {} };
  assert.throws(() => referenceOf({ ...sources, rules: { ...rules, deprecated: lost }, words: wordsFor(), code: "en" }), /names tasks\.burn to use instead/);
  const none = { calls: {}, permissions: {} };
  assert.equal(referenceOf({ ...sources, rules: { ...rules, deprecated: none }, words: wordsFor(), code: "en" }).marks.replaced, "Nothing is replaced.");
});

test("the topics hold every area once, every limit is told, and every call Tisty makes has its handler", () => {
  const areas = TOPICS.flatMap((one) => one.areas);
  assert.equal(new Set(areas).size, areas.length);
  // While words wait for a later API there may be more than this one asks for, and the test of the next one holds them.
  const waiting = Object.values(written).some((words) => waitsFor(words, rules.api));
  const held = (told, wanted) => (waiting ? assert.deepEqual(wanted.filter((one) => !told.includes(one)), []) : assert.deepEqual(told.toSorted(), wanted.toSorted()));
  held(areas, [...new Set([...api.calls.keys()].map(areaOf))]);
  held([...handlers.keys()], [...api.calls].filter(([, { by }]) => by === "tisty").map(([call]) => call));
  held(Object.keys(LIMITS), [...limitsIn(Object.values(rules.calls))]);
  for (const { en, es } of [LABELS, LIMITS].flatMap(Object.values)) assert.ok(en && es);
});

test("a topic with no call yet has no page and no row", () => {
  const called = [...api.calls.keys()].map(areaOf);
  for (const { page } of TOPICS.filter(({ areas }) => !areas.some((area) => called.includes(area)))) {
    assert.equal(drawn.pages.has(page.en), false, page.en);
    assert.ok(!drawn.marks.groups.includes(`](${page.en}.md)`), page.en);
  }
});

test("the guide skips the entry of a topic with no call, and still waits for any other page", () => {
  const history = { en: "api-history", es: "api-historial" };
  const stray = { en: "nowhere", es: "ninguna" };
  const mistold = { en: "api-history", es: "api-otra" };
  const guide = { parts: [{ title: {}, pages: [history, stray] }] };
  assert.deepEqual(withoutSilentTopics(guide, api).parts[0].pages, [stray]);
  assert.deepEqual(laidOut(withoutSilentTopics(guide, api), { en: [], es: [] }).waiting, ["en/nowhere.md", "es/ninguna.md"]);
  assert.deepEqual(withoutSilentTopics({ parts: [{ pages: [mistold] }] }, api).parts[0].pages, [mistold]);
  const calls = new Map([...api.calls, ["history.list", {}]]);
  assert.deepEqual(withoutSilentTopics(guide, { calls }).parts[0].pages, [history, stray]);
});

test("what waits for a later version is left out until that version, then told as any other", () => {
  const words = {
    calls: { "a.old": { notes: [{ since: "1.1.0", said: "Noted." }], params: { since: "Since when.", more: { since: "1.1.0", said: "More." } } }, "a.new": { since: "1.1.0", does: "New." } },
    errors: { late: { since: "1.10.0", is: "Late.", do: "Wait." } },
  };
  assert.deepEqual(wordsAsOf(words, "1.0.0"), { calls: { "a.old": { notes: [], params: { since: "Since when." } } }, errors: {} });
  assert.deepEqual(wordsAsOf(words, "1.1.0"), { calls: { "a.old": { notes: ["Noted."], params: { since: "Since when.", more: "More." } }, "a.new": { since: "1.1.0", does: "New." } }, errors: {} });
  assert.deepEqual(wordsAsOf({ notes: [{ since: "1.1", said: "Short." }] }, "1.0.0"), { notes: [] });
  assert.deepEqual(wordsAsOf({ notes: [{ since: "1.1", said: "Short." }] }, "1.1.0"), { notes: ["Short."] });
  assert.deepEqual([waitsFor(words, "1.0.0"), waitsFor(words, "1.2.0"), waitsFor(words, "1.10.0")], [true, true, false]);
});

test("a text that changes is told as today until its version, then as the later one", () => {
  const changing = (since, said) => ({ said: "Today.", later: { since, said } });
  const words = { calls: { "a.old": { does: changing("1.1.0", "Later."), notes: [changing("1.1.0", "Then.")] } } };
  assert.deepEqual(wordsAsOf(words, "1.0.0"), { calls: { "a.old": { does: "Today.", notes: ["Today."] } } });
  assert.deepEqual(wordsAsOf(words, "1.1.0"), { calls: { "a.old": { does: "Later.", notes: ["Then."] } } });
  assert.deepEqual([waitsFor(words, "1.0.0"), waitsFor(words, "1.1.0")], [true, false]);
  const added = { since: "1.1.0", said: "New.", later: { since: "1.2.0", said: "Newer." } };
  assert.deepEqual(["1.0.0", "1.1.0", "1.2.0"].map((version) => wordsAsOf({ is: added }, version).is), [undefined, "New.", "Newer."]);
  assert.throws(() => wordsAsOf(changing("1.1.0"), "1.0.0"), /what "Today\." becomes later needs its since and its said/);
  assert.throws(() => wordsAsOf(changing(undefined, "Later."), "1.1.0"), /needs its since and its said/);
  for (const later of ["Later.", null]) assert.throws(() => wordsAsOf({ notes: [{ said: "Today.", later }] }, "1.1.0"), /needs its since and its said/);
  assert.throws(() => wordsAsOf({ since: "1.1.0", said: "New.", later: {} }, "1.0.0"), /needs its since and its said/);
});

test("what a version no longer declares is told until that version, then left out", () => {
  const words = { calls: { "a.old": { errors: { busy: { until: "1.1.0", said: "Busy." }, denied: "Denied." } } } };
  assert.deepEqual(wordsAsOf(words, "1.0.0"), { calls: { "a.old": { errors: { busy: "Busy.", denied: "Denied." } } } });
  assert.deepEqual(wordsAsOf(words, "1.1.0"), { calls: { "a.old": { errors: { denied: "Denied." } } } });
  assert.deepEqual([waitsFor(words, "1.0.0"), waitsFor(words, "1.1.0")], [true, false]);
});

test("a call with no wait in the rules is told as its words say, and only that one may", () => {
  const unbounded = structuredClone(rules);
  delete unbounded.calls["docs.get"].limits.timeoutMs;
  const words = wordsFor();
  words.calls["docs.get"].waits = "Ten minutes, unless the person is asked.";
  assert.deepEqual(amissIn(api, unbounded, words), []);
  const [, card] = referenceOf({ ...sources, rules: unbounded, words, code: "en" }).pages.get("api-documents").split("\n## docs.get\n");
  assert.match(card.split("\n## ")[0], /\| Response time \| Ten minutes, unless the person is asked\. \|/);
  assert.deepEqual(amissIn(api, rules, words), ["docs.get says how long it waits, which rules.json already does"]);
});

test("what waits for the next API says what that one declares", { skip: !Object.values(written).some((words) => waitsFor(words, rules.api)) && "nothing waits" }, () => {
  const folder = mkdtempSync(join(tmpdir(), "tisty-reference-next-"));
  try {
    const wrote = spawnSync(process.execPath, [join(root, "scripts", "plugin-kit.mjs"), "--next", folder], { cwd: root, encoding: "utf8" });
    assert.equal(wrote.status, 0, wrote.stderr);
    const read = (name) => readFileSync(join(folder, name), "utf8");
    const next = declaredIn(read(`types/${JSON.parse(read("kit.json")).api.split(".", 2).join(".")}.d.ts`));
    const held = JSON.parse(read("rules.json"));
    for (const [code, words] of Object.entries(written)) assert.deepEqual(amissAhead(next, held, words), [], code);

    const [call] = Object.keys(written.en.calls).filter((one) => waitsFor(written.en.calls[one], rules.api));
    const { params, ...rest } = written.en.calls[call];
    const off = { ...written.en, calls: { [call]: { ...rest, params: { ...params, gone: "Gone." } } }, types: {} };
    assert.deepEqual(amissAhead(next, held, off), [`${call}, params says gone, which is not there`]);

    const marked = [...next.calls].filter(([one]) => waitsFor(written.en.calls[one] ?? {}, rules.api));
    const areas = TOPICS.flatMap((one) => one.areas);
    assert.deepEqual(marked.map(([one]) => areaOf(one)).filter((area) => !areas.includes(area)), []);
    assert.deepEqual(areas.filter((area) => ![...next.calls.keys()].map(areaOf).includes(area)), []);
    assert.deepEqual([...limitsIn(marked.map(([one]) => held.calls[one]))].filter((one) => !LIMITS[one]), []);
    const limits = limitsIn(Object.values(held.calls));
    assert.deepEqual(Object.keys(LIMITS).filter((one) => !limits.has(one)), []);
    assert.deepEqual(marked.filter(([one, { by }]) => by === "tisty" && !handlers.has(one)), []);
    assert.deepEqual([...handlers.keys()].filter((one) => next.calls.get(one)?.by !== "tisty"), []);
  } finally {
    rmSync(folder, { recursive: true, force: true });
  }
});

test("each example holds against the types of the SDK", () => {
  const sdk = join(root, "npm", "create-plugin", "template", "sdk").replaceAll("\\", "/");
  const folder = mkdtempSync(join(root, "app", "scripts", ".examples-"));
  try {
    const examples = [...drawn.pages].flatMap(([page, text]) => [...text.matchAll(/```ts\n([\s\S]*?)```/g)].map(([, code], at) => [`${page}-${at}.ts`, code]));
    assert.equal(examples.length, api.calls.size);
    const names = "draw drawCard drawCanvas drawBoard drawSheet refresh showFiles countWords pictureOf";
    const helpers = names.split(" ").map((name) => `declare function ${name}(...args: readonly unknown[]): ${name === "pictureOf" ? "string" : "void"};`).join("\n");
    const files = examples.map(([name, code]) => {
      const path = join(folder, name);
      writeFileSync(path, `import { call, decline, onAsked, onCommands } from "${sdk}/bridge.ts";\n${helpers}\n${code}\nexport {};\n`);
      return path;
    });
    const program = ts.createProgram(files, {
      strict: true,
      noEmit: true,
      skipLibCheck: true,
      allowImportingTsExtensions: true,
      target: ts.ScriptTarget.ESNext,
      module: ts.ModuleKind.ESNext,
      moduleResolution: ts.ModuleResolutionKind.Bundler,
      lib: ["lib.esnext.d.ts", "lib.dom.d.ts", "lib.dom.iterable.d.ts"],
      types: [],
      paths: { "tisty-api": [`${sdk}/api.d.ts`] },
    });
    const wrong = ts.getPreEmitDiagnostics(program).map(({ file, messageText }) => `${file?.fileName.split("/").at(-1)}: ${ts.flattenDiagnosticMessageText(messageText, " ")}`);
    assert.deepEqual(wrong, []);
  } finally {
    rmSync(folder, { recursive: true });
  }
});

test("a value is written as TypeScript writes it", () => {
  assert.equal(coded({ id: "a", "content-type": [1, null] }), '{ id: "a", "content-type": [1, null] }');
  assert.equal(coded({}), "{}");
  assert.equal(coded({ text: "x".repeat(80) }), `{\n  text: "${"x".repeat(80)}",\n}`);
});

test("a mark of a page is filled, and one of nothing stops the guide", () => {
  assert.equal(markedWith("a\n<!-- reference:errors -->\nb", { errors: "| x |" }), "a\n| x |\nb");
  const stand = "See [`rules.json`](https://github.com/rgment-dev/Tisty/blob/main/rules.json).";
  assert.equal(markedWith(`<!-- reference:errors -->\n\n${stand}\n\n## Next`, { errors: "| x |" }), "| x |\n\n## Next");
  assert.equal(markedWith("<!-- reference:errors -->\n\nAnother paragraph.\n", { errors: "| x |" }), "| x |\n\nAnother paragraph.\n");
  assert.throws(() => markedWith("<!-- reference:other -->", {}), /nothing to put/);
  assert.deepEqual([...handlersIn("// ping\nonAsked();\n\n// share.check\nrun();\n")], [["ping", "onAsked();"], ["share.check", "run();"]]);
});
