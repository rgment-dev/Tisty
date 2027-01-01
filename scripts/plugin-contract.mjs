const HEAD = "// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.";
const CONTRACT_HEAD = "// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.";
const LONGEST_LINE = 100;
const LONGEST_PROSE = 80;

const refName = (ref) => ref.split("/").at(-1);

const wrapped = (text, most) => {
  const lines = [];
  for (const word of text.split(" ")) {
    const last = lines.at(-1);
    if (last !== undefined && `${last} ${word}`.length <= most) lines[lines.length - 1] = `${last} ${word}`;
    else lines.push(word);
  }
  return lines;
};

const goingIn = (schema) => {
  const going = schema?.["x-tisty-deprecated"];
  return going ? `Since ${going.since}: use ${going.instead}.` : "";
};

const comment = (text, pad = "", schema = undefined) => {
  const going = goingIn(schema);
  if (!text && !going) return "";
  const one = `${pad}/** ${text || `@deprecated ${going}`} */`;
  if ((!text || !going) && one.length <= LONGEST_LINE) return `${one}\n`;
  const lines = [text, going && `@deprecated ${going}`].filter(Boolean).flatMap((said) => wrapped(said, LONGEST_LINE - pad.length - 3));
  return `${pad}/**\n${lines.map((line) => `${pad} * ${line}\n`).join("")}${pad} */\n`;
};

const PLAIN = { string: "string", integer: "number", number: "number", boolean: "boolean", null: "null" };

const ANYTHING = new Set(["description", "title", "default"]);

export function typeOf(schema, at) {
  if (schema === true || Object.keys(schema).every((one) => ANYTHING.has(one))) return "unknown";
  if (schema.$ref) return refName(schema.$ref);
  if (schema.allOf) return schema.allOf.map((one) => typeOf(one, at)).join(" & ");
  if (schema.enum) return schema.enum.map((one) => JSON.stringify(one)).join(" | ");
  if (schema.const !== undefined) return JSON.stringify(schema.const);
  const union = schema.anyOf ?? schema.oneOf;
  if (union) return union.map((one) => (one.allOf?.length > 1 ? `(${typeOf(one, at)})` : typeOf(one, at))).join(" | ");
  const kinds = [schema.type].flat();
  return kinds
    .map((kind) => {
      if (kind === "array" && Array.isArray(schema.items))
        return `readonly [${schema.items.map((one) => typeOf(one, at)).join(", ")}]`;
      if (kind === "array" && schema.items) {
        const inner = typeOf(schema.items, at);
        const { minItems, maxItems } = schema;
        if (minItems > 0 && minItems === maxItems) return `readonly [${Array(minItems).fill(inner).join(", ")}]`;
        // As many as it says at least, and room for the ones a later version adds.
        if (minItems > 1 && maxItems === undefined) return `readonly [${Array(minItems).fill(inner).join(", ")}, ...${inner}[]]`;
        return `readonly ${/ /.test(inner) ? `(${inner})` : inner}[]`;
      }
      if (kind === "object" && !schema.properties && schema.additionalProperties)
        return `Readonly<Record<string, ${typeOf(schema.additionalProperties, at)}>>`;
      if (!PLAIN[kind]) throw new Error(`${at} has a type this does not write: ${JSON.stringify(schema)}`);
      return PLAIN[kind];
    })
    .join(" | ");
}

const shapesOf = (schema) => schema.anyOf ?? schema.oneOf;

function named(schema) {
  const required = new Set(schema.required ?? []);
  return Object.entries(schema.properties ?? {})
    .map(([name, one]) => ({ name, one, needed: required.has(name) }))
    .sort((a, b) => Number(b.needed) - Number(a.needed));
}

const key = (name) => (/^[A-Za-z_$][\w$]*$/.test(name) ? name : JSON.stringify(name));

function fields(schema, at, pad, absent = []) {
  const said = named(schema).map(
    ({ name, one, needed }) =>
      `${comment(one.description, pad, one)}${pad}readonly ${key(name)}${needed ? "" : "?"}: ${typeOf(one, `${at}.${name}`)};\n`,
  );
  return [...said, ...absent.map((name) => `${pad}readonly ${key(name)}?: never;\n`)].join("");
}

