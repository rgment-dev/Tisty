import { cleanup, render, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import { adopt } from "../locales";
import { aroundCard, aroundSheet, hiddenIn, useCardFell } from "../plugins/calls/interface/around";
import { useCardHere } from "../plugins/calls/interface/cards";
import { setOpen } from "../plugins/kept/opened";
import { useSheetHere } from "../plugins/kept/sheets";

const rust = vi.hoisted(() => ({
  asked: [] as string[],
  sheet: (): Promise<unknown> => Promise.resolve(null),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    rust.asked.push(cmd);
    if (cmd === "plugin_sheet") return rust.sheet();
    if (cmd === "plugin_card")
      return Promise.resolve({ plugin: "files", card: "file", entry: "c.html", official: true });
    return Promise.resolve(null);
  },
}));

const plugin = (id: string, more: Partial<OpenPlugin>): OpenPlugin => ({
  id,
  name: id,
  provenance: "listed",
  granted: ["ui.sheets", "ui.cards"],
  contributes: { commands: [], views: [], bars: [], blocks: [], sheets: [] },
  ...more,
});

const notebook = (hides: OpenPlugin["contributes"]["sheets"]) =>
  plugin("notebook", {
    contributes: { commands: [], views: [], bars: [], blocks: [], sheets: hides },
  });

const PAGE = { kind: "notebook/page", entry: "p.html" } as const;
const MOUNTED = { plugin: "notebook", ...PAGE, sheet: { doc: "a", title: "A", writable: true } };

let sheetHere: ReturnType<typeof useSheetHere> | undefined;
function SheetProbe() {
  sheetHere = useSheetHere("a", "1");
  return null;
}

let down: boolean | undefined;
function DownProbe() {
  down = useCardFell("skill");
  return null;
}

let cardHere: ReturnType<typeof useCardHere> | undefined;
function CardProbe() {
  cardHere = useCardHere("skill", "1");
  return null;
}

const files = plugin("files", {
  provenance: "reviewedToChangeTisty",
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    cards: [
      {
        id: "file",
        title: "File",
        root: "agents",
        entry: "c.html",
        panel: "shown",
        hides: ["move"],
      },
    ],
  },
});

beforeEach(() => {
  adopt("en");
  rust.asked = [];
  rust.sheet = () => Promise.resolve(MOUNTED);
});
afterEach(() => {
  cleanup();
  setOpen(null);
});

describe("what stands around a document a plugin draws", () => {
  it("keeps the panel away unless the plugin asks for it", () => {
    setOpen([notebook([PAGE])]);
    expect(aroundSheet(MOUNTED)).toEqual({ panel: false, hides: [] });
    setOpen([notebook([{ ...PAGE, panel: "shown", hides: ["width"] }])]);
    expect(aroundSheet(MOUNTED)).toEqual({ panel: true, hides: ["width"] });
  });

  it("asks Rust who draws a document only when some plugin hides something", async () => {
    setOpen([notebook([PAGE])]);
    expect(await hiddenIn("a", false)).toEqual([]);
    expect(rust.asked).not.toContain("plugin_sheet");

    setOpen([notebook([{ ...PAGE, hides: ["move", "duplicate"] }])]);
    expect(await hiddenIn("a", false)).toEqual(["move", "duplicate"]);
    rust.sheet = () => Promise.resolve(null);
    expect(await hiddenIn("plain", false)).toEqual([]);
  });

  it("hides nothing when Rust fails or takes too long", async () => {
    setOpen([notebook([{ ...PAGE, hides: ["move"] }])]);
    rust.sheet = () => Promise.reject(new Error("no"));
    expect(await hiddenIn("a", false)).toEqual([]);
    rust.sheet = () => new Promise(() => undefined);
    expect(await hiddenIn("a", false)).toEqual([]);
  });

  it("gives the whole menu back while the person sees it as Markdown", async () => {
    setOpen([notebook([{ ...PAGE, hides: ["move"] }])]);
    const view = render(<SheetProbe />);
    await waitFor(() => expect(sheetHere?.mounted).toBeTruthy());
    sheetHere?.turn(true);
    await waitFor(() => expect(hiddenIn("a", false)).toEqual([]));
    view.unmount();
    expect(await hiddenIn("a", false)).toEqual(["move"]);
  });

  it("answers for whoever the choices it is given say, not for those it had", () => {
    const chose = (plugin?: string) => [
      { kind: "folder:agents", plugin, plain: false, others: [], fresh: [] },
    ];
    expect(aroundCard([files], chose(files.id))).toEqual({ panel: true, hides: ["move"] });
    expect(aroundCard([files], chose())).toBeNull();
  });

  it("gives the whole menu back while the card of the document is down", async () => {
    setOpen([files]);
    expect(aroundCard()).toEqual({ panel: true, hides: ["move"] });
    render(
      <>
        <CardProbe />
        <DownProbe />
      </>,
    );
    await waitFor(() => expect(cardHere?.mounted).toBeTruthy());
    expect(hiddenIn("skill", true)).toEqual(["move"]);
    cardHere?.failed();
    await waitFor(() => expect(hiddenIn("skill", true)).toEqual([]));
    await waitFor(() => expect(down).toBe(true));
    expect(hiddenIn("another", true)).toEqual(["move"]);
    cardHere?.again();
    await waitFor(() => expect(hiddenIn("skill", true)).toEqual(["move"]));
    await waitFor(() => expect(down).toBe(false));
  });
});
