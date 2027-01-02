import { act, cleanup, render, renderHook, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MountedCard } from "../api/pluginCards";
import type { FolderWays } from "../api/pluginFolders";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Filed } from "../core";
import { fill } from "../locales";
import { useGivenCard } from "../plugins/calls/interface/cards";
import { seeFolderWays } from "../plugins/kept/folderWays";
import { setOpen } from "../plugins/kept/opened";
import Docs from "../ui/Docs";

const ipc = vi.hoisted(() => ({
  folders: null as unknown,
  card: null as unknown,
  sheet: null as unknown,
  asked: [] as string[],
  body: "",
  fails: () => {},
}));

vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDesk: () => ({ papersChanged: () => {} }),
  useDeskActs: () => ({ papersChanged: () => {} }),
}));
vi.mock("../plugins/running/frame", async (original) => ({
  ...(await original<typeof import("../plugins/running/frame")>()),
  mountPlugin: (
    into: HTMLElement,
    plugin: { card?: { doc: string } },
    wiring: {
      methods: Record<string, { run(args: unknown): Promise<unknown> }>;
      onStopped: (fault: boolean) => void;
    },
  ) => {
    const frame = document.createElement("iframe");
    frame.dataset.of = plugin.card?.doc ?? "sheet";
    into.append(frame);
    if (plugin.card) {
      ipc.fails = () => wiring.onStopped(true);
      queueMicrotask(() => void wiring.methods["card.resize"].run({ height: 80 }));
    }
    const bridge = { call: () => Promise.resolve(null), stop: () => {}, stopped: false };
    return { frame, bridge, stop: () => frame.remove() };
  },
}));
vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./opened")).opening((cmd: string) => {
    if (cmd === "plugin_folders") return Promise.resolve(ipc.folders);
    if (cmd === "plugin_card") {
      ipc.asked.push(cmd);
      return Promise.resolve(ipc.card);
    }
    if (cmd === "plugin_sheet") return Promise.resolve(ipc.sheet);
    if (cmd === "doc_read") return Promise.resolve(ipc.body);
    return Promise.resolve(null);
  }),
}));
vi.mock("../ui/Sheet", () => ({
  default: ({ value, above }: { value: string; above?: React.ReactNode }) => (
    <>
      {above}
      <textarea aria-label="editor" readOnly value={value} />
    </>
  ),
}));

const FILE = "a3f1-0001";

const plugin = (...roots: string[]): OpenPlugin =>
  ({
    id: "shelf",
    name: "Shelf",
    print: "1",
    provenance: "listed",
    granted: ["ui.cards", "docs.read"],
    contributes: {
      commands: [],
      views: [],
      bars: [],
      blocks: [],
      cards: roots.map((root) => ({ id: root, title: root, root, entry: "card.html" })),
    },
  }) as unknown as OpenPlugin;

const mounted = (card: string): MountedCard => ({
  plugin: "shelf",
  card,
  entry: "card.html",
  official: false,
});

const chosen: FolderWays = {
  offered: [],
  free: [],
  chosen: [
    { folder: "f1", name: "Home", own: true, by: { id: "shelf", name: "Shelf", asleep: false } },
  ],
};

const given = (next: FolderWays | null) => {
  ipc.folders = next;
  return act(() => seeFolderWays());
};

beforeEach(() => {
  ipc.card = mounted("chosen");
  ipc.sheet = null;
  ipc.asked = [];
  ipc.body = "# Notes\n\nmilk";
});

afterEach(async () => {
  cleanup();
  await given(null);
  setOpen(null);
});

describe("the card asked for a document of a given folder", () => {
  const hook = () =>
    renderHook((stamp: string) => useGivenCard(FILE, stamp), { initialProps: "1" });

  it("is asked for only once a folder is chosen", async () => {
    setOpen([plugin("chosen")]);
    const { result } = hook();
    await act(async () => {});
    expect(ipc.asked).toEqual([]);
    expect(result.current.mounted).toBeNull();

    await given(chosen);

    await waitFor(() => expect(result.current.mounted?.card).toBe("chosen"));
    expect(ipc.asked.length).toBeGreaterThan(0);
  });

  it("is not asked for when no plugin brings one for a given folder", async () => {
    setOpen([plugin("agents")]);
    await given(chosen);
    const { result } = hook();
    await act(async () => {});

    expect(ipc.asked).toEqual([]);
    expect(result.current.mounted).toBeNull();
  });

  it("is asked for with no folder chosen where a plugin has one over a type", async () => {
    setOpen([plugin("agents", "type")]);
    ipc.card = mounted("type");
    const { result, rerender } = hook();
    await waitFor(() => expect(result.current.mounted?.card).toBe("type"));

    ipc.card = mounted("agents");
    rerender("2");

    await waitFor(() => expect(result.current.mounted).toBeNull());
  });

  it("is not the card of the folder of the agents", async () => {
    setOpen([plugin("agents", "chosen")]);
    await given(chosen);
    ipc.card = mounted("agents");
    const { result, rerender } = hook();
    await waitFor(() => expect(result.current.known).toBe(true));
    expect(ipc.asked.length).toBeGreaterThan(0);
    expect(result.current.mounted).toBeNull();

    ipc.card = mounted("chosen");
    rerender("2");

    await waitFor(() => expect(result.current.mounted?.card).toBe("chosen"));
  });
});