function declared(name, schema) {
  const text = comment(schema.description, "", schema);
  const shapes = shapesOf(schema);
  if (shapes?.every((one) => one.const !== undefined)) {
    const or = shapes.length > 1 ? "| " : "";
    const words = shapes.map((one) => `${comment(one.description, "  ", one)}  ${or}${JSON.stringify(one.const)}`);
    return `${text}export type ${name} =\n${words.join("\n")};\n`;
  }
  if (!shapes) {
    if (schema.type === "object" && !schema.properties) {
      const held = schema.additionalProperties ? typeOf(schema, name) : "Record<string, never>";
      return `${text}export type ${name} = ${held};\n`;
    }
    if (schema.type !== "object") {
      const line = `export type ${name} = ${typeOf(schema, name)};`;
      if (!schema.enum || line.length <= LONGEST_LINE) return `${text}${line}\n`;
      return `${text}export type ${name} =\n${schema.enum.map((one) => `  | ${JSON.stringify(one)}`).join("\n")};\n`;
    }
    return `${text}export interface ${name} {\n${fields(schema, name, "  ")}}\n`;
  }
  if (!shapes.every((one) => one.properties)) throw new Error(`${name} has a word that says nothing of itself`);
  const every = [...new Set(shapes.flatMap((one) => Object.keys(one.properties ?? {})))];
  const each = shapes.map((one) => {
    const absent = every.filter((field) => !(field in (one.properties ?? {})));
    return `${comment(one.description, "  ", one)}  | {\n${fields(one, name, "      ", absent)}    }`;
  });
  return `${text}export type ${name} =\n${each.join("\n")};\n`;
}

const permissionsOf = (method) => {
  const { needs, of, also = [], may = [] } = method["x-tisty-permissions"];
  const each = (some, by) => some.map(({ id, risk }) => `\`${id}\` (${risk})`).join(by);
  const besides = also.length > 0 ? `, and also ${each(also, " and ")}` : "";
  const partly = may.length > 0 ? `. Part of it needs ${each(may, " and ")} too` : "";
  if (of.length === 0) return `No permission${partly}.`;
  return `Permission ${each(of, needs === "any" ? " or " : " and ")}${besides}${partly}.`;
};

const byPlugin = (method) => method["x-implemented-by"].includes("plugin");

