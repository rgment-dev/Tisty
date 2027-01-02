import { readFileSync } from "node:fs";
import { join } from "node:path";
import { expect, it } from "vitest";

const MOUNTS = [
  "PluginCard.tsx",
  "running/BlockWindow.tsx",
  "running/PluginFolder.tsx",
  "PluginHost.tsx",
  "running/PluginSheet.tsx",
  "running/PluginStage.tsx",
  "running/blocks.ts",
];

it("every page of a plugin tells its writes what the person did right before", () => {
  for (const one of MOUNTS) {
    const text = readFileSync(join(import.meta.dirname, "../plugins", one), "utf8");
    expect(text.match(/\breads\(\w+\.id(, hand)?\)/)?.[1], one).toBe(", hand");
  }
});