describe("a common document in a folder given to a plugin", () => {
  const known: Filed[] = [
    { id: "01F", file: FILE, title: "Notes", folder: "f1", archived: false, away: false },
  ];
  const card = () => document.querySelector(`iframe[data-of="${FILE}"]`);

  const opened = async () => {
    setOpen([plugin("chosen")]);
    await given(chosen);
    render(<Docs open={FILE} known={known} onKept={vi.fn()} onError={vi.fn()} />);
    await waitFor(() => expect(card()).not.toBeNull());
  };

  it("shows the card of the plugin over its words", async () => {
    await opened();

    const words = await screen.findByLabelText("editor");
    expect(
      (card() as Element).compareDocumentPosition(words) & Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();
  });

  it("shows no card once its page failed and it is drawn as Markdown", async () => {
    await opened();

    act(() => ipc.fails());

    await waitFor(() => expect(card()).toBeNull());
    expect(screen.getByLabelText("editor")).toBeTruthy();
  });

  it("leaves the way to see it again with the plugin once its page failed", async () => {
    await opened();
    act(() => ipc.fails());
    await waitFor(() => expect(card()).toBeNull());

    const again = await screen.findByRole("button", { name: fill("pluginSheetWith", "Shelf") });
    await act(async () => again.click());

    await waitFor(() => expect(card()).not.toBeNull());
  });

  it("is asked for again once the document is of another type", async () => {
    setOpen([plugin("type")]);
    ipc.card = null;
    const of = (...kinds: string[]) => (
      <Docs open={FILE} known={[{ ...known[0], kinds }]} onKept={vi.fn()} onError={vi.fn()} />
    );
    const { rerender } = render(of());
    await waitFor(() => expect(ipc.asked.length).toBeGreaterThan(0));
    expect(card()).toBeNull();

    ipc.card = mounted("type");
    rerender(of("cookbook/recipe"));

    await waitFor(() => expect(card()).not.toBeNull());
  });

  it("stands over the sheet of its type too, which stays once the card fails", async () => {
    const kind = "shelf/recipe";
    const one = plugin("type");
    const sheets = [{ kind, title: "Recipe", entry: "sheet.html" }];
    const contributes = { ...one.contributes, sheets } as OpenPlugin["contributes"];
    setOpen([{ ...one, granted: [...one.granted, "ui.sheets"], contributes }]);
    ipc.card = mounted("type");
    ipc.sheet = {
      plugin: "shelf",
      kind,
      entry: "sheet.html",
      official: false,
      sheet: { doc: FILE, kind, title: null, writable: true },
    };
    const onError = vi.fn();
    render(
      <Docs
        open={FILE}
        known={[{ ...known[0], kinds: [kind] }]}
        onKept={vi.fn()}
        onError={onError}
      />,
    );
    const sheet = () => document.querySelector('iframe[data-of="sheet"]');
    await waitFor(() => expect(card()).not.toBeNull());
    await waitFor(() => expect(sheet()).not.toBeNull());
    expect(
      (card() as Element).compareDocumentPosition(sheet() as Element) &
        Node.DOCUMENT_POSITION_FOLLOWING,
    ).toBeTruthy();

    act(() => ipc.fails());

    await waitFor(() => expect(card()).toBeNull());
    expect(sheet()).not.toBeNull();
    expect(onError).toHaveBeenLastCalledWith(fill("pluginCardStopped", "Shelf"));
  });

  it("goes when the document is moved to a folder nobody shows", async () => {
    setOpen([plugin("chosen")]);
    await given(chosen);
    const at = (folder: string) => (
      <Docs open={FILE} known={[{ ...known[0], folder }]} onKept={vi.fn()} onError={vi.fn()} />
    );
    const { rerender } = render(at("f1"));
    await waitFor(() => expect(card()).not.toBeNull());

    ipc.card = null;
    rerender(at("f2"));

    await waitFor(() => expect(card()).toBeNull());
  });
});
