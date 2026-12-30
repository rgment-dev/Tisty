import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import { PLUGIN_API_NEXT } from "../featureFlags";
import type { Methods } from "../plugins/bridge";
import { deletesEntries } from "../plugins/entryDeleting";
import type { Hand } from "../plugins/gesture";
import { checks, reads } from "../plugins/methods";
import { leaves } from "../plugins/opening";
import { pageMethods } from "../plugins/pageMethods";
import { DOORS } from "../plugins/served";

interface Told {
  readonly name: string;
  readonly "x-tisty-permissions": {
    readonly needs: "all" | "any";
    readonly of: readonly { readonly id: string }[];
  };
}

const at = resolve(process.cwd(), "../packages/tisty-api/contract/openrpc.json");
const { methods } = JSON.parse(readFileSync(at, "utf8")) as { methods: readonly Told[] };
const contract = new Map(methods.map((one) => [one.name, one["x-tisty-permissions"]]));

// What the next minor opens a call of before with, besides what already opened it.
const GAINED: Readonly<Record<string, readonly string[]>> = {
  "network.fetch": ["network.site", "network.local", "network.signIn"],
  "store.delete": ["store.synced"],
  "store.get": ["store.synced"],
  "store.list": ["store.synced"],
  "store.set": ["store.synced"],
};

const LINKED = new Set(["linked.ask", "linked.check"]);

const plugin = {
  id: "demo",
  name: "Demo",
  granted: [],
  off: [],
  hears: [],
} as unknown as OpenPlugin;
const hand = {} as Hand;
const here = () => true;
const WINDOW: Methods = {
  ...reads(plugin.id, hand),
  ...checks(plugin),
  ...pageMethods(plugin, here, hand),
  ...deletesEntries(plugin, "diary", hand),
  ...leaves(undefined, here),
};
const PUBLISHED = Object.keys(WINDOW).filter((name) => contract.has(name));
const NEXT = Object.keys(WINDOW).filter((name) => name in DOORS);

const opensWith = (name: string): readonly string[] => {
  const { free, permission, beside = [] } = WINDOW[name];
  return free ? [] : [permission, ...beside];
};

describe("the permission a call asks for in the window", () => {
  it("is known for each call a page may make", () => {
    expect(PUBLISHED.length).toBeGreaterThan(70);
    expect(Object.keys(WINDOW).filter((name) => !contract.has(name) && !(name in DOORS))).toEqual(
      [],
    );
  });

  it.each(PUBLISHED)("of %s is the one the contract opens it with", (name) => {
    const { needs, of } = contract.get(name) as Told["x-tisty-permissions"];
    const told = of.map(({ id }) => id);
    const asked = opensWith(name);
    // Which of the four opens these two is told by what the plugin holds.
    if (LINKED.has(name)) {
      expect(asked).toHaveLength(1);
      expect(told).toContain(asked[0]);
      return;
    }
    // Of a call that needs several at once the window looks at the first, and Rust at them all.
    const own = needs === "all" ? told.slice(0, 1) : told;
    const gained = PLUGIN_API_NEXT ? (GAINED[name] ?? []) : [];
    expect([...asked].sort()).toEqual([...own, ...gained].sort());
  });

  it("is the one of the contract for each call of the next minor", () => {
    const window = Object.fromEntries(NEXT.map((name) => [name, [...opensWith(name)].sort()]));
    const rust = Object.fromEntries(NEXT.map((name) => [name, [...DOORS[name].any].sort()]));
    expect(window).toEqual(rust);
    expect(NEXT.sort()).toEqual(Object.keys(DOORS).sort());
  });
});
