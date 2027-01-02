import { readdirSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

const src = join(dirname(fileURLToPath(import.meta.url)), "..", "src");
const files = readdirSync(src).filter((name) => name.endsWith(".ts"));

const code = (name: string): string =>
  readFileSync(join(src, name), "utf8").replace(/\/\*[\s\S]*?\*\/|\/\/.*/g, "");

const declared = new Map(
  files.flatMap((name) =>
    code(name)
      .split(/^(?=export (?:interface|type) \w)/m)
      .flatMap((text) => {
        const named = /^export (?:interface|type) (\w+)/.exec(text)?.[1];
        return named ? [[named, text] as const] : [];
      }),
  ),
);

const wordsIn = (text = "") => [...text.matchAll(/"([^"]+)"/g)].map(([, one]) => one);

/** Each field a type takes with the text of its type, through what it extends, joins or leaves out. */
function fieldsOf(text: string): Map<string, string> {
  const found = new Map<string, string>();
  const add = (name: string, type: string) => found.set(name, `${found.get(name) ?? ""} ${type}`);
  let [outer, field, depth] = ["", "", 0];
  for (const one of text) {
    if (one === "}") depth -= 1;
    if (depth === 0 || (depth === 1 && one === ";")) {
      const [, name, type] = /^\s*(?:readonly )?(\w+)\??:([\s\S]*)$/.exec(field) ?? [];
      if (name) add(name, type);
      field = "";
    } else field += one;
    if (depth === 0 && one !== "{") outer += one;
    if (one === "{") depth += 1;
  }
  const left = [...outer.matchAll(/Omit<\w+,([^>]*)>/g)].flatMap(([, names]) => wordsIn(names));
  for (const [word] of outer.replace(/"[^"]*"/g, "").matchAll(/\w+/g)) {
    const body = declared.get(word)?.replace(/^export (?:interface|type) \w+/, "") ?? "";
    for (const [name, type] of fieldsOf(body)) if (!left.includes(name)) add(name, type);
  }
  return found;
}

/** The values a field takes, through the types its own names. */
const valuesOf = (text: string): string[] => [
  ...wordsIn(text),
  ...[...text.replace(/"[^"]*"/g, "").matchAll(/\w+/g)].flatMap(([word]) =>
    valuesOf(declared.get(word)?.replace(/^export (?:interface|type) \w+/, "") ?? ""),
  ),
];

interface Schema {
  readonly enum?: readonly (string | null)[];
  readonly const?: string;
  readonly properties?: Readonly<Record<string, Schema>>;
  readonly items?: Schema;
  readonly anyOf?: readonly Schema[];
  readonly oneOf?: readonly Schema[];
  readonly allOf?: readonly Schema[];
}

const within = (one: Schema): Schema[] =>
  [one.items ?? [], one.anyOf ?? [], one.oneOf ?? [], one.allOf ?? []].flat();

const readAs = (one: Schema): Record<string, Schema> =>
  Object.assign({ ...one.properties }, ...within(one).map(readAs));

const listed = (one: Schema): string[] =>
  [...(one.enum ?? []), one.const ?? null, ...within(one).flatMap(listed)].filter(
    (each) => each !== null,
  );

const manifest = (): { fields: Schema; words: Record<string, string[]> } =>
  JSON.parse(readFileSync(join(src, "..", "contract", "openrpc.json"), "utf8"))["x-tisty-manifest"];

// Where a plugin starts from: what it calls and answers, its two files and what its pages are sent.
const STARTS =
  /(?:Methods|Changed|Args|Answer|Data)$|^(?:PluginManifest|PluginLocale|TistyCall|Hello|Look|Refusal|BlockDecided|BlockPicture)$/;

describe("the public API", () => {
  it("carries no value a plugin could run, only types", async () => {
    expect(Object.keys(await import("../src/index"))).toEqual([]);
  });

  it("lists what a manifest may say of how a page opens as Tisty reads it", () => {
    const { words } = manifest();
    for (const [type, kind] of [
      ["ViewHeader", "viewHeaders"],
      ["ViewOpening", "viewOpenings"],
      ["AheadMethod", "viewAhead"],
      ["CardAheadMethod", "cardAhead"],
    ]) {
      expect(wordsIn(declared.get(type)).sort(), type).toEqual([...words[kind]].sort());
    }
  });

  it("gives a manifest the fields and the values Tisty reads in it, and no other", () => {
    const { fields, words } = manifest();
    // Read only to be refused with its reason.
    const refused = [
      "contributes.bars.when.filter.folder",
      "contributes.bars.when.filter.head",
      "contributes.bars.when.filter.parent",
      "contributes.cards.ahead.args",
    ];
    // Their words are in a list of the contract and not in its schema.
    const apart: Record<string, string> = {
      platforms: "platforms",
      "permissions.event": "events",
      "permissions.root": "roots",
      "documents.policy.indices": "indices",
      "contributes.settings.kind": "settings",
    };
    const judged: string[] = [];
    const [read, said]: string[][] = [[], []];
    const walk = (path: string, type: string, schema: Schema) => {
      const values = words[apart[path]] ?? listed(schema);
      if (values.length > 0) {
        judged.push(path);
        expect([...new Set(valuesOf(type))].sort(), path).toEqual([...new Set(values)].sort());
      }
      const [own, taken] = [fieldsOf(type), readAs(schema)];
      if (Object.keys(taken).length === 0) return;
      const at = (name: string) => (path ? `${path}.${name}` : name);
      read.push(...Object.keys(taken).map(at));
      said.push(...[...own.keys()].map(at));
      for (const [name, each] of own) if (taken[name]) walk(at(name), each, taken[name]);
    };
    walk("", " PluginManifest", fields);

    expect(said.sort()).toEqual(read.filter((one) => !refused.includes(one)).sort());
    expect(judged).toEqual(expect.arrayContaining(Object.keys(apart)));
  });

  it("takes nothing but its own files", () => {
    for (const name of files) {
      const code = readFileSync(join(src, name), "utf8");
      const from = [...code.matchAll(/from\s+"([^"]+)"/g)].map(([, one]) => one);
      expect(
        from.filter((one) => !one.startsWith("./")),
        name,
      ).toEqual([]);
    }
  });

  it("holds only what a plugin gets to from its calls, its files or its pages", () => {
    const older = [...code("olderNames.ts").matchAll(/^export type (\w+)/gm)].map(([, one]) => one);
    const reached = new Set([...declared.keys()].filter((one) => STARTS.test(one)).concat(older));
    for (const one of reached) {
      for (const [word] of (declared.get(one) ?? "").matchAll(/\w+/g)) {
        if (declared.has(word)) reached.add(word);
      }
    }

    expect([...declared.keys()].filter((one) => !reached.has(one)).sort()).toEqual([]);
  });

  it("writes its names in one style", () => {
    const all = files.map(code).join("\n");
    expect(all.match(/\b\w*[A-Za-z0-9]_[A-Za-z0-9]\w*/g) ?? []).toEqual([]);
    expect(all.match(/"[a-z]+[A-Z]\w*"/g) ?? []).toEqual([]);
  });

  it("declares each name once", () => {
    const names = files.flatMap((name) =>
      [...code(name).matchAll(/^export (?:interface|type) (\w+)/gm)].map(([, one]) => one),
    );
    expect(names.filter((one, at) => names.indexOf(one) !== at)).toEqual([]);
  });

  it("names every file in its index, or in the contract that puts the calls together", () => {
    const index = readFileSync(join(src, "index.ts"), "utf8");
    const contract = readFileSync(join(src, "contract.ts"), "utf8");
    for (const name of files.filter((one) => one !== "index.ts")) {
      const path = `"./${name.replace(/\.ts$/, "")}";`;
      const named = index.includes(`export type * from ${path}`);
      expect(
        named || (/(?:Methods|refusals)\.ts$/.test(name) && contract.includes(path)),
        name,
      ).toBe(true);
    }
  });
});