const wordsIn = (code) => new Set(code.replace(/\/\*[\s\S]*?\*\/|"[^"\n]*"/g, "").match(/\w+/g));

function taken(code, from) {
  const used = wordsIn(code);
  return Object.entries(from)
    .map(([file, names]) => {
      const all = names.filter((name) => used.has(name));
      if (all.length === 0) return "";
      const flat = `import type { ${all.join(", ")} } from "./${file}";\n`;
      return flat.length <= LONGEST_LINE + 1 ? flat : `import type {\n${all.map((name) => `  ${name},\n`).join("")}} from "./${file}";\n`;
    })
    .join("");
}

const APART = {
  "cards.ts": /^(docs|links|tasks)\./,
  "hookCards.ts": /^agents\.\w*Hook/,
  "agentCards.ts": /^agents\./,
  "fileCards.ts": /^(files|mirror|network|places)\./,
  "historyCards.ts": /^(activity|drafts|history|processes|reviews)\./,
  "pageCards.ts": /^(block|card|command|look|tree|ui)\./,
};

// The first that takes a call has it, so the last takes what is of no other.
const FAMILIES = {
  AgentMethods: /^agents\./,
  WorkspaceMethods: /^(docs|links|tasks)\./,
  PageMethods: /^(block|card|command|look|sheet|tree|ui)\./,
  OutsideMethods: /^(files|linked|mirror|network|places|processes)\./,
  HistoryMethods: /^(activity|drafts|history|reviews)\./,
  AppMethods: /./,
};

// What the window and a page tell each other, apart from what is asked of the workspace.
const OF_PAGES = /^(Block|Card|Command|Folder|Look|Sheet|Tree|Ui|View)\w*Args$/;

const namesIn = (value) => {
  if (value === null || typeof value !== "object") return [];
  return Object.entries(value).flatMap(([at, one]) =>
    at === "$ref" && one.startsWith("#/components/schemas/") ? [refName(one)] : namesIn(one),
  );
};

/** The shapes only those calls use. */
function onlyOf(calls, { methods, components: { schemas } }) {
  const reached = { inside: new Set(), outside: new Set() };
  const walk = (value, seen) => {
    for (const name of namesIn(value).filter((one) => !seen.has(one))) walk(schemas[name], seen.add(name));
  };
  for (const { name, result, "x-tisty-args": args } of methods)
    walk([result, args], calls.test(name) ? reached.inside : reached.outside);
  return new Set([...reached.inside].filter((name) => !reached.outside.has(name)));
}

/** The types of the contract: what is sent, what is told of the workspace, of hooks and of Agents, what the rest share,
 * and the calls in one piece, as the kit carries them. */
export function typesOf(contract) {
  const { shapes, file } = typesUnder(contract);
  const asked = contract.methods.filter((one) => !byPlugin(one));
  const pieces = [refusalsOf(contract), mapOf("TistyMethods", asked), answersOf(contract), callOf(contract)];
  return { ...shapes, "contract.ts": file(pieces.filter(Boolean).join("\n")) };
}

/** The same types in the files the package keeps them in: the calls by family, which contract.ts puts together. */
export function sourcesOf(contract) {
  const { shapes, file } = typesUnder(contract);
  const asked = contract.methods.filter((one) => !byPlugin(one));
  const familyOf = ({ name }) => Object.keys(FAMILIES).find((family) => FAMILIES[family].test(name));
  const fileOf = (family) => family.charAt(0).toLowerCase() + family.slice(1);
  const families = Object.keys(FAMILIES).filter((family) => asked.some((one) => familyOf(one) === family));
  const parts = families.map((family) => [`${fileOf(family)}.ts`, file(mapOf(family, asked.filter((one) => familyOf(one) === family)))]);
  const whole = `export type { PluginMethods } from "./pluginMethods";
export type { RefusalData } from "./refusals";

export interface TistyMethods
  extends ${families.join(",\n    ")} {}

${callOf(contract)}`;
  return {
    ...shapes,
    ...Object.fromEntries(parts),
    "pluginMethods.ts": file(answersOf(contract)),
    "refusals.ts": file(refusalsOf(contract)),
    "contract.ts": file(whole, Object.fromEntries(families.map((family) => [fileOf(family), [family]]))),
  };
}

/** The files of what the calls are made of, and how a file over them is written. */
function typesUnder(contract) {
  const all = Object.entries(contract.components.schemas).sort(([a], [b]) => (a < b ? -1 : 1));
  const greeting = contract["x-tisty-hello"];
  const isArgs = ([name]) => name.endsWith("Args") || (greeting && name === refName(greeting.$ref));
  const sent = all.filter(isArgs);
  const placed = new Set();
  const apart = Object.entries(APART).map(([file, calls]) => {
    const own = onlyOf(calls, contract);
    const some = all.filter((one) => !isArgs(one) && own.has(one[0]) && !placed.has(one[0]));
    for (const [name] of some) placed.add(name);
    return [file, some];
  });
  const shared = all.filter((one) => !isArgs(one) && !apart.some(([, some]) => some.includes(one)));
  const code = (some) => some.map(([name, schema]) => declared(name, schema)).join("\n");
  const named = (some) => some.map(([name]) => name).sort(byName);
  const file = (body, from) => {
    const imports = taken(body, from);
    return `${HEAD}\n${imports}${imports && "\n"}${body}`;
  };
  const kept = {
    "args.ts": sent.filter(([name]) => !OF_PAGES.test(name)),
    "pageArgs.ts": sent.filter(([name]) => OF_PAGES.test(name)),
    ...Object.fromEntries(apart),
    "shapes.ts": shared,
  };
  const names = Object.entries(kept).map(([name, some]) => [name.replace(".ts", ""), named(some)]);
  const from = (own, besides = {}) =>
    Object.fromEntries([...names, ...Object.entries(besides)].filter(([name]) => `${name}.ts` !== own).sort(([a], [b]) => (a < b ? -1 : 1)));
  const files = Object.entries(kept).map(([name, some]) => [name, file(code(some), from(name))]);
  return { shapes: Object.fromEntries(files.filter(([, text]) => /^export /m.test(text))), file: (body, besides) => file(body, from("", besides)) };
}

const entryOf = (one) => {
  const said = `${one.summary} ${one.description} ${permissionsOf(one)} Since ${one["x-tisty-since"]}.`;
  const value = typeOf(one.result.schema, one.name);
  const args = refName(one["x-tisty-args"].$ref);
  const flat = `  ${key(one.name)}: { args: ${args}; value: ${value} };`;
  const whole = `  ${key(one.name)}: {\n    args: ${args};\n    value: ${value};\n  };`;
  return `${comment(said, "  ", one)}${flat.length <= LONGEST_LINE ? flat : whole}\n`;
};

const mapOf = (name, all) => (all.length > 0 ? `export interface ${name} {\n${all.map(entryOf).join("")}}\n` : "");

const answersOf = ({ methods }) => mapOf("PluginMethods", methods.filter(byPlugin));

function refusalsOf(contract) {
  const data = Object.entries(contract["x-tisty-error-data"]).map(([word, schema]) => `  readonly ${/^\w+$/.test(word) ? word : JSON.stringify(word)}: ${typeOf(schema, word)};\n`);
  return data.length > 0 ? `export interface RefusalData {\n${data.join("")}}\n` : "";
}

// An editor strikes out a call by its own signature, never by the entry of `TistyMethods` its name picks.
function callOf({ methods }) {
  const going = methods.filter((one) => one["x-tisty-deprecated"] && !byPlugin(one));
  const each = going.map((one) => {
    const [args, value] = [refName(one["x-tisty-args"].$ref), typeOf(one.result.schema, one.name)];
    return `${comment("", "  ", one)}  (method: ${JSON.stringify(one.name)}, args: ${args}): Promise<${value}>;\n`;
  });
  return `/** How a plugin calls Tisty: what something newer takes the place of is marked, and keeps working in every Tisty 1. */
export interface TistyCall {
${each.join("")}  <M extends keyof TistyMethods>(
    method: M,
    args: TistyMethods[M]["args"],
  ): Promise<TistyMethods[M]["value"]>;
}
`;
}

const cell = (text) => String(text).replaceAll("|", "\\|");

const table = (head, rows) =>
  [`| ${head.join(" | ")} |`, `| ${head.map(() => ":--").join(" | ")} |`, ...rows.map((row) => `| ${row.map(cell).join(" | ")} |`)].join("\n");

const limitOf = (schema) => {
  if (schema.maxLength !== undefined) return `${schema.minLength ?? 0} to ${schema.maxLength.toLocaleString("en")} characters`;
  if (schema.maxItems !== undefined) {
    const each = schema.items?.maxLength ? `, each ${limitOf(schema.items)}` : "";
    return `up to ${schema.maxItems.toLocaleString("en")}${each}`;
  }
  return "";
};

function answered(schema, contract, before = "") {
  const ref = schema.$ref ?? schema.allOf?.[0]?.$ref;
  const whole = ref ? contract.components.schemas[refName(ref)] : schema;
  return named(whole).flatMap(({ name, one }) => {
    const at = `${before}${name}`;
    const inner = answered(one, contract, `${at}.`);
    const type = inner.length > 0 ? "object" : typeOf(one, at);
    return [[`\`${at}\``, `\`${type}\``, [goingIn(one) && `**It keeps working in every Tisty 1.** ${goingIn(one)}`, one.description].filter(Boolean).join(" ")], ...inner];
  });
}

const LANGUAGES = { en: "English", es: "Español", fr: "Français" };

export function numbersOf(contract) {
  const numbers = Object.entries(contract.components.errors)
    .sort(([a], [b]) => (a < b ? -1 : 1))
    .map(([word, { code }]) => `  ${/^\w+$/.test(word) ? word : JSON.stringify(word)}: ${code},\n`);
  const [major, minor] = contract.info.version.split(".");
  return `${CONTRACT_HEAD}
import type { Refusal } from "tisty-api";

export const API_VERSION = "${major}.${minor}";

export const NUMBERS: Readonly<Record<Refusal, number>> = {
${numbers.join("")}};

export const LIMITS = {
${Object.entries(contract["x-tisty-limits"])
  .map(([name, most]) => `  ${name}: ${most.toLocaleString("en").replaceAll(",", "_")},\n`)
  .join("")}} as const;
`;
}

const bare = (code) => code.replace(/\/\*[\s\S]*?\*\//g, "").replace(/\s+/g, " ").trim();

function declaredIn(files) {
  const parts = Object.values(files).flatMap((code) => code.split(/\n\n(?=\/\*\*|export )/));
  const said = parts.map((one) => [one.match(/^export (?:interface|type) (\w+)/m)?.[1], `${one.trim()}\n`]);
  return new Map(said.filter(([name]) => name));
}

const membersOf = (code) => {
  const body = code.slice(code.indexOf("{\n") + 2, code.lastIndexOf("}"));
  return body.split(/(?<=;\n)(?= {2}(?:\/\*\*|readonly |"))/).filter((one) => one.trim());
};

const memberName = (code) => bare(code).match(/^(?:readonly )?"?([^"?:]+)"?\??:/)?.[1];

/** The area of the calls each shape is of, for those that only one area uses. */
function areasOf({ methods, components: { schemas } }) {
  const areas = {};
  const walk = (value, area) => {
    for (const name of namesIn(value)) {
      areas[name] ??= new Set();
      if (areas[name].has(area)) continue;
      areas[name].add(area);
      walk(schemas[name], area);
    }
  };
  for (const { name, result, "x-tisty-args": args } of methods) walk([result, args], name.split(".")[0]);
  return (name) => (areas[name]?.size === 1 ? [...areas[name]][0] : "shared");
}

/** The shapes the minor before has that say something else now, with those that hold one of them however deep. */
function changedIn(was, is) {
  const changed = new Set([...is].filter(([name, code]) => was.has(name) && bare(was.get(name)) !== bare(code)).map(([name]) => name));
  for (let before = -1; before !== changed.size; ) {
    before = changed.size;
    for (const [name, code] of is) if (was.has(name) && mentions(code, changed)) changed.add(name);
  }
  return changed;
}

const mentions = (code, names) => [...wordsIn(bare(code))].some((one) => names.has(one));

// As the formatter sorts what is imported.
// As Biome sorts what is imported: by letter, and a capital before its small one.
const byName = (a, b) => {
  const at = [...a].findIndex((letter, n) => letter !== b[n]);
  if (at < 0) return -1;
  const [one = "", other = ""] = [a[at], b[at]];
  const [small, less] = [one.toLowerCase(), other.toLowerCase()];
  return (small === less ? one < other : small < less) ? -1 : 1;
};

// Laid out as the window's formatter would, which reads these files too.
function overBefore(name, but) {
  const head = `export interface ${name}`;
  if (but.length === 0) return `${head} extends Before.${name}`;
  const names = but.map((one) => JSON.stringify(one));
  const flat = `extends Omit<Before.${name}, ${names.join(" | ")}>`;
  const fits = (line) => line.length + " {".length <= LONGEST_LINE;
  if (fits(`${head} ${flat}`)) return `${head} ${flat}`;
  if (fits(`  ${flat}`)) return `${head}\n  ${flat}`;
  const union = `    ${names.join(" | ")}`;
  const rest = union.length <= LONGEST_LINE ? union : names.map((one) => `    | ${one}`).join("\n");
  return `${head}\n  extends Omit<\n    Before.${name},\n${rest}\n  >`;
}

function gainedBy(was, is) {
  const gained = [];
  const changed = changedIn(was, is);
  for (const [name, code] of is) {
    if (name === "TistyCall" || (was.has(name) && !changed.has(name))) continue;
    // One that took nothing has no members to keep, so what it gained is all of it.
    const none = bare(was.get(name) ?? "") === `export type ${name} = Record<string, never>;`;
    if (!was.has(name) || none || !/^export interface /m.test(code)) {
      gained.push([name, code]);
      continue;
    }
    const old = new Set(membersOf(was.get(name)).map(bare));
    const all = membersOf(code);
    const fresh = all.filter((one) => !old.has(bare(one)));
    // Left as it was, one that names a shape that changed would still name the old one.
    const again = all.filter((one) => old.has(bare(one)) && mentions(one, changed));
    const told = [...fresh, ...again];
    const stay = new Set(all.filter((one) => !told.includes(one)).map(bare));
    const but = [...old].filter((one) => !stay.has(one)).map(memberName);
    const names = new Set(told.map(memberName));
    if (but.some((one) => !names.has(one))) throw new Error(`${name} no longer says what the minor before it does`);
    gained.push([name, `${overBefore(name, but.sort())} {\n${told.join("")}}\n`]);
  }
  return gained;
}

const WHOLE = new Set(["PluginMethods", "Refusal", "RefusalData", "TistyMethods"]);

/** What one minor says that the one before does not, over the types of that one and by area: a shape that only gained is the old one and what it gained. */
export function gainedOf(before, contract) {
  const was = declaredIn(typesOf(before));
  const gained = gainedBy(was, declaredIn(typesOf(contract)));
  const own = new Set(gained.map(([name]) => name));
  const areaOf = areasOf(contract);
  const files = {};
  for (const one of gained) {
    const file = WHOLE.has(one[0]) ? "calls" : areaOf(one[0]);
    files[file] = [...(files[file] ?? []), one];
  }
  const old = [...was.keys()].filter((name) => !own.has(name)).sort(byName);
  const written = Object.entries(files).map(([file, some]) => {
    const body = some.map(([, code]) => code).join("\n");
    const words = wordsIn(body);
    const stale = old.find((name) => words.has(name) && [...wordsIn(was.get(name))].some((one) => own.has(one)));
    if (stale) throw new Error(`${stale} is taken as it was, over a shape that changed`);
    const beside = Object.keys(files).filter((one) => one !== file).sort();
    const whole = words.has("Before") ? 'import type * as Before from "tisty-api";\n' : "";
    const imports = whole + taken(body, { "": old }).replace('"./"', '"tisty-api"') + taken(body, Object.fromEntries(beside.map((one) => [one, files[one].map(([name]) => name).sort(byName)])));
    return [`${file}.ts`, `${CONTRACT_HEAD}\n${imports}${imports && "\n"}${body}`];
  });
  // Each by its name, which goes before the one of the API it takes the place of.
  const index = Object.keys(files)
    .sort()
    .map((file) => taken(files[file].map(([name]) => name).join(" "), { [file]: files[file].map(([name]) => name).sort(byName) }).replace(/^import/gm, "export"));
  return { ...Object.fromEntries(written), "index.ts": `${CONTRACT_HEAD}\nexport type * from "tisty-api";\n${index.join("")}` };
}

const doesOf = (one) => (one["x-tisty-asks-the-person"] ? "asks" : one["x-tisty-limits"].timeoutMs === undefined ? "writes" : "reads");

/** What each call that came after the first version does, for the library of a plugin to wait its turn as Tisty has it. Null while there is none. */
export function doingOf(contract) {
  const byArea = {};
  for (const one of contract.methods) {
    if (one["x-tisty-since"] === "1.0" || byPlugin(one)) continue;
    const [area, call] = one.name.split(".");
    byArea[area] = [...(byArea[area] ?? []), [call, doesOf(one)]];
  }
  if (Object.keys(byArea).length === 0) return null;
  const areas = Object.keys(byArea)
    .sort()
    .map((area) => `  ${area}: {\n${byArea[area].sort().map(([call, does]) => `    ${call}: "${does}",\n`).join("")}  },\n`);
  return `${CONTRACT_HEAD}

export type Does = "reads" | "writes" | "asks";

// By area, since a whole name in quotes counts as a call the plugin makes.
const DOES: Readonly<Record<string, Readonly<Record<string, Does>>>> = {
${areas.join("")}};

/** What \`method\` does, or null for one of the first version. */
export const doesOf = (method: string): Does | null => {
  const [area = "", call = ""] = method.split(".");
  return DOES[area]?.[call] ?? null;
};
`;
}

/** The calls later than the first version that Tisty already answers, for the window to let through: what opens each, and what it does. */
export function doorsOf(contract) {
  const gained = contract.methods.filter((one) => one["x-tisty-since"] !== "1.0");
  const familyOf = ({ name }) => name.split(".")[0];
  const doorOf = (one) => {
    const { of, also } = one["x-tisty-permissions"];
    if (also) throw new Error(`${one.name} needs one permission besides, and a door only says any of them`);
    const does = doesOf(one);
    const ids = of.map(({ id }) => id);
    const any = `any: [${ids.map((id) => JSON.stringify(id)).join(", ")}]`;
    const flat = `  ${JSON.stringify(one.name)}: { ${any}, does: "${does}" },`;
    if (flat.length <= LONGEST_LINE) return `${flat}\n`;
    const each = ids.map((id) => `      ${JSON.stringify(id)},\n`).join("");
    const list = `    ${any},`.length <= LONGEST_LINE ? any : `any: [\n${each}    ]`;
    return `  ${JSON.stringify(one.name)}: {\n    ${list},\n    does: "${does}",\n  },\n`;
  };
  const lines = [...new Set(gained.map(familyOf))].sort().flatMap((family) => [
    `  // ${family}\n`,
    ...gained
      .filter((one) => familyOf(one) === family && !byPlugin(one) && !one["x-tisty-not-yet"])
      .map(doorOf)
      .sort(),
  ]);
  return `
export interface Door {
  readonly any: readonly string[];
  readonly does: "reads" | "writes" | "asks";
}

export const DOORS: Readonly<Record<string, Door>> = {${lines.length > 0 ? `\n${lines.join("")}` : ""}};
`;
}

/** How long a plugin of Tisty's own waits for each call, so none keeps a list of its own by hand. */
export function waitsOf(contract) {
  const byArea = {};
  for (const { name, ...one } of contract.methods) {
    if (one["x-implemented-by"].includes("plugin") || "timeoutMs" in one["x-tisty-limits"]) continue;
    const [area, call] = name.split(".");
    byArea[area] = [...(byArea[area] ?? []), call];
  }
  const areas = Object.keys(byArea)
    .sort()
    .map((area) => `  ${area}: [\n${byArea[area].sort().map((call) => `    ${JSON.stringify(call)},\n`).join("")}  ],\n`);
  return `${CONTRACT_HEAD}

// Past the turn a call may wait for and the time Tisty then takes to do it.
const LATEST_ANSWER_MS = 35_000;

// Tisty answers these once the person has, or once they are written: given up on, a yes is lost or a write is sent twice.
// By area, since a whole name in quotes counts as a call the plugin makes.
const NEVER_LATE: Readonly<Record<string, readonly string[]>> = {
${areas.join("")}};

/** How long to wait for what \`method\` answers, or null for as long as it takes. */
export const patienceFor = (method: string): number | null => {
  const [area = "", call = ""] = method.split(".");
  return NEVER_LATE[area]?.includes(call) ? null : LATEST_ANSWER_MS;
};
`;
}

export function indexOf(contract) {
  const methods = contract.methods.map((one) => [`[\`${one.name}\`](${one.name}.md)`, one.summary]);
  const parts = [`# ${contract.info.title}`, wrapped(contract.info.description, LONGEST_PROSE).join("\n"), table(["Method", "What it does"], methods)];
  return `${parts.join("\n\n")}\n`;
}

const ON_THE_PERSON =
  "It never runs out of time: Tisty answers once the person has, however long they take. Wait for the answer, since nobody would hear their yes.";
const TIMED = "It can run out of time: past `timeoutMs`, Tisty refuses it with `timeout`.";
const UNTIMED =
  "It never runs out of time: Tisty answers once it is written, or refused, however long that takes. Wait for the answer, since sent again it may be written twice.";

export function pageOf(method, contract, words) {
  const capital = (said) => said[0].toUpperCase() + said.slice(1);
  const { of, also = [], may = [] } = method["x-tisty-permissions"];
  const permissions = [...of, ...also, ...may].flatMap(({ id, risk }) =>
    Object.entries(LANGUAGES).map(([tongue, name]) => {
      const can = words[tongue]?.[`pluginCan${id.split(/[.-]/).map(capital).join("")}`];
      const risky = words[tongue]?.[`pluginClass${capital(risk)}`];
      if (!can || !risky) throw new Error(`${id} has no words in ${tongue}`);
      return [`\`${id}\``, name, can, risky];
    }),
  );
  const limits = Object.entries(method["x-tisty-limits"]).map(([name, most]) => [`\`${name}\``, most.toLocaleString("en")]);
  const args = contract.components.schemas[refName(method["x-tisty-args"].$ref)];
  const shapes = shapesOf(args) ?? [args];
  const asked = shapes.flatMap((shape) =>
    named(shape).map(({ name, one, needed }) => [
      `\`${name}\``,
      `\`${typeOf(one, name)}\``,
      needed ? "yes" : "no",
      limitOf(one),
      [goingIn(one) && `**It keeps working in every Tisty 1.** ${goingIn(one)}`, one.description].filter(Boolean).join(" "),
    ]),
  );
  const asks = method["x-tisty-asks-the-person"] === true;
  const lasts = method["x-tisty-limits"].timeoutMs === undefined;
  const answer = answered(method.result.schema, contract);
  const nothing = method.result.schema.type === "null";
  const one = method.examples[0];
  const call = Object.fromEntries(one.params.map(({ name, value }) => [name, value]));
  const parts = [
    `# ${method.name}`,
    wrapped(`${method.summary} ${method.description}`, LONGEST_PROSE).join("\n"),
    `${permissionsOf(method)} Since API ${method["x-tisty-since"]}.`,
    ...(goingIn(method) ? [`**It keeps working in every Tisty 1.** ${goingIn(method)}`] : []),
    table(["Permission", "Language", "What the person reads", "Risk"], permissions),
    "## Arguments",
    ...(shapes.length > 1 ? ["One of these shapes, never two at once."] : []),
    table(["Name", "Type", "Required", "Limit", "What it is"], asked),
    "## Answer",
    ...(answer.length > 0 ? [table(["Name", "Type", "What it is"], answer)] : [nothing ? "Nothing: it answers `null`." : `One \`${typeOf(method.result.schema, method.name)}\`.`]),
    "## Errors",
    table(
      ["Error", "Code", "When"],
      Object.entries({ ...contract["x-tisty-errors"], ...method["x-tisty-errors"] })
        .filter(([word]) => !lasts || word !== "timeout")
        .map(([word, when]) => [`\`${word}\``, contract.components.errors[word].code, when]),
    ),
    "## Limits",
    ...(byPlugin(method) ? [] : [asks ? wrapped(ON_THE_PERSON, LONGEST_PROSE).join("\n") : lasts ? UNTIMED : TIMED]),
    table(["Limit", "Most"], limits),
    "## Example",
    byPlugin(method) ? `Tisty calls the plugin with:\n\n${"```"}json\n${JSON.stringify(call, null, 2)}\n${"```"}` : `${"```"}ts\n${nothing ? "" : `const ${method.result.name} = `}await call("${method.name}", ${JSON.stringify(call, null, 2)});\n${"```"}`,
    ...(!nothing ? ["It answers:", `${"```"}json\n${JSON.stringify(one.result.value, null, 2)}\n${"```"}`] : []),
  ];
  return `${parts.join("\n\n")}\n`;
}
