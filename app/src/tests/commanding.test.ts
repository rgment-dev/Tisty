import { renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { type Acting, actions, sifted } from "../commanding";
import type { Hands } from "../docMenus";
import { t } from "../locales";
import { setOpen } from "../plugins/kept/opened";
import { TRASH_OPEN } from "../trashing";
import { useDocReach } from "../ui/editorReach";
import { WHOLE_ASKED } from "../ui/wholeKeys";
import { openCarriers } from "./carriedOpen";

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PICK_UP_AND_RELAY: true,
}));

const hands = (showing: string | null = null): Hands =>
  ({
    papers: { folders: [], docs: [] },
    showing,
    newDoc: vi.fn(),
    newDiagram: vi.fn(),
    bringIn: vi.fn(),
    makeFolder: vi.fn(),
    parcels: { takeParcel: vi.fn(), packUp: vi.fn() },
  }) as unknown as Hands;

const acting = (more: Partial<Acting> = {}): Acting => ({
  chosen: { named: "tasks" },
  here: null,
  hands: hands(),
  toRow: vi.fn(),
  folded: false,
  choose: vi.fn(),
  library: vi.fn(),
  capture: vi.fn(),
  find: vi.fn(),
  fold: vi.fn(),
  ...more,
});

const named = (all: { label: string }[], label: string) => {
  const one = all.find((each) => each.label === label);
  if (!one) throw new Error(`no action called ${label}`);
  return one as { label: string; onPick: () => void; keys?: string };
};

describe("the window's own actions", () => {
  it("are about twenty, each with its own key", () => {
    const all = actions(acting());

    expect(all.length).toBeGreaterThanOrEqual(18);
    expect(all.length).toBeLessThanOrEqual(26);
    expect(new Set(all.map((one) => one.key)).size).toBe(all.length);
  });

  it("say their shortcut where they have one", () => {
    const all = actions(acting());

    expect(named(all, "Help").keys).toBe("F1");
    expect(named(all, "Fold the sidebar").keys).toBe("Ctrl+B");
    expect(named(all, "Search tasks, documents, lists…").keys).toBe("Ctrl+K");
  });

  it("go where the sidebar goes", () => {
    openCarriers();
    const a = acting();
    const all = actions(a);
    setOpen(null);

    named(all, "Priorities").onPick();
    named(all, "Upcoming").onPick();
    named(all, "Ideas · ideas").onPick();
    named(all, "Weekly review").onPick();
    named(all, "Pick up").onPick();

    expect(a.choose).toHaveBeenCalledWith({ named: "quadrants" });
    expect(a.choose).toHaveBeenCalledWith({ named: "tasks", slice: "upcoming" });
    expect(a.toRow).toHaveBeenCalledWith(expect.objectContaining({ kind: "ideas" }));
    expect(a.choose).toHaveBeenCalledWith({ named: "weekly" });
    expect(a.choose).toHaveBeenCalledWith({ named: "pickup" });
  });

  it("make things with the same hands as the library's menu", () => {
    const a = acting({ here: "F1" });

    named(actions(a), "New document").onPick();

    expect(a.hands.newDoc).toHaveBeenCalledWith("F1");
  });

  it("open the trash by its own entry, and list it once even when the library offers it", () => {
    const a = acting({
      hands: { ...hands(), papers: { folders: [], docs: [], trashed: 2 } } as Hands,
    });
    const opened = vi.fn();
    window.addEventListener(TRASH_OPEN, opened);

    const all = actions(a);
    named(all, t("trashTitle")).onPick();
    window.removeEventListener(TRASH_OPEN, opened);

    expect(opened).toHaveBeenCalledTimes(1);
    expect(all.filter((one) => one.key === "trash")).toHaveLength(1);
  });

  it("offer to unfold a folded sidebar", () => {
    expect(() => named(actions(acting({ folded: true })), "Unfold the sidebar")).not.toThrow();
  });

  it("offer neither the ideas nor the diary while no plugin draws them", () => {
    for (const open of [null, []]) {
      setOpen(open);
      const keys = actions(acting()).map((one) => one.key);
      expect(keys.filter((one) => one.startsWith("row:"))).toEqual([]);
    }
    setOpen(null);
  });

  it("go to the brain by the entry its plugin declares", () => {
    const view = { id: "brainsty", title: "Brain", icon: "map", entry: "index.html" };
    setOpen([
      {
        id: "brainsty",
        name: "Brainsty",
        provenance: "reviewedToChangeTisty",
        contributes: { commands: [], views: [view], bars: [], blocks: [] },
        granted: ["ui.views"],
      },
    ]);
    const a = acting();
    named(actions(a), "Brain").onPick();
    setOpen(null);

    expect(a.choose).toHaveBeenCalledExactlyOnceWith({
      named: "plugin",
      plugin: "brainsty",
      view: "brainsty",
    });
  });

  it.each([
    ["a community plugin, with whose it is", "listed", "Board · Kanban"],
    ["one of Tisty's own, by its title alone", "reviewedToChangeTisty", "Board"],
  ] as const)("name the view of %s", (_whose, provenance, label) => {
    const view = { id: "board", title: "Board", icon: "map", entry: "index.html" };
    setOpen([
      {
        id: "kanban",
        name: "Kanban",
        provenance,
        contributes: { commands: [], views: [view], bars: [], blocks: [] },
        granted: ["ui.views"],
      },
    ]);
    const all = actions(acting());
    setOpen(null);

    expect(all.find((one) => one.key === "plugin:kanban:board")?.label).toBe(label);
  });

  it("offer the document's own only while one is open", () => {
    expect(actions(acting()).some((one) => one.key === "whole")).toBe(false);

    const a = acting({ chosen: { named: "docs", doc: "file-a" }, hands: hands("file-a") });
    const heard = vi.fn();
    window.addEventListener(WHOLE_ASKED, heard);
    named(actions(a), "Switch between Rich text and Markdown").onPick();
    window.removeEventListener(WHOLE_ASKED, heard);

    expect(heard).toHaveBeenCalledOnce();
  });

  it("offer no turn to Markdown for a document that is seen one way alone", () => {
    const open = acting({ chosen: { named: "docs", doc: "file-a" }, hands: hands("file-a") });
    const reach = renderHook(() =>
      useDocReach({ current: () => ({ id: "file-a", turns: false }) }),
    );
    const offered = actions(open).map((one) => one.key);
    reach.unmount();

    expect(offered).not.toContain("whole");
    expect(offered).toContain("quietBar");
  });
});

describe("sifting the actions by what is typed after >", () => {
  it("keeps all of them when nothing is typed", () => {
    const all = actions(acting());

    expect(sifted(all, " ")).toBe(all);
  });

  it("reads the group too, so «go» finds the places", () => {
    const found = sifted(actions(acting()), "go arch");

    expect(found.map((one) => one.label)).toEqual(["Archive"]);
  });
});
