import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const read = (...at: string[]) => readFileSync(resolve(process.cwd(), ...at), "utf8");
const BRIDGE = read("../crates/tisty-plugin/src/bridge.rs");
const FOLDER = resolve(process.cwd(), "src/plugins");

const section = (name: string) =>
  BRIDGE.match(new RegExp(`${name}: &\\[[^=]*?= &\\[([\\s\\S]*?)\\n?\\];`))?.[1] ?? "";
// Rust's table of what the window answers by itself, each with the permission that opens it.
const TABLE = [
  ...section("WINDOW_METHODS").matchAll(/\("([a-zA-Z.]+)", (?:"[a-zA-Z.]+"|[A-Z_]+)\)/g),
].map(([, name]) => name);
const constantsIn = (code: string) =>
  new Map(
    [...code.matchAll(/const ([A-Z_]+)(?:: &str)? = "([a-z]+\.[a-zA-Z-]+)"/g)].map(
      ([, name, said]) => [name, said] as const,
    ),
  );
const OF_RUST = new Map([
  ...constantsIn(BRIDGE),
  ...constantsIn(read("../crates/tisty-plugin/src/sheets.rs")),
]);
const OPENED_BY = new Map(
  [
    ...section("WINDOW_METHODS").matchAll(
      /\("([a-zA-Z.]+)", (?:"([a-zA-Z.]+)"|(?:[a-z_]+::)*([A-Z_]+))\)/g,
    ),
  ].map(([, name, said, constant]) => [name, said ?? OF_RUST.get(constant)] as const),
);
const FREE = [...section("FREE").matchAll(/"([a-zA-Z.]+)"/g)].map(([, name]) => name);
// What Rust answers: the window only passes these along.
const RUST = new Set(
  [...section("METHODS").matchAll(/\("([a-zA-Z.]+)", Method::/g)].map(([, name]) => name),
);
// What Tisty sends to a plugin, not what a plugin calls.
const SENT = new Set(["block.changed", "block.decided", "block.draw"]);

const sources = readdirSync(FOLDER)
  .filter((name) => /\.tsx?$/.test(name))
  .map((name) => readFileSync(resolve(FOLDER, name), "utf8"));

const constants = new Map(
  sources.flatMap((code) =>
    [...code.matchAll(/const ([A-Z_]+) = "([a-z]+\.[a-zA-Z]+)"/g)].map(
      ([, name, said]) => [name, said] as const,
    ),
  ),
);

// The methods the window registers: a key, or a constant used as one, of an object whose entry names its permission.
const KEYED = /(?:\[([A-Z_]+)\]|"([a-z]+\.[a-zA-Z]+)")\s*:\s*\{\s*(?:\/\/[^\n]*\n\s*)*permission:/g;
const ASSIGNED = /methods\[([A-Z_]+)\]\s*=\s*\{\s*permission:/g;
const REGISTERED = new Set(
  sources.flatMap((code) => [
    ...[...code.matchAll(KEYED)].map(
      ([, constant, literal]) => (constant ? constants.get(constant) : literal) as string,
    ),
    ...[...code.matchAll(ASSIGNED)].map(([, constant]) => constants.get(constant) as string),
  ]),
);
const BY_ITSELF = [...REGISTERED]
  .filter((name) => name && !RUST.has(name) && !SENT.has(name))
  .sort();

// Those a block or a card registers as it is drawn, so only their code says what opens them. A sheet asks by whose type it is.
const DRAWN =
  /(?:\[([A-Z_]+)\]|"([a-z]+\.[a-zA-Z]+)")\s*[:=]\s*\{\s*(?:\/\/[^\n]*\n\s*)*permission: (?:"([a-zA-Z.-]+)"|([A-Z_]+))/g;
const ASKED = sources.flatMap((code) => {
  const own = constantsIn(code);
  const said = (constant: string) => own.get(constant) ?? constants.get(constant);
  return [...code.matchAll(DRAWN)].map(([, constant, literal, permission, named]) => ({
    name: constant ? said(constant) : literal,
    permission: permission ?? said(named),
  }));
});

describe("the methods the window answers by itself", () => {
  it("reads both sides", () => {
    expect(TABLE).toContain("ui.open");
    expect(RUST).toContain("tasks.list");
    expect(BY_ITSELF).toContain("block.get");
  });

  // A method added to the window and not to Rust's table is a call whose permission nobody checks the plugin asks for.
  it("is the table of Rust, no more and no less", () => {
    expect(BY_ITSELF).toEqual([...TABLE, ...FREE].sort());
  });

  it("asks for the permission Rust says of each it draws", () => {
    const drawn = [...OPENED_BY].filter(([name]) => /^(?:block|card)\./.test(name));
    expect(drawn.length).toBeGreaterThan(10);
    for (const [name, permission] of drawn) {
      expect(permission, name).toBeDefined();
      const asked = ASKED.filter((one) => one.name === name).map((one) => one.permission);
      expect(asked, name).not.toEqual([]);
      expect([...new Set(asked)], name).toEqual([permission]);
    }
  });
});
