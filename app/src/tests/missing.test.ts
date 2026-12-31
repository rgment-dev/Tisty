import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept } from "../api/pluginKeeping";
import { setOpen } from "../plugins/kept/opened";
import { missingFor } from "../plugins/running/missing";
import { askedFor, diaryOpen, keptStopped, sheetsOpen } from "./carriedOpen";
import { diagramsOpen } from "./diagramsOpen";

const core = vi.hoisted(() => ({ installed: [] as Kept[], mermaid: null as string | null }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: { id: string }) => {
    if (cmd === "plugins_listed")
      return Promise.resolve({
        plugins: core.installed.map((one) => one.row),
        mermaid: core.mermaid,
      });
    return Promise.resolve(core.installed.find((one) => one.row.id === args?.id) ?? null);
  },
}));

const DIARY = { kind: "diary" };
const journal = sheetsOpen("acme", "diary");

const found = async (...installed: Kept[]) => {
  core.installed = installed;
  return (await missingFor(DIARY))?.row.id ?? null;
};

beforeEach(() => {
  setOpen([]);
  core.mermaid = null;
});
afterEach(() => setOpen(null));

describe("the one installed that would draw what nobody open draws", () => {
  it("is none when nothing installed draws it", async () => {
    expect(await found()).toBeNull();
    expect(await found(keptStopped("acme", {}, sheetsOpen("acme", "ideas")))).toBeNull();
  });

  it("is one that stopped", async () => {
    expect(await found(keptStopped("acme", {}, journal))).toBe("acme");
  });

  it("is one short of what it needs", async () => {
    const off = [askedFor("ui.sheets-others")];
    const short = { standing: "short" as const, stopped: false, off };

    expect(await found(keptStopped("acme", short, journal))).toBe("acme");
  });

  it("is never one the person turned off", async () => {
    expect(await found(keptStopped("acme", { turnedOff: true }, journal))).toBeNull();
  });

  it("is never one that nothing keeps shut", async () => {
    expect(await found(keptStopped("acme", { stopped: false }, journal))).toBeNull();
  });

  it("is none for a plugin already open", async () => {
    setOpen([diaryOpen]);

    expect(await found(keptStopped("diary", {}, journal))).toBeNull();
  });

  it("is judged by the reach it was granted when its package says nothing", async () => {
    const granted = [askedFor("ui.sheets-others", { type: "diary" })];
    const other = [askedFor("ui.sheets-others", { type: "ideas" })];

    expect(await found(keptStopped("acme", { granted }))).toBe("acme");
    expect(await found(keptStopped("acme", { granted: other }))).toBeNull();
  });

  it("is the one of the diagrams while it lacks the permission to draw them", async () => {
    const off = [askedFor("ui.blocks")];
    const short = { standing: "short" as const, stopped: false, off };
    core.installed = [keptStopped("acme", short, { ...diagramsOpen, id: "acme", granted: [] })];

    expect((await missingFor("diagrams"))?.row.id).toBe("acme");
  });

  it("is one that draws the diagrams, by its mermaid block or its grant", async () => {
    for (const kept of [
      keptStopped("acme", {}, { ...diagramsOpen, id: "acme" }),
      keptStopped("acme", { granted: [askedFor("ui.blocks")] }),
    ]) {
      core.installed = [kept];
      expect((await missingFor("diagrams"))?.row.id).toBe("acme");
    }
  });

  it("is the one chosen for the diagrams, wherever it is listed, and any other once it is off", async () => {
    const draws = (id: string, over = {}) => keptStopped(id, over, { ...diagramsOpen, id });
    core.mermaid = "charts";

    core.installed = [draws("acme"), draws("charts")];
    expect((await missingFor("diagrams"))?.row.id).toBe("charts");

    core.installed = [draws("acme"), draws("charts", { turnedOff: true })];
    expect((await missingFor("diagrams"))?.row.id).toBe("acme");
  });

  it("is judged for a folder of its own by the trees its package declares", async () => {
    const trees = [{ id: "agents", root: "agents" as const }];
    const keeps = { ...journal, contributes: { ...journal.contributes, trees } };
    const granted = [askedFor("ui.trees")];
    const folder = async (kept: Kept) => {
      core.installed = [kept];
      return (await missingFor({ folder: "agents" }))?.row.id ?? null;
    };

    expect(await folder(keptStopped("acme", {}, keeps))).toBe("acme");
    expect(await folder(keptStopped("acme", { granted }, journal))).toBeNull();
  });

  it("is judged for a folder by the ui.trees grant when its package says nothing", async () => {
    const folder = async (kept: Kept) => {
      core.installed = [kept];
      return (await missingFor({ folder: "agents" }))?.row.id ?? null;
    };
    const trees = [askedFor("ui.trees")];

    expect(await folder(keptStopped("acme", { granted: trees }))).toBe("acme");
    expect(await folder(keptStopped("acme", { standing: "short", off: trees }))).toBe("acme");
    expect(await folder(keptStopped("acme", { granted: [askedFor("ui.blocks")] }))).toBeNull();
  });
});
