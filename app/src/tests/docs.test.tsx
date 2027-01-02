import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import type { Asking } from "tisty-editor/edit";
import { MARKED_FOR } from "tisty-editor/edit";
import { afterEach, beforeEach, describe, expect, it, onTestFinished, vi } from "vitest";
import type { Kept, Row } from "../api/pluginKeeping";
import type { Filed } from "../core";
import { focused, focusTo } from "../focusing";
import { asideWords, letAsideGo, setAside } from "../keptAside";
import { fill, t } from "../locales";
import { heardStirred } from "../ownWrites";
import { WORDS_WITHIN_MS } from "../plugins/calls/interface/useCardAhead";
import { CARD_WITHIN_MS, CARDS_KEPT } from "../plugins/calls/interface/useCardStanding";
import { setOpen } from "../plugins/kept/opened";
import { tellWent } from "../plugins/running/went";
import { cut, leftUnsaved, PATIENCE, type SaveTurn, settled, unansweredWords } from "../saving";
import Docs from "../ui/Docs";
import { docReach } from "../ui/editorReach";
import { askedFor, keptStopped, sheetsOpen } from "./carriedOpen";
import { diagramsOpen } from "./diagramsOpen";

const store = vi.hoisted(() => ({
  bodies: {} as Record<string, string>,
  writes: [] as { id: string; body: string; anyway: boolean; since?: unknown; turn?: unknown }[],
  clash: false,
  hang: null as "lost" | "lands" | null,
  moved: null as { code: string; landed?: number; name?: string } | null,
  barred: null as string | null,
  merges: [] as { base: string; mine: string; turn?: unknown }[],
  stood: [] as { id: string; base: unknown; mine: string }[],
  troubles: [] as string[],
  woven: null as string | null,
  seen: undefined as string | undefined,
  delays: [] as number[],
  reads: 0,
  readHeld: null as Promise<void> | null,
  order: [] as string[],
  mute: false,
  shape: null as string | null,
  agrees: true,
  locks: [] as { id: string; shut: boolean }[],
  before: {} as Record<string, string>,
  backs: [] as string[],
  backables: 0,
  coming: false,
  refuse: null as { code: string; name: string } | null,
  picked: null as string[] | null,
  asking: null as Asking | null,
  blocked: [] as Record<string, unknown>[],
  started: [] as Record<string, unknown>[],
  captured: [] as Record<string, unknown>[],
  agent: null as unknown,
  agentAsked: [] as string[],
  agentOf: {} as Record<string, () => Promise<unknown>>,
  hookLook: null as unknown,
  onPage: null as ((page: Window | null, words: string) => void) | null,
  onWrite: null as ((text: string, from?: string) => void) | null,
  onKeep: null as ((words: string, over?: string) => void) | null,
  installed: null as Kept | null,
  turnedOn: [] as string[],
  listed: 0,
  card: null as unknown,
  cardHeld: null as Promise<void> | null,
  slow: null as (() => void)[] | null,
  lentSheet: null as unknown,
  share: null as unknown,
  cards: [] as {
    doc: string;
    methods: Record<string, { run(args: unknown): Promise<unknown> }>;
    acted: () => void;
    fails: () => void;
  }[],
}));

vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDesk: () => ({ papersChanged: () => {} }),
  useDeskActs: () => ({ papersChanged: () => {} }),
}));

// A card says how tall it is as soon as it stands, which is what lets the next document be shown.
vi.mock("../plugins/running/frame", async (original) => {
  const real = await original<typeof import("../plugins/running/frame")>();
  return {
    ...real,
    mountPlugin: (...[into, plugin, wiring]: Parameters<typeof real.mountPlugin>) => {
      const of = (plugin as { card?: { doc: string } }).card?.doc;
      if (of === undefined) return real.mountPlugin(into, plugin, wiring);
      const frame = document.createElement("iframe");
      frame.dataset.of = of;
      into.append(frame);
      store.cards.push({
        doc: of,
        methods: wiring.methods as never,
        acted: () => wiring.onActed?.(),
        fails: () => wiring.onStopped?.("silent"),
      });
      const drawn = () => void wiring.methods["card.resize"].run({ height: 80 });
      if (store.slow) store.slow.push(drawn);
      else queueMicrotask(drawn);
      const bridge = { call: () => Promise.resolve(null), stop: () => {}, stopped: false };
      return { frame, bridge, stop: () => frame.remove() } as never;
    },
  };
});

vi.mock("@tauri-apps/plugin-dialog", () => ({
  ask: () => Promise.resolve(store.agrees),
  save: () => Promise.resolve(null),
  open: () => Promise.resolve(store.picked),
}));

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./opened")).opening(
    (
      cmd: string,
      args?: Record<string, unknown>,
      options?: { headers: Record<string, string> },
    ) => {
      if (cmd === "doc_write" || cmd === "doc_back_to_library") store.order.push(cmd);
      switch (cmd) {
        case "plugin_card":
          return store.cardHeld
            ? store.cardHeld.then(() => store.card)
            : Promise.resolve(store.card);
        case "plugin_sheet":
          return Promise.resolve(store.lentSheet);
        case "doc_share_card":
          return Promise.resolve(store.share);
        case "plugins_listed":
          store.listed += 1;
          return Promise.resolve({ plugins: store.installed ? [store.installed.row] : [] });
        case "officials_carried":
          return Promise.resolve(["agents"]);
        case "plugin_kept":
          return Promise.resolve(store.installed);
        case "plugin_turn_on":
          store.turnedOn.push(String(args?.id));
          return Promise.resolve(null);
        case "doc_lock":
          store.locks.push({ id: String(args?.id), shut: Boolean(args?.shut) });
          return Promise.resolve(null);
        case "doc_read":
          store.reads += 1;
          if (store.coming) return Promise.reject({ code: "docComing" });
          if (store.refuse) return Promise.reject(store.refuse);
          if (store.readHeld)
            return store.readHeld.then(() => store.bodies[String(args?.id)] ?? "");
          return Promise.resolve(store.bodies[String(args?.id)] ?? "");
        case "attach":
          return Promise.resolve(`![${String(args?.path)}](${String(args?.path)})`);
        case "attach_pasted_part": {
          if (options?.headers["x-abort"] === "1") return Promise.resolve("");
          if (options?.headers["x-last"] !== "1") return Promise.resolve("");
          const name = decodeURIComponent(options?.headers["x-name"] ?? "");
          if (name === "roto.png") return Promise.reject({ code: "cannotRead", name });
          return Promise.resolve(`![${name}](${name})`);
        }
        case "doc_backable":
          store.backables += 1;
          return Promise.resolve(store.before[String(args?.id)] !== undefined);
        case "doc_back": {
          const id = String(args?.id);
          store.backs.push(id);
          const was = store.before[id];
          if (was === undefined) return Promise.reject({ code: "nothingKeptBeside" });
          store.bodies[id] = was;
          return Promise.resolve({ id, title: "Compra" });
        }
        case "doc_write": {
          const id = String(args?.id);
          const body = String(args?.body);
          const anyway = args?.anyway === true;
          store.writes.push({ id, body, anyway, since: args?.since, turn: args?.turn });
          const moved = store.moved;
          store.moved = null;
          if (moved && !anyway) return Promise.reject(moved);
          if (store.barred) return Promise.reject({ code: store.barred });
          if (store.clash && !anyway) return Promise.reject({ code: "documentMoved" });
          if (store.hang) {
            if (store.hang === "lands") store.bodies[id] = body;
            return new Promise(() => {});
          }
          const title = body
            .split("\n")[0]
            .replace(/^#+\s*/, "")
            .trim();
          const waits = store.delays.shift() ?? 0;
          return new Promise((go) =>
            setTimeout(() => {
              store.bodies[id] = body;
              go({ id, title });
            }, waits),
          );
        }
        case "plugin_start":
          store.started.push(args ?? {});
          return Promise.resolve({
            source: `${String(args?.start)}\n`,
            fence: `\`\`\`mermaid\n${String(args?.start)}\n\`\`\``,
          });
        case "plugin_block":
          store.blocked.push(args?.asked as Record<string, unknown>);
          return Promise.resolve(null);
        case "capture_known":
          return Promise.resolve({ lists: [], tags: [] });
        case "read":
          return Promise.resolve({ title: "", tags: [], spans: [], offers: [] });
        case "capture":
          store.captured.push(args ?? {});
          return Promise.resolve({ id: "01T", title: "Comprar pan", status: "open" });
        case "agent_doc": {
          const file = String(args?.file);
          store.agentAsked.push(file);
          return store.agentOf[file]?.() ?? Promise.resolve(store.agent);
        }
        case "agent_hook_look":
          return Promise.resolve(store.hookLook);
        case "agent_hook_look_wsl":
          return Promise.resolve([]);
        case "doc_merge":
          if (args?.prefer === "mine") {
            if (store.barred) return Promise.reject({ code: store.barred });
            store.stood.push({ id: String(args?.id), base: args?.base, mine: String(args?.mine) });
            store.bodies[String(args?.id)] = String(args?.mine);
            return Promise.resolve({
              body: String(args?.mine),
              print: `print:${String(args?.mine)}`,
              title: "Compra",
            });
          }
          store.merges.push({
            base: String(args?.base),
            mine: String(args?.mine),
            turn: args?.turn,
          });
          return Promise.resolve(
            store.woven && { body: store.woven, print: "woven", seen: store.seen },
          );
        case "note_trouble":
          store.troubles.push(String(args?.code));
          return Promise.resolve(null);
        default:
          return Promise.resolve(null);
      }
    },
  ),
}));

vi.mock("../ui/Sheet", () => ({
  default: ({
    value,
    onWrite,
    onKeep,
    onShaped,
    reading,
    above,
    limited,
    rolls,
    veiled,
    windowless,
    below,
    seek,
    onSeen,
    asking,
    view,
    onPage,
  }: {
    value: string;
    onWrite: (text: string) => void;
    onKeep?: (words: string, over?: string) => void;
    onShaped?: (text: string) => void;
    reading?: boolean;
    above?: React.ReactNode;
    limited?: boolean;
    rolls?: boolean;
    veiled?: boolean;
    windowless?: boolean;
    below?: React.ReactNode;
    seek?: number;
    onSeen?: (at: number) => void;
    asking?: Asking;
    view?: { markdown: boolean };
    onPage?: (page: Window | null, words: string) => void;
  }) => {
    store.onPage = onPage ?? null;
    store.onWrite = onWrite;
    store.onKeep = onKeep ?? null;
    store.asking = asking ?? null;
    // Stripped until nothing changes, so a tag rebuilt by the first pass is stripped too.
    let untagged = value;
    for (let was = ""; was !== untagged; ) {
      was = untagged;
      untagged = untagged.replace(/<[^>]+>/g, "");
    }
    if (!store.mute) onShaped?.(store.shape ?? untagged.replace(/\n{3,}/g, "\n\n"));
    return (
      <>
        {above}
        <div
          data-testid="sheet"
          data-limited={limited ? "" : undefined}
          data-rolls={rolls ? "" : undefined}
          data-veiled={veiled ? "" : undefined}
          data-windowless={windowless ? "" : undefined}
          data-markdown={view?.markdown ? "" : undefined}
          data-seek={seek ?? ""}
          onScroll={(one) => onSeen?.((one.target as HTMLElement).scrollTop)}
        />
        <textarea
          aria-label="editor"
          readOnly={reading}
          value={value}
          onChange={(e) => onWrite(e.target.value)}
        />
        {below}
      </>
    );
  },
}));

beforeEach(() => {
  store.installed = null;
  store.lentSheet = null;
  store.turnedOn = [];
  store.listed = 0;
  tellWent([]);
  store.stood = [];
  for (const file of ["a3f1-0001", "a3f1-0002", "a3f1-0003"]) {
    cut(file);
    letAsideGo(file);
  }
  store.barred = null;
});

const known: Filed[] = [
  { id: "01F", file: "a3f1-0001", title: "Compras", folder: null, archived: false, away: false },
  { id: "01G", file: "a3f1-0002", title: "Notas", folder: "01H", archived: false, away: false },
];

describe("a document the archive holds through its folder", () => {
  beforeEach(() => {
    store.bodies = { "a3f1-0003": "# Contratos\n\nlo de entonces" };
    store.writes = [];
    store.reads = 0;
    store.delays = [];
    store.mute = false;
    store.shape = null;
    store.clash = false;
    store.agrees = true;
    store.coming = false;
    store.refuse = null;
  });

  // The folder carries the mark, not the document, so reading `archived` here let the editor
  // open for writing everything a shelved folder held.
  const held: Filed[] = [
    {
      id: "01K",
      file: "a3f1-0003",
      title: "Contratos",
      folder: "01L",
      archived: false,
      away: true,
    },
  ];

  it("opens for reading, the same as one archived on its own", async () => {
    render(<Docs open="a3f1-0003" known={held} onKept={vi.fn()} onError={vi.fn()} />);

    expect(await screen.findByText(t("heldByFolder"))).toBeTruthy();
    expect(
      screen.queryByRole("button", { name: t("bringBack") }),
      "only the folder can be brought back, and not from here",
    ).toBeNull();
    await waitFor(() => screen.getByLabelText("editor"));
    expect(screen.getByLabelText("editor")).toHaveProperty("readOnly", true);
  });
});

describe("the document being written", () => {
  beforeEach(() => {
    store.woven = null;
    store.bodies = { "a3f1-0001": "# Compras\n\nleche", "a3f1-0002": "# Notas" };
    store.writes = [];
    store.reads = 0;
    store.delays = [];
    store.mute = false;
    store.shape = null;
    store.clash = false;
    store.agrees = true;
    store.coming = false;
    store.refuse = null;
    store.before = {};
    store.backs = [];
  });

  const show = (open?: string, onKept = vi.fn()) =>
    render(<Docs open={open} known={known} onKept={onKept} onError={vi.fn()} />);

  const NOTES =
    "---\nview: notes\nbrainstorm: on\n---\n\n# Lluvia\n\n> [!IDEA] uno\n> erase una vez";
  const installed = (row: Partial<Row> = {}) =>
    keptStopped("acme-notes", { name: "Acme Notes", ...row }, sheetsOpen("acme-notes", "ideas"));
  const notOpen = () => screen.queryByText(fill("pluginNotOpen", "Acme Notes"));

  it("says once that the one installed to draw the ideas is shut, and opens it again", async () => {
    store.bodies["a3f1-0002"] = NOTES;
    store.installed = installed();
    setOpen([]);
    show("a3f1-0002");

    expect(await screen.findByLabelText("editor")).toBeTruthy();
    await waitFor(() => expect(notOpen()).toBeTruthy());
    expect(screen.getAllByRole("status").filter((one) => one.dataset.away)).toHaveLength(1);
    await userEvent.click(screen.getByRole("button", { name: t("pluginTurnOn") }));
    await waitFor(() => expect(store.turnedOn).toEqual(["acme-notes"]));
    expect(store.bodies["a3f1-0002"]).toBe(NOTES);
  });

  it.each([
    ["nothing installed draws them", () => null],
    ["the person turned it off", () => installed({ turnedOff: true, stopped: false })],
  ])("shows the ideas as any other document, with no notice, where %s", async (_, kept) => {
    store.bodies["a3f1-0002"] = NOTES;
    store.installed = kept();
    setOpen([]);
    show("a3f1-0002");

    expect(await screen.findByLabelText("editor")).toBeTruthy();
    await waitFor(() => expect(store.listed).toBeGreaterThan(0));
    await act(async () => {});
    expect(notOpen()).toBeNull();
    expect(document.querySelector("[data-away]")).toBeNull();
    expect(store.writes).toEqual([]);
  });

  it.each([
    ["a plain document a new page", "# Compras\n", true],
    ["the ideas nobody draws no new page", NOTES, false],
  ])("offers %s from the / menu", async (_, body, offered) => {
    store.bodies["a3f1-0002"] = body;
    store.asking = null;
    setOpen([]);
    show("a3f1-0002");

    await waitFor(() => expect(store.asking?.kinds).toContain("file"));
    await waitFor(() => expect(editorNow().value).toContain(body.trim().split("\n")[0]));
    await act(async () => {});
    expect((store.asking as Asking | null)?.kinds.includes("newPage")).toBe(offered);
  });

  it("takes the side panel and its button away in focus mode, and brings them back", async () => {
    store.bodies["a3f1-0001"] = "# Compras\n\nleche y pan";
    show("a3f1-0001");
    await screen.findByLabelText("editor");
    expect(screen.getByRole("button", { name: t("asideShow") })).toBeTruthy();
    expect(document.querySelector("[data-focus-count]")).toBeNull();

    act(() => focusTo(true));
    expect(screen.queryByRole("button", { name: t("asideShow") })).toBeNull();
    expect(document.querySelector("[data-focus-count]")?.textContent).toBe("4 words");

    act(() => focusTo(false));
    expect(screen.getByRole("button", { name: t("asideShow") })).toBeTruthy();
  });

  it("leaves focus mode when the open document is closed", async () => {
    store.bodies["a3f1-0001"] = "# Compras";
    const shown = show("a3f1-0001");
    await screen.findByLabelText("editor");
    act(() => focusTo(true));
    shown.rerender(<Docs open={undefined} known={known} onKept={vi.fn()} onError={vi.fn()} />);
    expect(focused()).toBe(false);
  });

  it("says a document is on its way instead of throwing a refusal at the person", async () => {
    store.coming = true;
    const onError = vi.fn();

    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={onError} />);

    await screen.findByText(/bringing this document from the shared folder/i);
    expect(onError).not.toHaveBeenCalled();
  });

  it("takes the bringing notice away when the document is let go", async () => {
    store.coming = true;
    const props = { known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs open="a3f1-0001" {...props} />);
    await screen.findByText(/bringing this document from the shared folder/i);

    rerender(<Docs open={undefined} {...props} />);

    await screen.findByText(/pick a document/i);
    expect(screen.queryByText(/bringing this document from the shared folder/i)).toBeNull();
  });

  it("does not go on saying a document is coming when the next one plainly refused", async () => {
    store.coming = true;
    const onError = vi.fn();
    const props = { known, onKept: vi.fn(), onError };
    const { rerender } = render(<Docs open="a3f1-0001" {...props} />);
    await screen.findByText(/bringing this document from the shared folder/i);

    store.coming = false;
    store.refuse = { code: "documentTooBig", name: "5 MB" };
    rerender(<Docs open="a3f1-0002" {...props} />);

    await waitFor(() => expect(onError).toHaveBeenCalled());
    expect(screen.queryByText(/bringing this document from the shared folder/i)).toBeNull();
  });

  it("opens it by itself once the round has brought it down", async () => {
    store.coming = true;
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await screen.findByText(/bringing this document from the shared folder/i);

    store.coming = false;
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() => screen.getByLabelText("editor"));
    expect(screen.queryByText(/bringing this document from the shared folder/i)).toBeNull();
  });

  it("reads a document again when it is chosen again after it could not be opened", async () => {
    store.refuse = { code: "documentGone", name: "" };
    const onError = vi.fn();
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError };
    const { rerender } = render(<Docs {...props} visit={{}} />);
    await waitFor(() => expect(onError).toHaveBeenCalled());
    expect(screen.queryByLabelText("editor")).toBeNull();

    store.refuse = null;
    rerender(<Docs {...props} visit={{}} />);

    await waitFor(() =>
      expect(screen.getByLabelText("editor")).toHaveProperty("value", "# Compras\n\nleche"),
    );
  });

  it("asks for a document still on its way again when it is chosen again", async () => {
    store.coming = true;
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} visit={{}} />);
    await screen.findByText(/bringing this document from the shared folder/i);

    store.coming = false;
    rerender(<Docs {...props} visit={{}} />);

    await waitFor(() => screen.getByLabelText("editor"));
    expect(screen.queryByText(/bringing this document from the shared folder/i)).toBeNull();
  });

  it("opens the document chosen though the last one is typed in on the way, without choosing it again", async () => {
    const props = { known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} open="a3f1-0001" visit={{}} />);
    await waitFor(() =>
      expect(screen.getByLabelText("editor")).toHaveProperty("value", "# Compras\n\nleche"),
    );

    rerender(<Docs {...props} open="a3f1-0002" visit={{}} />);
    fireEvent.change(screen.getByLabelText("editor"), { target: { value: "# Compras\n\nleches" } });
    await act(() => settled());

    await waitFor(() => expect(screen.getByLabelText("editor")).toHaveProperty("value", "# Notas"));
    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleches"));
  });

  it("says so when something wrote in the document while it was open", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await waitFor(() => screen.getByLabelText("editor"));

    store.bodies["a3f1-0001"] = "# Acta\n\nlo que dejo el asistente.";
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() =>
      expect(screen.getByText(/wrote in this document; what is marked/i)).toBeTruthy(),
    );
    await userEvent.click(screen.getByRole("button", { name: /got it/i }));
    expect(screen.queryByText(/wrote in this document; what is marked/i)).toBeNull();
  });

  it("says nothing when the poll finds only what the person themselves saved", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} fresh={0} />);
    const editor = await waitFor(() => screen.getByLabelText("editor"));

    await userEvent.click(editor);
    await userEvent.keyboard(" y algo mas");
    await waitFor(() => expect(store.writes.length).toBeGreaterThan(0));

    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() => expect(store.reads).toBeGreaterThan(1));
    expect(screen.queryByText(/wrote in this document; what is marked/i)).toBeNull();
  });

  it("still says so about a document it left and came back to", async () => {
    const props = { known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs open="a3f1-0001" {...props} fresh={0} />);
    await waitFor(() => screen.getByLabelText("editor"));

    rerender(<Docs open="a3f1-0002" {...props} fresh={0} />);
    await waitFor(() => expect(store.reads).toBeGreaterThan(1));
    store.bodies["a3f1-0001"] = "# Compras\n\nlo que dejo el asistente.";
    rerender(<Docs open="a3f1-0001" {...props} fresh={0} />);

    await waitFor(() =>
      expect(screen.getByText(/wrote in this document; what is marked/i)).toBeTruthy(),
    );
  });

  it("says nothing when the document was stirred but reads the same", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await waitFor(() => screen.getByLabelText("editor"));

    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() => expect(store.reads).toBeGreaterThan(1));
    expect(screen.queryByText(/wrote in this document; what is marked/i)).toBeNull();
  });

  it("saves over only the words it read, by their print", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    const was = store.bodies["a3f1-0001"];
    render(<Docs {...props} />);
    const editor = await waitFor(() => screen.getByLabelText("editor"));
    await userEvent.click(editor);
    await userEvent.keyboard(" y algo mio");
    await settled();

    expect(store.writes[store.writes.length - 1]?.since).toBe(`print:${was}`);
  });

  it("weaves the words in when something wrote elsewhere in the document meanwhile", async () => {
    store.clash = true;
    store.woven = "# Compras\n\nlo que dejo un agente\n\nleche y algo mio";
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    render(<Docs {...props} />);
    const editor = await waitFor(() => screen.getByLabelText("editor"));
    await userEvent.click(editor);
    await userEvent.keyboard(" y algo mio");

    await waitFor(() =>
      expect((screen.getByLabelText("editor") as HTMLTextAreaElement).value).toContain(
        "lo que dejo un agente",
      ),
    );
    expect(screen.queryByText(/wrote in this document while you had it open/i)).toBeNull();
  });

  it("reads the document again when the person says theirs stands", async () => {
    store.clash = true;
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    render(<Docs {...props} />);
    const editor = await waitFor(() => screen.getByLabelText("editor"));
    await userEvent.click(editor);
    await userEvent.keyboard(" y algo mio");
    await screen.findByText(/wrote in this document while you had it open/i);

    store.bodies["a3f1-0001"] = "# Compras\n\nlo que dejo el otro";
    const reads = store.reads;
    await userEvent.click(screen.getByRole("button", { name: /Read it again|Volver a leerlo/ }));

    await waitFor(() => expect(store.reads).toBeGreaterThan(reads));
    await waitFor(() =>
      expect(screen.queryByText(/wrote in this document while you had it open/i)).toBeNull(),
    );
  });

  it("changes nothing when the person backs out of reading it again", async () => {
    store.clash = true;
    store.agrees = false;
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    render(<Docs {...props} />);
    const editor = await waitFor(() => screen.getByLabelText("editor"));
    await userEvent.click(editor);
    await userEvent.keyboard(" y algo mio");
    await screen.findByText(/wrote in this document while you had it open/i);

    const reads = store.reads;
    await userEvent.click(screen.getByRole("button", { name: /Read it again|Volver a leerlo/ }));

    expect(store.reads).toBe(reads);
    expect(screen.getByText(/wrote in this document while you had it open/i)).toBeTruthy();
  });

  it("does not read the document again when the parent renders with the same words", async () => {
    store.delays = [];
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} />);
    await waitFor(() => expect(store.reads).toBeGreaterThan(0));
    await waitFor(() => screen.getByLabelText("editor"));
    const reads = store.reads;

    for (let turn = 0; turn < 5; turn += 1) rerender(<Docs {...props} />);

    expect(store.reads).toBe(reads);
  });

  it("says when a document carries more attachments than it can draw briskly", async () => {
    const { MANY } = await import("../previews");
    store.bodies["a3f1-0001"] = Array.from(
      { length: MANY + 1 },
      (_, i) => `[uno ${i}](<attachments/ab/uno${i}.pdf>)`,
    ).join("\n\n");
    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />);

    await waitFor(() => screen.getByText(/adjuntos a la vista|attachments in view/));
  });

  it("says nothing about a document that carries only a few", async () => {
    const { MANY } = await import("../previews");
    store.bodies["a3f1-0001"] = Array.from(
      { length: MANY },
      (_, i) => `[uno ${i}](<attachments/ab/uno${i}.pdf>)`,
    ).join("\n\n");
    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />);

    await waitFor(() => screen.getByLabelText("editor"));

    expect(screen.queryByText(/adjuntos a la vista|attachments in view/)).toBeNull();
  });

  it("opens a document that carries html ready to write, warning of nothing and rewriting nothing", async () => {
    store.bodies["a3f1-0001"] = "# Compras\n\n<div>algo</div>";
    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />);

    const editor = await screen.findByLabelText("editor");
    expect(editor.hasAttribute("readonly")).toBe(false);
    await settled();
    expect(store.writes).toHaveLength(0);
  });

  it("says nothing when the document is made of what the editor writes", async () => {
    store.bodies["a3f1-0001"] = "# Compras\n\nleche y pan";
    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />);
    await waitFor(() => screen.getByLabelText("editor"));

    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("opens the other document when a reference asks for it", async () => {
    store.bodies = {
      "a3f1-0001": "# Compras\n\nver [Notas](tisty:doc/a3f1-0002)",
      "a3f1-0002": "# Notas\n\nlo otro",
    };
    const props = { known, onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs open="a3f1-0001" {...props} />);
    await waitFor(() =>
      expect((screen.getByLabelText("editor") as HTMLTextAreaElement).value).toContain("Compras"),
    );

    rerender(<Docs open="a3f1-0002" {...props} />);

    await waitFor(() =>
      expect((screen.getByLabelText("editor") as HTMLTextAreaElement).value).toContain("Notas"),
    );
  });

  it("says which document is on screen, not which one was asked for", async () => {
    const onShown = vi.fn();
    store.delays = [];
    const { rerender } = render(
      <Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} onShown={onShown} />,
    );
    await waitFor(() => expect(onShown).toHaveBeenCalledWith("a3f1-0001"));

    onShown.mockClear();
    rerender(
      <Docs open="a3f1-0002" known={known} onKept={vi.fn()} onError={vi.fn()} onShown={onShown} />,
    );

    expect(onShown).not.toHaveBeenCalledWith("a3f1-0002");
    await waitFor(() => expect(onShown).toHaveBeenCalledWith("a3f1-0002"));
  });

  it("finishes writing before the app is allowed to leave", async () => {
    store.delays = [120];
    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />);
    const editor = await screen.findByLabelText("editor");
    await userEvent.clear(editor);
    await userEvent.type(editor, "sin guardar todavía");

    await settled();

    expect(store.bodies["a3f1-0001"]).toBe("sin guardar todavía");
  });

  it("waits for a document left behind, not only the one on screen", async () => {
    store.delays = [400, 10];
    const { rerender } = render(
      <Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />,
    );
    const first = await screen.findByLabelText("editor");
    await userEvent.clear(first);
    await userEvent.type(first, "lo de A");

    rerender(<Docs open="a3f1-0002" known={known} onKept={vi.fn()} onError={vi.fn()} />);
    await waitFor(() =>
      expect((screen.getByLabelText("editor") as HTMLTextAreaElement).value).toBe("# Notas"),
    );
    await userEvent.clear(screen.getByLabelText("editor"));
    await userEvent.type(screen.getByLabelText("editor"), "lo de B");

    await settled();

    expect(store.bodies["a3f1-0002"]).toBe("lo de B");
    expect(store.bodies["a3f1-0001"]).toBe("lo de A");
  });

  it("keeps the last keystroke when a slow save lands after it", async () => {
    store.delays = [250];
    const { rerender } = render(
      <Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />,
    );
    const editor = await screen.findByLabelText("editor");

    await userEvent.clear(editor);
    await userEvent.type(editor, "uno");
    await new Promise((go) => setTimeout(go, 720));
    await userEvent.type(editor, " dos");
    await new Promise((go) => setTimeout(go, 300));

    rerender(<Docs open="a3f1-0002" known={known} onKept={vi.fn()} onError={vi.fn()} />);

    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("uno dos"));
  });

  it("never lands two saves of one document out of order", async () => {
    store.delays = [250, 10];
    show("a3f1-0001");
    const editor = await screen.findByLabelText("editor");

    await userEvent.clear(editor);
    await userEvent.type(editor, "uno");
    await new Promise((go) => setTimeout(go, 720));
    await userEvent.type(editor, " dos");
    await new Promise((go) => setTimeout(go, 750));

    await waitFor(() => expect(store.writes.length).toBeGreaterThan(1));
    await new Promise((go) => setTimeout(go, 400));
    expect(store.bodies["a3f1-0001"]).toBe("uno dos");
  });

  it("saves the words read once typing comes back to them while a save is on its way", async () => {
    store.delays = [250];
    show("a3f1-0001");
    const editor = await screen.findByLabelText("editor");
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y" } });
    await act(() => vi.advanceTimersByTimeAsync(720));
    expect(store.writes).toHaveLength(1);

    fireEvent.change(editor, { target: { value: "# Compras\n\nleche" } });
    await act(() => vi.advanceTimersByTimeAsync(2000));

    expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche");
    expect(await leftUnsaved()).toBe(false);
  });

  it("closes a document the sidebar stopped pointing at, and stops writing to it", async () => {
    const { rerender } = render(
      <Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />,
    );
    const editor = await screen.findByLabelText("editor");
    await userEvent.type(editor, "!");

    rerender(<Docs known={known} onKept={vi.fn()} onError={vi.fn()} />);

    await waitFor(() => expect(screen.queryByLabelText("editor")).toBeNull());
    await new Promise((go) => setTimeout(go, 900));
    expect(store.writes.filter((one) => one.id === "a3f1-0001")).toHaveLength(0);
  });

  it("lets go of a document that is no longer there", async () => {
    const { rerender } = render(
      <Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />,
    );
    await screen.findByLabelText("editor");

    rerender(
      <Docs
        open="a3f1-0001"
        known={known.filter((one) => one.file !== "a3f1-0001")}
        onKept={vi.fn()}
        onError={vi.fn()}
      />,
    );

    await waitFor(() => expect(screen.queryByLabelText("editor")).toBeNull());
  });

  it("opens the file a registry entry points at, not the entry itself", async () => {
    show("a3f1-0002");

    const editor = await screen.findByLabelText("editor");
    expect((editor as HTMLTextAreaElement).value).toBe("# Notas");
  });

  it("opens the one the sidebar asked for", async () => {
    show("a3f1-0001");

    const editor = await screen.findByLabelText("editor");
    expect((editor as HTMLTextAreaElement).value).toBe("# Compras\n\nleche");
  });

  it("waits to be asked, rather than opening something on its own", async () => {
    show();

    expect(await screen.findByText(/Pick a document/)).toBeTruthy();
    expect(screen.queryByLabelText("editor")).toBeNull();
  });

  it("keeps what was written once the typing settles", async () => {
    show("a3f1-0001");
    const editor = await screen.findByLabelText("editor");

    await userEvent.clear(editor);
    await userEvent.type(editor, "# Compras del mes");

    await waitFor(() => expect(store.writes.length).toBeGreaterThan(0), { timeout: 3000 });
    expect(store.writes[store.writes.length - 1]?.body).toBe("# Compras del mes");
  });

  it("writes the words as they were read once a change to them was already kept", async () => {
    show("a3f1-0001");
    const editor = await screen.findByLabelText("editor");

    await userEvent.type(editor, " y pan");
    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche y pan"), {
      timeout: 3000,
    });
    await userEvent.clear(editor);
    await userEvent.type(editor, "# Compras{enter}{enter}leche");

    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche"), {
      timeout: 3000,
    });
  });

  it("hands the new title back, so the sidebar can follow", async () => {
    const kept = vi.fn();
    show("a3f1-0001", kept);
    const editor = await screen.findByLabelText("editor");

    await userEvent.clear(editor);
    await userEvent.type(editor, "# Otra cosa");

    await waitFor(() => expect(kept).toHaveBeenCalled(), { timeout: 3000 });
    expect(kept.mock.calls[kept.mock.calls.length - 1][0]).toEqual({
      id: "a3f1-0001",
      title: "Otra cosa",
    });
  });

  it("writes what was pending before opening another one", async () => {
    const view = show("a3f1-0001");
    const editor = await screen.findByLabelText("editor");
    await userEvent.clear(editor);
    await userEvent.type(editor, "a medias");

    view.rerender(<Docs open="a3f1-0002" known={known} onKept={vi.fn()} onError={vi.fn()} />);

    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("a medias"), { timeout: 3000 });
  });
});

describe("a save that never answers", () => {
  beforeEach(() => {
    store.woven = null;
    store.bodies = { "a3f1-0001": "# Compras\n\nleche", "a3f1-0002": "# Notas" };
    store.writes = [];
    store.merges = [];
    store.troubles = [];
    store.reads = 0;
    store.delays = [];
    store.mute = false;
    store.shape = null;
    store.clash = false;
    store.agrees = true;
    store.coming = false;
    store.refuse = null;
    store.hang = null;
    store.moved = null;
  });

  const props = { known, onKept: vi.fn(), onError: vi.fn() };
  const turnOf = (at: number) => store.writes[at]?.turn as SaveTurn;
  const shown = () => (screen.getByLabelText("editor") as HTMLTextAreaElement).value;

  it("says it stopped, keeps the words, and sends them again with a newer turn", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.hang = "lost";
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await act(() => vi.advanceTimersByTimeAsync(800));
    expect(store.writes).toHaveLength(1);
    expect(screen.queryByText(t("saveStuck"))).toBeNull();

    await act(() => vi.advanceTimersByTimeAsync(PATIENCE));
    expect(await screen.findByText(t("saveStuck"))).toBeTruthy();
    expect(store.troubles).toContain("saveStuck");

    store.hang = null;
    await userEvent.click(screen.getByRole("button", { name: t("tryAgain") }));

    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche y pan"));
    expect(turnOf(1).hand).toBe(turnOf(0).hand);
    expect(turnOf(1).n).toBeGreaterThan(turnOf(0).n);
    await waitFor(() => expect(screen.queryByText(t("saveStuck"))).toBeNull());
  });

  it("opens the document again with the words still to save, and sends them", async () => {
    const { rerender } = render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.hang = "lost";
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    rerender(<Docs {...props} open="a3f1-0002" />);
    await waitFor(() => expect(shown()).toBe("# Notas"));
    store.hang = null;
    fireEvent.change(screen.getByLabelText("editor"), { target: { value: "# Notas\n\nuna" } });
    await act(() => vi.advanceTimersByTimeAsync(PATIENCE));

    rerender(<Docs {...props} open="a3f1-0001" />);

    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche y pan"));
    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche y pan"));
    expect(store.bodies["a3f1-0002"]).toBe("# Notas\n\nuna");
  });

  it("weaves from the words that landed when their answer never came back", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.hang = "lands";
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await act(() => vi.advanceTimersByTimeAsync(800));
    await act(() => vi.advanceTimersByTimeAsync(PATIENCE));
    await screen.findByText(t("saveStuck"));

    store.hang = null;
    store.moved = { code: "documentMoved", landed: turnOf(0).n };
    store.woven = "# Compras\n\nleche";
    fireEvent.change(screen.getByLabelText("editor"), { target: { value: "# Compras\n\nleche" } });
    await act(() => vi.advanceTimersByTimeAsync(800));

    await waitFor(() => expect(store.merges).toHaveLength(1));
    expect(store.merges[0]).toMatchObject({
      base: "# Compras\n\nleche y pan",
      mine: "# Compras\n\nleche",
      turn: turnOf(1),
    });
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(screen.queryByRole("button", { name: t("docStirredGone") })).toBeNull();
  });

  it("keeps the words of a document left behind whose save was refused, and shows them again", async () => {
    const { rerender } = render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.clash = true;
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    rerender(<Docs {...props} open="a3f1-0002" />);
    await waitFor(() => expect(shown()).toBe("# Notas"));
    await waitFor(() => expect(store.writes.map((one) => one.id)).toContain("a3f1-0001"));
    store.clash = false;
    fireEvent.change(screen.getByLabelText("editor"), { target: { value: "# Notas\n\nuna" } });
    await act(() => vi.advanceTimersByTimeAsync(800));

    rerender(<Docs {...props} open="a3f1-0001" />);

    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche y pan"));
    expect(screen.queryByText(t("saveStuck"))).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(800));
    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche y pan"));
  });

  it("keeps words a save refused for good aside: told once, never sent again, offered back over the disk", async () => {
    const onError = vi.fn();
    const { rerender } = render(<Docs {...props} onError={onError} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.barred = "documentLocked";
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await act(() => vi.advanceTimersByTimeAsync(800));
    await waitFor(() => expect(onError).toHaveBeenCalledWith(t("documentLocked")));
    expect(await screen.findByText(t("asideKept"))).toBeTruthy();
    expect(await leftUnsaved()).toBe(false);
    rerender(<Docs {...props} onError={onError} open="a3f1-0002" />);
    await waitFor(() => expect(shown()).toBe("# Notas"));
    expect(screen.queryByText(t("asideKept"))).toBeNull();

    rerender(<Docs {...props} onError={onError} open="a3f1-0001" />);

    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche"));
    await act(() => vi.advanceTimersByTimeAsync(800));
    expect(store.writes).toHaveLength(1);
    expect(onError).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole("button", { name: t("asideRecover") }));
    expect(screen.getByRole<HTMLTextAreaElement>("textbox", { name: t("asideTitle") }).value).toBe(
      "# Compras\n\nleche y pan",
    );
    store.barred = null;
    await userEvent.click(screen.getByRole("button", { name: t("asidePutBack") }));

    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche y pan"));
    await act(() => vi.advanceTimersByTimeAsync(800));
    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche y pan"));
    expect(screen.queryByText(t("asideKept"))).toBeNull();
    expect(asideWords("a3f1-0001")).toBeUndefined();
  });

  it("lets words kept aside go for good only once the person says so", async () => {
    setAside("a3f1-0001", "# Compras\n\nlo de antes");
    render(<Docs {...props} open="a3f1-0001" />);
    await userEvent.click(await screen.findByRole("button", { name: t("asideDiscard") }));

    await waitFor(() => expect(screen.queryByText(t("asideKept"))).toBeNull());
    expect(asideWords("a3f1-0001")).toBeUndefined();
    expect(shown()).toBe("# Compras\n\nleche");
  });

  it("keeps aside the words of 'save mine anyway' refused for good, though nothing was held", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.clash = true;
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await screen.findByText(t("documentMoved"));
    fireEvent.change(screen.getByLabelText("editor"), { target: { value: "# Compras\n\nleche" } });
    store.barred = "documentLocked";

    await userEvent.click(screen.getByRole("button", { name: t("clashSave") }));

    expect(await screen.findByText(t("asideKept"))).toBeTruthy();
    expect(asideWords("a3f1-0001")).toBe("# Compras\n\nleche");
  });

  it("lets go of refused words once the person types back what was read", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.clash = true;
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await screen.findByText(t("documentMoved"));
    expect(unansweredWords("a3f1-0001")).toBe("# Compras\n\nleche y pan");

    fireEvent.change(screen.getByLabelText("editor"), { target: { value: "# Compras\n\nleche" } });

    expect(unansweredWords("a3f1-0001")).toBeUndefined();
    expect(await leftUnsaved()).toBe(false);
  });

  it("tells closing its words are not saved while a refused save still holds them", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.clash = true;
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await screen.findByText(t("documentMoved"));

    expect(await leftUnsaved()).toBe(true);
    store.clash = false;
    expect(await leftUnsaved()).toBe(false);
  });

  it("does not go back over words a stuck save still holds, and says why without asking first", async () => {
    store.before = {};
    store.backs = [];
    const onError = vi.fn();
    const { rerender } = render(<Docs {...props} onError={onError} open="a3f1-0001" fresh={0} />);
    await screen.findByLabelText("editor");
    store.bodies["a3f1-0001"] = "# Compras\n\nlo que dejo el agente";
    store.before["a3f1-0001"] = "# Compras\n\nlo que habia antes";
    rerender(<Docs {...props} onError={onError} open="a3f1-0001" fresh={1} />);
    await waitFor(() => expect(shown()).toBe("# Compras\n\nlo que dejo el agente"));
    store.hang = "lost";
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nlo que dejo el agente y lo mio" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));
    await act(() => vi.advanceTimersByTimeAsync(PATIENCE));
    await screen.findByText(t("saveStuck"));
    store.agrees = false;

    await userEvent.click(screen.getByRole("button", { name: t("docStirredBack") }));

    await waitFor(() => expect(onError).toHaveBeenCalledWith(t("unsavedStays")));
    expect(store.backs).toEqual([]);
    expect(shown()).toBe("# Compras\n\nlo que dejo el agente y lo mio");
    expect(unansweredWords("a3f1-0001")).toBe("# Compras\n\nlo que dejo el agente y lo mio");
    store.hang = null;
    await userEvent.click(screen.getByRole("button", { name: t("tryAgain") }));
    await waitFor(() =>
      expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nlo que dejo el agente y lo mio"),
    );
  });

  it("asks which words stand, weaving nothing, when the save that landed is one it no longer keeps", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    await screen.findByLabelText("editor");
    store.hang = "lost";
    for (const more of [" y pan", " y pan y sal", " y pan y sal y te"]) {
      fireEvent.change(screen.getByLabelText("editor"), {
        target: { value: `# Compras\n\nleche${more}` },
      });
      await act(() => vi.advanceTimersByTimeAsync(800));
      await act(() => vi.advanceTimersByTimeAsync(PATIENCE));
    }
    expect(store.writes).toHaveLength(3);
    store.hang = null;
    store.moved = { code: "documentMoved", landed: turnOf(1).n };
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nleche y pan y sal y te y miel" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));

    expect(await screen.findByText(t("documentMoved"))).toBeTruthy();
    expect(store.merges).toHaveLength(0);
    expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche");
    await userEvent.click(screen.getByRole("button", { name: t("clashSave") }));
    await waitFor(() =>
      expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche y pan y sal y te y miel"),
    );
  });

  it("weaves from the disk it read again, not from a stuck save it remembered before", async () => {
    const { rerender } = render(<Docs {...props} open="a3f1-0001" />);
    await screen.findByLabelText("editor");
    store.hang = "lost";
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nleche y pan" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));
    await act(() => vi.advanceTimersByTimeAsync(PATIENCE));
    store.hang = null;
    store.barred = "documentLocked";
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nleche y pan y sal" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));
    store.barred = null;
    rerender(<Docs {...props} open="a3f1-0002" />);
    await waitFor(() => expect(shown()).toBe("# Notas"));
    store.bodies["a3f1-0001"] = "# Compras\n\nleche y pan\n\nde otro equipo";
    rerender(<Docs {...props} open="a3f1-0001" />);
    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche y pan\n\nde otro equipo"));

    store.moved = { code: "documentMoved", landed: turnOf(0).n };
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nleche y pan\n\nde otro equipo\n\ny miel" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));

    await waitFor(() => expect(store.merges).toHaveLength(1));
    expect(store.merges[0].base).toBe("# Compras\n\nleche y pan\n\nde otro equipo");
    await userEvent.click(await screen.findByRole("button", { name: t("clashSave") }));
    await waitFor(() =>
      expect(store.bodies["a3f1-0001"]).toBe(
        "# Compras\n\nleche y pan\n\nde otro equipo\n\ny miel",
      ),
    );
  });

  it("asks which words stand, weaving nothing, after a save that broke and may have written", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    await screen.findByLabelText("editor");
    store.moved = { code: "internal" };
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nleche y pan" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));
    store.moved = { code: "documentMoved" };
    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nleche y pan y sal" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));

    expect(await screen.findByText(t("documentMoved"))).toBeTruthy();
    expect(store.merges).toHaveLength(0);
    await userEvent.click(screen.getByRole("button", { name: t("clashSave") }));
    await waitFor(() => expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche y pan y sal"));
  });

  it("weaves from what it read when the save that landed is one that answered", async () => {
    render(<Docs {...props} open="a3f1-0001" />);
    const editor = await screen.findByLabelText("editor");
    store.moved = { code: "documentMoved", landed: 1 };
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await act(() => vi.advanceTimersByTimeAsync(800));

    await waitFor(() => expect(store.merges).toHaveLength(1));
    expect(store.merges[0].base).toBe("# Compras\n\nleche");
  });
});

describe("a document that moved on disk while it was open", () => {
  beforeEach(() => {
    store.bodies = { "a3f1-0001": "# Compras\n\nleche" };
    store.writes = [];
    store.reads = 0;
    store.delays = [];
    store.mute = false;
    store.shape = null;
    store.agrees = true;
    store.before = {};
    store.backs = [];
  });

  it("reads it again when something wrote beside the window", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn(), fresh: 0 };
    const { rerender } = render(<Docs {...props} />);
    await waitFor(() => expect(screen.getByLabelText("editor")).toHaveProperty("value"));

    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\npan";
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() =>
      expect(screen.getByLabelText<HTMLTextAreaElement>("editor").value).toContain("pan"),
    );
  });

  it("does not look for a copy to go back to again when the round left the words as they were", async () => {
    const props = { open: "a3f1-0001", onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} known={known} fresh={0} />);
    await waitFor(() => expect(screen.getByLabelText("editor")).toHaveProperty("value"));
    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\npan";
    rerender(<Docs {...props} known={known} fresh={1} />);
    await screen.findByRole("button", { name: t("docStirredSee") });
    await waitFor(() => expect(store.backables).toBeGreaterThan(0));
    const looked = store.backables;

    const again = known.map((one) => ({ ...one }));
    rerender(<Docs {...props} known={again} fresh={2} />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(500);
    });

    expect(store.reads).toBeGreaterThan(0);
    expect(store.backables).toBe(looked);
  });

  it("lands a round's words though the list behind it refreshes while they are read", async () => {
    const props = { open: "a3f1-0001", onKept: vi.fn(), onError: vi.fn() };
    const { rerender } = render(<Docs {...props} known={known} fresh={0} />);
    await waitFor(() => expect(screen.getByLabelText("editor")).toHaveProperty("value"));
    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\nlo que dejo un agente";
    rerender(<Docs {...props} known={known} fresh={1} />);
    rerender(<Docs {...props} known={[...known]} fresh={1} />);
    await waitFor(() =>
      expect(screen.getByLabelText<HTMLTextAreaElement>("editor").value).toContain(
        "lo que dejo un agente",
      ),
    );
  });

  it("lets the mark of what changed fade, while the notice stays until it is seen", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn(), fresh: 0 };
    const { rerender } = render(<Docs {...props} />);
    await waitFor(() => expect(screen.getByLabelText("editor")).toHaveProperty("value"));
    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\npan";
    rerender(<Docs {...props} fresh={1} />);
    await screen.findByRole("button", { name: t("docStirredSee") });
    // The mark's timer may be set only after the clock moved, and waitFor's own deadline runs on that fake clock too.
    const marked = () => screen.queryByRole("button", { name: t("docStirredSee") });
    for (let step = 0; step < 5 && marked(); step++) {
      await act(async () => {
        vi.advanceTimersByTime(MARKED_FOR + 100);
      });
    }
    expect(marked()).toBeNull();
    expect(screen.queryByText(/what is marked/i)).toBeNull();
    expect(screen.getByText(t("docStirredFaded"))).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: t("docStirredAgain") }));
    expect(screen.getByRole("button", { name: t("docStirredSee") })).toBeTruthy();
    expect(screen.getByText(/what is marked/i)).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: t("docStirredGone") }));
    expect(screen.queryByRole("button", { name: t("docStirredAgain") })).toBeNull();
  });

  it("offers to show what something wrote beside the window", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn(), fresh: 0 };
    const { rerender } = render(<Docs {...props} />);
    await waitFor(() => expect(screen.getByLabelText("editor")).toHaveProperty("value"));
    expect(screen.queryByRole("button", { name: t("docStirredSee") })).toBeNull();

    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\npan";
    rerender(<Docs {...props} fresh={1} />);

    await screen.findByRole("button", { name: t("docStirredSee") });
    await userEvent.click(screen.getByRole("button", { name: t("docStirredGone") }));
    expect(screen.queryByRole("button", { name: t("docStirredSee") })).toBeNull();
  });

  it("leaves the words on screen alone when a round reads back the same ones", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn(), fresh: 0 };
    const { rerender } = render(<Docs {...props} />);
    const editor = await screen.findByLabelText<HTMLTextAreaElement>("editor");
    await waitFor(() => expect(editor.value).toBe("# Compras\n\nleche"));
    const reads = store.reads;

    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n";
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() => expect(store.reads).toBeGreaterThan(reads));
    expect(editor.value).toBe("# Compras\n\nleche");
  });

  it("does not throw away what is still being typed", async () => {
    const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn(), fresh: 0 };
    const { rerender } = render(<Docs {...props} />);
    const editor = await screen.findByLabelText<HTMLTextAreaElement>("editor");
    await userEvent.type(editor, " y huevos");

    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\npan";
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() =>
      expect(screen.getByLabelText<HTMLTextAreaElement>("editor").value).toContain("y huevos"),
    );
    await settled();
  });

  it("does not write over what arrived while it was being typed in", async () => {
    store.clash = true;
    const onError = vi.fn();
    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={onError} />);
    const editor = await screen.findByLabelText("editor");
    await userEvent.type(editor, " y pan");

    await settled();

    await waitFor(() => screen.getByText(/mientras lo tenías abierto|while you had it open/));
    expect(store.bodies["a3f1-0001"]).not.toContain("y pan");
    expect(onError).not.toHaveBeenCalled();
  });

  it("writes it whole when the person says theirs is the one that stands", async () => {
    store.clash = true;
    render(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} />);
    const editor = await screen.findByLabelText("editor");
    await userEvent.type(editor, " y pan");
    await settled();
    await waitFor(() => screen.getByText(/mientras lo tenías abierto|while you had it open/));

    await userEvent.click(screen.getByText(/de todos modos|anyway/));
    await settled();

    expect(store.stood).toHaveLength(1);
    expect(store.bodies["a3f1-0001"]).toContain("y pan");
    expect(screen.queryByText(/mientras lo tenías abierto|while you had it open/)).toBeNull();
  });

  it("puts back what a document said before, when something else wrote in it", async () => {
    const { rerender } = render(
      <Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} fresh={0} />,
    );
    await screen.findByLabelText("editor");
    store.bodies["a3f1-0001"] = "# Compra\n\nlo que dejo el agente";
    store.before["a3f1-0001"] = "# Compra\n\nlo que habia antes";
    rerender(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} fresh={1} />);
    await waitFor(() => screen.getByText(/Algo escribió en este|Something wrote in this/));

    await userEvent.click(await screen.findByText(/Volver a lo que decía|Put back what it said/));

    await waitFor(() =>
      expect(screen.getByLabelText<HTMLTextAreaElement>("editor").value).toContain(
        "lo que habia antes",
      ),
    );
    expect(store.backs).toEqual(["a3f1-0001"]);
    expect(screen.queryByText(/Algo escribió en este|Something wrote in this/)).toBeNull();
  });

  it("does not offer to go back when what is kept is not one step behind", async () => {
    const { rerender } = render(
      <Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} fresh={0} />,
    );
    await screen.findByLabelText("editor");
    store.bodies["a3f1-0001"] = "# Compra\n\notra cosa";
    rerender(<Docs open="a3f1-0001" known={known} onKept={vi.fn()} onError={vi.fn()} fresh={1} />);

    await waitFor(() => screen.getByText(/Algo escribió en este|Something wrote in this/));

    expect(screen.queryByText(/Volver a lo que decía|Put back what it said/)).toBeNull();
    expect(store.backs).toEqual([]);
  });
});

describe("a document written from another window of the app", () => {
  beforeEach(() => {
    store.woven = null;
    store.seen = undefined;
    store.bodies = { "a3f1-0001": "# Compras\n\nleche" };
    store.writes = [];
    store.merges = [];
    store.reads = 0;
    store.delays = [];
    store.mute = false;
    store.shape = null;
    store.clash = false;
    store.hang = null;
    store.moved = null;
    store.agrees = true;
    store.before = {};
    store.backs = [];
    store.backables = 0;
  });

  const props = { open: "a3f1-0001", known, onKept: vi.fn(), onError: vi.fn() };
  const shown = () => screen.getByLabelText<HTMLTextAreaElement>("editor").value;
  const bar = () => screen.queryByText(/Algo escribió en este|Something wrote in this/);
  const printOf = (body: string) => `print:${body}`;

  it("reads its own write back without telling it was somebody else", async () => {
    const was = "# Compras\n\nleche";
    const now = "# Compras\n\nleche\n\npan";
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await waitFor(() => expect(shown()).toBe(was));

    store.bodies["a3f1-0001"] = now;
    heardStirred({ file: "a3f1-0001", was: printOf(was), print: printOf(now) });
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() => expect(shown()).toBe(now));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(bar()).toBeNull();
  });

  it("still tells of a write that came with no print to match", async () => {
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche"));

    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\nsal";
    heardStirred(undefined);
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() => expect(bar()).toBeTruthy());
  });

  it("still tells of a write whose print is not the one read back", async () => {
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche"));

    store.bodies["a3f1-0001"] = "# Compras\n\nleche\n\nte";
    heardStirred({
      file: "a3f1-0001",
      was: printOf("# Compras\n\nleche"),
      print: printOf("# Compras\n\nleche\n\notra"),
    });
    rerender(<Docs {...props} fresh={1} />);

    await waitFor(() => expect(bar()).toBeTruthy());
  });

  const typedOverAWrite = async (seen: string) => {
    render(<Docs {...props} />);
    const editor = await screen.findByLabelText("editor");
    store.moved = { code: "documentMoved", landed: 1 };
    store.woven = "# Compras\n\nleche y pan\n\nbarra";
    store.seen = seen;
    fireEvent.change(editor, { target: { value: "# Compras\n\nleche y pan" } });
    await act(() => vi.advanceTimersByTimeAsync(800));
    await waitFor(() => expect(store.merges).toHaveLength(1));
    await act(() => vi.advanceTimersByTimeAsync(0));
  };

  it("weaves its typing over its own write without telling it was somebody else", async () => {
    const own = "# Compras\n\nleche\n\nbarra";
    heardStirred({
      file: "a3f1-0001",
      was: printOf("# Compras\n\nleche"),
      print: printOf(own),
    });

    await typedOverAWrite(printOf(own));

    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche y pan\n\nbarra"));
    expect(bar()).toBeNull();
  });

  it("tells of the weave when what it wove over was not its own write", async () => {
    heardStirred({
      file: "a3f1-0001",
      was: printOf("# Compras\n\nleche"),
      print: printOf("# Compras\n\nleche\n\nbarra"),
    });

    await typedOverAWrite(printOf("# Compras\n\nleche\n\nde un agente"));

    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche y pan\n\nbarra"));
    expect(bar()).toBeTruthy();
  });

  it("stops offering to go back once the words typed over what somebody wrote are saved", async () => {
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche"));
    store.bodies["a3f1-0001"] = "# Compras\n\nlo que dejo el agente";
    store.before["a3f1-0001"] = "# Compras\n\nlo que habia antes";
    rerender(<Docs {...props} fresh={1} />);
    const back = () => screen.queryByText(/Volver a lo que decía|Put back what it said/);
    await waitFor(() => expect(back()).toBeTruthy());

    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nlo que dejo el agente y mas" },
    });
    expect(back()).toBeTruthy();
    delete store.before["a3f1-0001"];
    await act(() => vi.advanceTimersByTimeAsync(800));

    await waitFor(() => expect(store.writes).toHaveLength(1));
    await waitFor(() => expect(back()).toBeNull());
    expect(bar()).toBeTruthy();
  });

  it("asks again whether it can go back after its own save", async () => {
    const { rerender } = render(<Docs {...props} fresh={0} />);
    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche"));
    store.bodies["a3f1-0001"] = "# Compras\n\nlo que dejo el agente";
    rerender(<Docs {...props} fresh={1} />);
    await waitFor(() => expect(bar()).toBeTruthy());
    await waitFor(() => expect(store.backables).toBeGreaterThan(0));
    const asked = store.backables;

    fireEvent.change(screen.getByLabelText("editor"), {
      target: { value: "# Compras\n\nlo que dejo el agente y mas" },
    });
    await act(() => vi.advanceTimersByTimeAsync(800));

    await waitFor(() => expect(store.writes).toHaveLength(1));
    await waitFor(() => expect(store.backables).toBeGreaterThan(asked));
  });

  it("does not offer to go back over its own weave", async () => {
    const own = "# Compras\n\nleche\n\nbarra";
    store.before["a3f1-0001"] = "# Compras\n\nlo que habia antes";
    heardStirred({
      file: "a3f1-0001",
      was: printOf("# Compras\n\nleche"),
      print: printOf(own),
    });

    await typedOverAWrite(printOf(own));

    await waitFor(() => expect(shown()).toBe("# Compras\n\nleche y pan\n\nbarra"));
    expect(screen.queryByText(/Volver a lo que decía|Put back what it said/)).toBeNull();
  });
});

describe("files brought into a document being written", () => {
  beforeEach(() => {
    store.bodies = { "a3f1-0001": "# Compras\n\nleche" };
    store.picked = null;
    store.asking = null;
    store.refuse = null;
    store.coming = false;
  });

  it("attaches what the file dialog picks and hands it back as one block", async () => {
    render(<Docs open="a3f1-0001" known={known} onKept={() => {}} onError={() => {}} />);
    await waitFor(() => expect(store.asking?.kinds).toContain("file"));
    store.picked = ["a.png", "b.pdf"];
    const put = vi.fn(() => true);
    store.asking?.ask("file", { x: 0, y: 0 }, put, false, "Notas ");
    await waitFor(() => expect(put).toHaveBeenCalledWith("![a.png](a.png)\n\n![b.pdf](b.pdf)"));
  });

  it("asks for a title before a file becomes a document's first line, and refuses one too big", async () => {
    const errors: string[] = [];
    render(
      <Docs
        open="a3f1-0001"
        known={known}
        onKept={() => {}}
        onError={(said) => errors.push(String(said))}
      />,
    );
    await waitFor(() => expect(store.asking?.kinds).toContain("file"));
    store.asking?.ask("file", { x: 0, y: 0 }, () => true, true, "");
    expect(errors).toEqual([t("fileNeedsTitle")]);
    const huge = new File(["x"], "video.mp4");
    Object.defineProperty(huge, "size", { value: 2 * 1024 * 1024 * 1024 });
    expect(await store.asking?.pasted?.([huge])).toBe("");
    expect(errors).toHaveLength(2);
    store.asking?.lost?.();
    expect(errors[2]).toBe(t("attachmentLost"));
  });

  it("says the files were lost when the block closed while the dialog was open", async () => {
    const errors: string[] = [];
    render(
      <Docs
        open="a3f1-0001"
        known={known}
        onKept={() => {}}
        onError={(said) => errors.push(String(said))}
      />,
    );
    await waitFor(() => expect(store.asking?.kinds).toContain("file"));
    store.picked = ["a.png"];
    store.asking?.ask("file", { x: 0, y: 0 }, () => false, false, "Notas ");
    await waitFor(() => expect(errors).toEqual([t("attachmentLost")]));
  });

  it("keeps pasted files as attachments, and says so when one cannot be kept", async () => {
    const errors: string[] = [];
    render(
      <Docs
        open="a3f1-0001"
        known={known}
        onKept={() => {}}
        onError={(said) => errors.push(String(said))}
      />,
    );
    await waitFor(() => expect(store.asking?.pasted).toBeTruthy());
    const kept = await store.asking?.pasted?.([new File(["x"], "captura.png")]);
    expect(kept).toBe("![captura.png](captura.png)");
    const lost = await store.asking?.pasted?.([new File(["x"], "roto.png")]);
    expect(lost).toBe("");
    expect(errors).toHaveLength(1);
  });
});

describe("a diagram made from the / menu", () => {
  beforeEach(() => {
    store.bodies = { "a3f1-0001": "# Compras\n\nleche" };
    store.writes = [];
    store.asking = null;
    store.refuse = null;
    store.coming = false;
    store.clash = false;
    store.delays = [];
  });

  it("opens a new task's field where it was asked, naming the document and the words above", async () => {
    const errors: string[] = [];
    store.captured = [];
    render(
      <Docs
        open="a3f1-0001"
        known={known}
        onKept={() => {}}
        onError={(said) => errors.push(String(said))}
      />,
    );
    await waitFor(() => expect(store.asking?.kinds).toContain("newTask"));

    act(() => store.asking?.ask("newTask", { x: 0, y: 0 }, () => true, true, ""));
    expect(errors).toEqual([t("taskNeedsTitle")]);

    const put = vi.fn(() => true);
    act(() => store.asking?.ask("newTask", { x: 0, y: 0 }, put, false, "# Compras\n\nleche "));
    await userEvent.type(
      within(await screen.findByRole("region", { name: t("newTaskHere") })).getByRole("textbox"),
      "Comprar pan{Enter}",
    );

    await waitFor(() => expect(put).toHaveBeenCalledWith("![Comprar pan](tisty:task/01T)"));
    expect(store.captured[0]?.born).toEqual({ doc: "a3f1-0001", before: "# Compras\n\nleche " });
  });

  describe("with the diagrams plugin open", () => {
    const item = (name: string) => screen.findByRole("menuitem", { name });

    beforeEach(() => {
      store.blocked = [];
      store.started = [];
      setOpen([diagramsOpen]);
    });
    afterEach(() => setOpen(null));

    it("writes what the plugin starts with, saves it and opens its window on that block", async () => {
      render(<Docs open="a3f1-0001" known={known} onKept={() => {}} onError={() => {}} />);
      await waitFor(() => expect(store.asking?.kinds).toContain("diagram"));
      const editor = screen.getByLabelText("editor") as HTMLTextAreaElement;
      const put = (text: string) => {
        fireEvent.change(editor, { target: { value: `${editor.value}\n\n${text}` } });
        return true;
      };

      act(() => store.asking?.ask("diagram", { x: 0, y: 0 }, put, false, "Notas "));
      await userEvent.click(await item("Freeform diagram"));

      await waitFor(() => expect(store.blocked).toHaveLength(1));
      expect(store.started).toMatchObject([
        { plugin: "diagrams", create: "diagram", start: "flowchart" },
      ]);
      expect(store.bodies["a3f1-0001"]).toBe("# Compras\n\nleche\n\n```mermaid\nflowchart\n```");
      expect(store.blocked[0]).toMatchObject({
        kind: "open",
        plugin: "diagrams",
        language: "mermaid",
        paper: { file: "a3f1-0001", title: "Compras" },
        at: 18,
        nth: 0,
        source: "flowchart\n",
      });
    });

    it("offers no window over a block of the diary, and opens none on a new one", async () => {
      const days = known.map((one) => ({ ...one, diary: true }));
      render(<Docs open="a3f1-0001" known={days} onKept={() => {}} onError={() => {}} />);
      await waitFor(() => expect(store.asking?.kinds).toContain("diagram"));
      expect(screen.getByTestId("sheet").dataset.windowless).toBe("");
      const editor = screen.getByLabelText("editor") as HTMLTextAreaElement;
      const put = (text: string) => {
        fireEvent.change(editor, { target: { value: `${editor.value}\n\n${text}` } });
        return true;
      };

      act(() => store.asking?.ask("diagram", { x: 0, y: 0 }, put, false, "Notas "));
      await userEvent.click(await item("Freeform diagram"));

      await waitFor(() => expect(store.bodies["a3f1-0001"]).toContain("```mermaid"));
      await settled();
      expect(store.blocked).toEqual([]);
    });

    it("asks for a title before a diagram becomes a document's first thing", async () => {
      const errors: string[] = [];
      render(
        <Docs
          open="a3f1-0001"
          known={known}
          onKept={() => {}}
          onError={(said) => errors.push(String(said))}
        />,
      );
      await waitFor(() => expect(store.asking?.kinds).toContain("diagram"));

      act(() => store.asking?.ask("diagram", { x: 0, y: 0 }, () => true, true, ""));

      expect(errors).toEqual([t("diagramNeedsTitle")]);
      expect(screen.queryByRole("menuitem")).toBeNull();
    });

    it("opens nothing when the block it was meant for is gone", async () => {
      render(<Docs open="a3f1-0001" known={known} onKept={() => {}} onError={() => {}} />);
      await waitFor(() => expect(store.asking?.kinds).toContain("diagram"));

      act(() => store.asking?.ask("diagram", { x: 0, y: 0 }, () => false, false, "Notas "));
      await userEvent.click(await item("Mind map"));
      await settled();

      expect(store.writes).toEqual([]);
      expect(store.blocked).toEqual([]);
    });
  });
});

const cardPlugin = (over: object = {}) => ({
  id: "agents",
  name: "Agents",
  provenance: "reviewedToChangeTisty" as const,
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    cards: [
      {
        id: "file",
        title: "Files",
        root: "agents" as const,
        entry: "card.html",
        reading: true,
        ...over,
      },
    ],
  },
  granted: ["ui.cards", "docs.read"],
});

const lendCard = (over: object = {}) => {
  store.cards = [];
  store.share = null;
  store.card = { plugin: "agents", card: "file", entry: "card.html", official: true };
  setOpen([cardPlugin(over)]);
};

const lendCommunity = (over: object = {}) => {
  lendCard();
  store.card = { plugin: "agents", card: "file", entry: "card.html", official: false };
  setOpen([{ ...cardPlugin(over), provenance: "listed" as const }]);
};

const takeCardBack = () => {
  store.card = null;
  store.cardHeld = null;
  store.slow = null;
  store.share = null;
  setOpen(null);
};

const cardOf = (file: string) => document.querySelector(`iframe[data-of="${file}"]`);
const shownCard = (file: string) => {
  const found = cardOf(file);
  return found && !found.closest('[aria-hidden="true"]') ? found : null;
};
const cardShown = (file: string) =>
  waitFor(
    () => {
      expect(shownCard(file)).not.toBeNull();
    },
    { timeout: 3000 },
  );

const pressCardEdit = async (file: string) => {
  await cardShown(file);
  const card = store.cards.filter((one) => one.doc === file).pop();
  await act(async () => {
    card?.acted();
    await card?.methods["card.setEditing"].run({ on: true });
  });
};

const editorNow = () => screen.getByLabelText("editor") as HTMLTextAreaElement;

const pressCardDone = async (file: string) => {
  const card = store.cards.filter((one) => one.doc === file).pop();
  await act(async () => {
    card?.acted();
    await card?.methods["card.setEditing"].run({ on: false });
  });
};

describe("an agent's document", () => {
  const RULE = "---\nagent: claude/rule/CLAUDE.md\n---\n# Reglas\n\nSé breve.\n";
  const agentKnown: Filed[] = [
    { id: "01A", file: "a3f1-0009", title: "", folder: "01C", archived: false, away: false },
  ];
  const folders = [
    {
      id: "01R",
      name: "AGENTS",
      parent: null,
      icon: "robot",
      holds: 0,
      archived: false,
      away: false,
    },
    {
      id: "01C",
      name: "Claude",
      parent: "01R",
      icon: null,
      holds: 1,
      archived: false,
      away: false,
    },
  ];

  beforeEach(() => {
    store.agentOf = {};
    store.bodies = { "a3f1-0009": RULE };
    store.woven = null;
    store.writes = [];
    store.reads = 0;
    store.delays = [];
    store.shape = null;
    store.clash = false;
    store.agrees = true;
    store.before = {};
    store.backs = [];
    store.coming = false;
    store.refuse = null;
    store.mute = false;
    store.agent = {
      kind: "rule",
      level: "claude",
      named: "Claude",
      name: "CLAUDE.md",
      label: "Reglas",
      code: false,
      folderOff: false,
      twin: false,
      here: "applied",
      print: "p1",
      proposal: null,
      places: [],
      own: { about: null, fields: [], raw: null },
      missed: [],
    };
    lendCard();
  });

  afterEach(takeCardBack);

  const FILE = "a3f1-0009";
  const opened = (onError = vi.fn()) =>
    render(
      <Docs
        open={FILE}
        known={agentKnown}
        folders={folders as never}
        onKept={vi.fn()}
        onError={onError}
      />,
    );
  const sharing = {
    read: "https://tisty.cl/a#k",
    edit: null,
    version: 1,
    taken: false,
    held: false,
    told: [],
    owner: null,
    signer: null,
    editors: [],
    signsAs: null,
    languages: [],
  };
  const turnButton = (word: "pluginSheetPlain" | "pluginSheetWith") =>
    screen.getByRole("button", { name: fill(word, "Agents") });
  const border = () => document.querySelector("[data-sheet-border]") as HTMLElement;

  it("lies under its plugin's card, signed, without its lines and with no column beside", async () => {
    opened();
    await cardShown(FILE);
    await waitFor(() => expect(editorNow().value).toBe("# Reglas\n\nSé breve.\n"));
    expect(editorNow().readOnly).toBe(true);
    expect(border().textContent).toContain(fill("pluginSheetBy", "Agents"));
    for (const word of ["pluginSheetPlain", "pluginSheetWith"] as const)
      expect(screen.queryByRole("button", { name: fill(word, "Agents") })).toBeNull();
    expect(document.querySelector("[data-beside]")).toBeNull();
    expect(document.querySelector("[data-side-turn]")).toBeNull();
  });

  it("says nothing of Ideas over an agent document written as notes, which Ideas never draws", async () => {
    store.bodies[FILE] = RULE.replace("---\n# Reglas", "view: notes\n---\n# Reglas");
    setOpen([]);
    opened();
    await waitFor(() => expect(editorNow().value).toContain("view: notes"), { timeout: 3000 });
    await new Promise((done) => setTimeout(done, 100));
    expect(document.querySelector('[data-away="ideas"]')).toBeNull();
  });

  it("is written without its Tisty block once its card opens it, and keeps the block in front", async () => {
    opened();
    await pressCardEdit(FILE);
    await waitFor(() => expect(editorNow().readOnly).toBe(false));
    expect(editorNow().value).toBe("# Reglas\n\nSé breve.\n");
    fireEvent.change(editorNow(), { target: { value: "# Reglas\n\nSé muy breve.\n" } });
    await waitFor(() => expect(store.writes.length).toBeGreaterThan(0), { timeout: 3000 });
    const last = store.writes[store.writes.length - 1];
    expect(last?.body).toBe("---\nagent: claude/rule/CLAUDE.md\n---\n# Reglas\n\nSé muy breve.\n");
  });

  const AGENT_LINES = "---\nagent: claude/skill/review/SKILL.md\n---\n";
  const SKILL_HEADER = "---\nname: review\ndescription: Reads a diff\n---\n";
  const asSkill = (ending: string) => {
    const whole = `${AGENT_LINES}${SKILL_HEADER}# Review\n`.split("\n").join(ending);
    store.bodies[FILE] = whole;
    store.agent = { ...(store.agent as object), kind: "skill", name: "review/SKILL.md" };
    return whole;
  };
  const settledWrites = () => act(() => new Promise<void>((done) => setTimeout(done, 900)));
  const once = (body: string) => {
    expect(body.split("name: review")).toHaveLength(2);
    expect(body.split("agent: claude/skill")).toHaveLength(2);
  };

  it("shows a skill's header among the words while they are written, and gives it back to the card after", async () => {
    asSkill("\n");
    opened();
    await waitFor(() => expect(editorNow().value).toBe("# Review\n"));
    await pressCardEdit(FILE);
    await waitFor(() => expect(editorNow().value).toBe(`${SKILL_HEADER}# Review\n`));
    await pressCardDone(FILE);
    await waitFor(() => expect(editorNow().value).toBe("# Review\n"));
    expect(editorNow().readOnly).toBe(true);
  });

  it.each([
    ["LF", "\n"],
    ["CRLF", "\r\n"],
  ])("saves nothing when a skill in %s is opened and left as it was", async (_, ending) => {
    const whole = asSkill(ending);
    opened();
    await pressCardEdit(FILE);
    await waitFor(() => expect(editorNow().value).toContain("name: review"));
    await pressCardDone(FILE);
    await act(() => settled());
    await settledWrites();
    expect(store.writes).toEqual([]);
    expect(store.bodies[FILE]).toBe(whole);
  });

  it.each([
    ["LF", "typed and left", "\n"],
    ["CRLF", "typed and left", "\r\n"],
    ["LF", "typed at the last instant", "\n"],
    ["CRLF", "typed at the last instant", "\r\n"],
  ])("keeps a skill's header once in what is saved, in %s, %s", async (_, how, ending) => {
    asSkill(ending);
    opened();
    await pressCardEdit(FILE);
    await waitFor(() => expect(editorNow().value).toContain("name: review"));
    const typed = `${SKILL_HEADER}# Review\n\nMore.\n`;
    fireEvent.change(editorNow(), { target: { value: typed } });
    if (how === "typed and left") await settledWrites();
    const closing = store.onWrite;
    await pressCardDone(FILE);
    if (how === "typed at the last instant") act(() => closing?.(`${typed}Last.\n`, FILE));
    await settledWrites();

    const last = how === "typed at the last instant" ? "Last." : "More.";
    expect(store.bodies[FILE]).toContain(last);
    for (const { body } of store.writes) once(body);
    once(store.bodies[FILE] ?? "");
    await waitFor(() => expect(editorNow().value).not.toContain("name: review"));
  });

  it("opens the editor again on a refused header until it is mended", async () => {
    asSkill("\n");
    opened();
    await pressCardEdit(FILE);
    await waitFor(() => expect(editorNow().value).toContain("name: review"));
    const broken = "---\nname: review\nnme review\n---\n# Review\n";
    store.barred = "agentHeaderLine";
    fireEvent.change(editorNow(), { target: { value: broken } });
    await settledWrites();
    await pressCardDone(FILE);
    await settledWrites();
    await waitFor(() => expect(editorNow().readOnly).toBe(false));
    expect(editorNow().value).toBe(broken);

    store.barred = null;
    const mended = `${SKILL_HEADER}# Review\n`;
    fireEvent.change(editorNow(), { target: { value: mended } });
    await waitFor(() => expect(store.bodies[FILE]).toBe(`${AGENT_LINES}${mended}`), {
      timeout: 3000,
    });
    await pressCardDone(FILE);
    await waitFor(() => expect(editorNow().value).toBe("# Review\n"));
  });

  it("keeps the words on screen and says why when the header is refused", async () => {
    asSkill("\n");
    const onError = vi.fn();
    opened(onError);
    await pressCardEdit(FILE);
    await waitFor(() => expect(editorNow().value).toContain("name: review"));
    const broken = "---\nnme review\n---\n# Review\n";
    store.moved = { code: "agentHeaderLine", name: "nme review" };
    fireEvent.change(editorNow(), { target: { value: broken } });

    await waitFor(() =>
      expect(onError).toHaveBeenCalledWith(fill("agentHeaderLine", "nme review")),
    );
    expect(editorNow().value).toBe(broken);

    const mended = `${SKILL_HEADER}# Review\n`;
    fireEvent.change(editorNow(), { target: { value: mended } });
    await waitFor(() => expect(store.bodies[FILE]).toBe(`${AGENT_LINES}${mended}`), {
      timeout: 3000,
    });
  });

  const skillOf = (name: string) =>
    `---\nagent: claude/skill/${name}/SKILL.md\n---\n---\nname: ${name}\ndescription: Does ${name}\n---\n`;
  it.each([
    ["a skill", "a plain document", skillOf("review"), ""],
    ["a plain document", "a skill", "", skillOf("prune")],
    ["a skill", "another skill", skillOf("review"), skillOf("prune")],
  ])("keeps the header of %s when its words land once %s is open", async (_a, _b, mine, other) => {
    const NEXT = "a3f1-0099";
    const agent = store.agent as object;
    const of = (header: string) => () =>
      Promise.resolve(header ? { ...agent, kind: "skill", name: "one/SKILL.md" } : null);
    store.agentOf = { [FILE]: of(mine), [NEXT]: of(other) };
    store.bodies[FILE] = `${mine}# First\n`;
    store.bodies[NEXT] = `${other}# Second\n`;
    const both = [...agentKnown, { ...agentKnown[0], id: NEXT, file: NEXT, title: "Second" }];
    const at = (open: string) => (
      <Docs
        open={open}
        known={both}
        folders={folders as never}
        onKept={vi.fn()}
        onError={vi.fn()}
      />
    );
    const { rerender } = render(at(FILE));
    await waitFor(() => expect(editorNow().value).toBe("# First\n"));
    if (mine) {
      await pressCardEdit(FILE);
      await waitFor(() => expect(editorNow().value).toContain("name: review"));
    }
    const held = editorNow().value;
    const before = store.onWrite;
    rerender(at(NEXT));
    await waitFor(() => expect(editorNow().value).toBe("# Second\n"));

    act(() => store.onWrite?.(`${held}\nlate\n`, FILE));
    await waitFor(() => expect(store.bodies[FILE]).toBe(`${mine}# First\n\nlate\n`));
    act(() => before?.(`${held}\nlater\n`, FILE));
    await waitFor(() => expect(store.bodies[FILE]).toBe(`${mine}# First\n\nlater\n`));

    expect(store.bodies[NEXT]).toBe(`${other}# Second\n`);
    expect(editorNow().value).toBe("# Second\n");
  });

  it("never shows the header of a skill while what it is arrives, nor makes its page anew", async () => {
    const front =
      "---\nagent: claude/skill/review/SKILL.md\n---\n---\nname: review\ndescription: Reads a diff\n---\n";
    store.bodies[FILE] = `${front}# Review\n`;
    let answer: () => void = () => undefined;
    const doc = { ...(store.agent as object), kind: "skill", name: "review/SKILL.md" };
    const told = new Promise((done) => {
      answer = () => done(doc);
    });
    store.agentOf = { [FILE]: () => told };
    opened();
    await waitFor(() => expect(editorNow().value).toBe("# Review\n"));
    const field = editorNow();

    await act(async () => answer());
    await cardShown(FILE);

    expect(editorNow()).toBe(field);
    expect(editorNow().value).toBe("# Review\n");
  });

  const veiled = () => screen.getByTestId("sheet").hasAttribute("data-veiled");
  const coming = () => screen.queryByText(t("viewOpening"));

  it("keeps its words out of sight until its card is drawn, and then shows both at once", async () => {
    store.slow = [];
    opened();
    await waitFor(() => expect(store.slow).toHaveLength(1), { timeout: 3000 });
    expect(coming()).not.toBeNull();
    expect(veiled()).toBe(true);
    expect(shownCard(FILE)).toBeNull();
    expect(editorNow().readOnly).toBe(true);
    const frame = cardOf(FILE);
    expect(frame?.closest(".lent-above[inert]")).not.toBeNull();

    await act(async () => store.slow?.[0]());

    expect(coming()).toBeNull();
    expect(veiled()).toBe(false);
    expect(shownCard(FILE)).toBe(frame);
  });

  it("waits for the card from the start, while it is not known which plugins are open", async () => {
    setOpen(null);
    store.slow = [];
    opened();
    await waitFor(() => expect(coming()).not.toBeNull(), { timeout: 3000 });
    expect(veiled()).toBe(true);
    expect(editorNow().value).toBe("# Reglas\n\nSé breve.\n");
    expect(document.querySelector("[data-side-turn]")).toBeNull();

    act(() => setOpen([cardPlugin()]));
    await waitFor(() => expect(store.slow).toHaveLength(1));
    expect(veiled()).toBe(true);
    await act(async () => store.slow?.[0]());
    expect(veiled()).toBe(false);
  });

  it.each(["its card never says it is drawn", "nobody says which card it has", "no plugin opens"])(
    "shows its words where %s, says so, and gives the card its place if it comes",
    async (how) => {
      store.slow = [];
      if (how === "nobody says which card it has") store.cardHeld = new Promise(() => {});
      if (how === "no plugin opens") setOpen(null);
      const real = globalThis.setTimeout;
      const soon = ((go: () => void, after?: number) =>
        real(go, after === CARD_WITHIN_MS ? 60 : after)) as typeof setTimeout;
      const spied = vi.spyOn(globalThis, "setTimeout").mockImplementation(soon);
      onTestFinished(() => spied.mockRestore());
      opened();

      expect(await screen.findByText(t("cardLate"), undefined, { timeout: 3000 })).toBeTruthy();
      expect(veiled()).toBe(false);
      expect(coming()).toBeNull();
      expect(editorNow().value).toBe("# Reglas\n\nSé breve.\n");
      if (how !== "its card never says it is drawn") return;
      const frame = cardOf(FILE);
      expect(shownCard(FILE)).toBeNull();

      await act(async () => store.slow?.[0]());

      expect(shownCard(FILE)).toBe(frame);
      expect(screen.queryByText(t("cardLate"))).toBeNull();
    },
  );

  it("is not to be turned to Markdown while Tisty's own keeps it", async () => {
    opened();
    await cardShown(FILE);
    expect(docReach()?.turns).toBe(false);
  });

  it("turns as any other document with Agents off", async () => {
    setOpen([]);
    opened();
    await waitFor(() => expect(docReach()?.turns).toBe(true));
  });

  it.each([
    ["an official plugin's", () => lendCard()],
    ["a community plugin's", () => lendCommunity()],
  ] as [string, () => void][])("signs %s card and offers no Markdown over it", async (_, lend) => {
    lend();
    opened();
    await cardShown(FILE);
    expect(border().textContent).toContain(fill("pluginSheetBy", "Agents"));
    for (const word of ["pluginSheetPlain", "pluginSheetWith"] as const)
      expect(screen.queryByRole("button", { name: fill(word, "Agents") })).toBeNull();
  });

  it("offers no Markdown over a community plugin's card either, and shows the header where it writes", async () => {
    lendCommunity({ reading: false });
    const header = "---\nname: review\ndescription: Reads a diff\n---\n";
    store.bodies[FILE] = `---\nagent: claude/skill/review/SKILL.md\n---\n${header}# Review\n`;
    store.agent = { ...(store.agent as object), kind: "skill", name: "review/SKILL.md" };
    opened();
    await cardShown(FILE);
    expect(docReach()?.turns).toBe(false);
    expect(screen.queryByText(t("pluginSheetPlain"))).toBeNull();
    await waitFor(() => expect(editorNow().value).toBe(`${header}# Review\n`));

    await pressCardEdit(FILE);
    await pressCardDone(FILE);
    await waitFor(() => expect(editorNow().readOnly).toBe(true));
    await waitFor(() => expect(editorNow().value).toBe("# Review\n"));
    expect(store.writes).toEqual([]);
  });

  it("keeps the header on a community plugin's card for a file of another computer, which is only read", async () => {
    lendCommunity({ reading: false });
    store.bodies[FILE] =
      "---\nagent: claude/skill/review/SKILL.md\n---\n---\nname: review\ndescription: Reads a diff\n---\n# Review\n";
    const theirs = { kind: "skill", name: "review/SKILL.md", here: "otherComputer" };
    store.agent = { ...(store.agent as object), ...theirs };
    opened();
    await cardShown(FILE);
    await waitFor(() => expect(editorNow().readOnly).toBe(true));
    await waitFor(() => expect(editorNow().value).toBe("# Review\n"));
  });

  it("turns to Markdown when its card fails, says so and offers the card again", async () => {
    const onError = vi.fn();
    opened(onError);
    await cardShown(FILE);

    act(() => store.cards[store.cards.length - 1]?.fails());

    await waitFor(() => expect(editorNow().value).toBe(RULE));
    expect(cardOf(FILE)).toBeNull();
    expect(onError).toHaveBeenCalledWith(fill("pluginSheetStopped", "Agents"));
    expect(screen.queryByRole("button", { name: fill("pluginSheetPlain", "Agents") })).toBeNull();
    await userEvent.click(turnButton("pluginSheetWith"));
    await cardShown(FILE);
  });

  it("starts over with the whole skill when its card fails while its words are written, and writes its header once", async () => {
    const agent = "---\nagent: claude/skill/review/SKILL.md\n---\n";
    const header = "---\nname: review\ndescription: Reads a diff\n---\n";
    const front = `${agent}${header}`;
    store.bodies[FILE] = `${front}# Review\n`;
    store.agent = { ...(store.agent as object), kind: "skill", name: "review/SKILL.md" };
    opened();
    await pressCardEdit(FILE);
    await waitFor(() => expect(editorNow().value).toBe(`${header}# Review\n`));
    fireEvent.change(editorNow(), { target: { value: `${header}# Review\n\nMore.\n` } });

    act(() => store.cards[store.cards.length - 1]?.fails());

    await waitFor(() => expect(editorNow().value).toBe(`${front}# Review\n\nMore.\n`));
    expect(cardOf(FILE)).toBeNull();
    const whole = `${front}# Review\n\nMore.\n\nLast.\n`;
    fireEvent.change(editorNow(), { target: { value: whole } });
    await waitFor(() => expect(store.writes[store.writes.length - 1]?.body).toBe(whole), {
      timeout: 3000,
    });
    for (const { body } of store.writes) {
      expect(body.startsWith(front)).toBe(true);
      expect(body.split("name: review")).toHaveLength(2);
      expect(body.split("agent: claude/skill")).toHaveLength(2);
    }
  });

  it("says its share on the border where the card leaves no column beside", async () => {
    store.share = sharing;
    opened();
    await cardShown(FILE);
    await waitFor(() => expect(border().textContent).toContain("Read only"), { timeout: 3000 });
    expect(within(border()).getByRole("button", { name: t("agentSee") })).toBeTruthy();
  });

  it("leaves its share to the column beside where the card asks for one", async () => {
    lendCard({ panel: "shown" });
    store.share = sharing;
    opened();
    await cardShown(FILE);
    await new Promise((done) => setTimeout(done, 100));
    expect(document.querySelector("[data-side-turn]")).not.toBeNull();
    expect(within(border()).queryByRole("button", { name: t("agentSee") })).toBeNull();
    expect(border().textContent).not.toContain("Read only");
  });

  it("is a document like any other while the person has Agents off, and has its card back with it", async () => {
    tellWent(["agents"]);
    takeCardBack();
    setOpen([]);
    opened();
    await waitFor(() => expect(editorNow().value).toBe(RULE), { timeout: 3000 });
    await waitFor(() => expect(editorNow().readOnly).toBe(false), { timeout: 3000 });
    expect(cardOf(FILE)).toBeNull();
    expect(document.querySelector("[data-sheet-border]")).toBeNull();
    expect(store.writes).toEqual([]);

    act(() => {
      tellWent([]);
      lendCard();
    });
    await cardShown(FILE);
  });

  it.each([
    ["rule", "CLAUDE.md", "never installed", []],
    ["rule", "CLAUDE.md", "turned off", ["agents" as const]],
    ["skill", "review/SKILL.md", "never installed", []],
    ["skill", "review/SKILL.md", "turned off", ["agents" as const]],
  ])(
    "shows the page of a %s (%s) as any document, with no word on a plugin %s",
    async (kind, name, _how, went) => {
      store.agent = { ...(store.agent as object), kind, name };
      tellWent(went);
      takeCardBack();
      setOpen([]);
      opened();

      await waitFor(() => expect(editorNow().value).toBe(RULE), { timeout: 3000 });
      await new Promise((done) => setTimeout(done, 100));
      expect(cardOf(FILE)).toBeNull();
      expect(document.querySelector("[data-away]")).toBeNull();
      expect(document.querySelector("[data-sheet-border]")).toBeNull();
      expect(screen.queryByText(fill("pluginNotOpen", t("welcomePluginAgents")))).toBeNull();
      expect(screen.queryByRole("button", { name: t("tryAgain") })).toBeNull();
    },
  );

  it.each([
    ["stopped", {}, "pluginStoppedWhy", "pluginTurnOn"],
    [
      "not the one approved",
      { standing: "disabled", why: "unbacked" },
      "pluginNoUnbacked",
      "pluginConfigure",
    ],
  ] as const)(
    "says why its card is away while the plugin that draws it is %s, and the way back",
    async (_, row, why, way) => {
      const granted = [askedFor("ui.trees")];
      store.installed = keptStopped("board", { name: "Board", granted, ...row });
      takeCardBack();
      setOpen([]);
      opened();

      expect(await screen.findByText(fill("pluginNotOpen", "Board"))).toBeTruthy();
      expect(screen.getByText(t(why))).toBeTruthy();
      expect(screen.getByRole("button", { name: t(way) })).toBeTruthy();
      expect(editorNow().value).toBe(RULE);

      act(() => lendCard());
      await cardShown(FILE);
      expect(screen.queryByText(fill("pluginNotOpen", "Board"))).toBeNull();
    },
  );

  it("says nothing of its card over the sheet of a plugin that draws it", async () => {
    const granted = [askedFor("ui.trees")];
    store.installed = keptStopped("board", { name: "Board", granted });
    takeCardBack();
    const sheet = { doc: FILE, locked: false };
    store.lentSheet = { plugin: "acme-notes", kind: "ideas", entry: "sheet.html", sheet };
    setOpen([sheetsOpen("acme-notes", "ideas")]);
    opened();

    await waitFor(() => expect(document.querySelector("[data-sheet-border]")).not.toBeNull());
    await new Promise((done) => setTimeout(done, 100));
    expect(screen.queryByText(fill("pluginNotOpen", "Board"))).toBeNull();
  });

  it("shows a skill as any other document while Agents is off, and opening it keeps nothing", async () => {
    store.agent = { ...(store.agent as object), kind: "skill", name: "x/SKILL.md" };
    tellWent(["agents"]);
    takeCardBack();
    setOpen([]);
    render(
      <Docs
        open="a3f1-0009"
        known={agentKnown}
        folders={folders as never}
        onKept={vi.fn()}
        onError={vi.fn()}
      />,
    );
    const page = await screen.findByTestId("sheet");
    await waitFor(() => expect(editorNow().value).toBe(RULE), { timeout: 3000 });
    await new Promise((done) => setTimeout(done, 100));
    expect(page.hasAttribute("data-markdown")).toBe(false);
    expect(store.writes).toEqual([]);
  });

  it("is only read while Agents is off when the agent writes it itself", async () => {
    store.agent = { ...(store.agent as object), kind: "memory" };
    tellWent(["agents"]);
    takeCardBack();
    setOpen([]);
    render(
      <Docs
        open="a3f1-0009"
        known={agentKnown}
        folders={folders as never}
        onKept={vi.fn()}
        onError={vi.fn()}
      />,
    );
    const editor = (await screen.findByLabelText("editor")) as HTMLTextAreaElement;
    await new Promise((done) => setTimeout(done, 300));
    expect(editor.readOnly).toBe(true);
  });

  describe("a hook", () => {
    const front =
      "---\nagent: global/hook/guardian.sh\ntitle: guardian.sh\nhook-event: before-tool\nhook-tools: shell\nhook-timeout: 10\nhook-agents: [claude-code]\n---\n";
    const script = "```sh\n#!/bin/sh\nexit 0\n```\n";

    beforeEach(() => {
      store.bodies = { "a3f1-0009": `${front}${script}` };
      store.agent = {
        ...(store.agent as object),
        kind: "hook",
        level: "global",
        named: "Global",
        name: "guardian.sh",
        label: "guardian.sh",
        code: true,
        here: "hookWaiting",
      };
      store.hookLook = null;
    });

    it("edits its script alone, so pasting over all of it leaves its lines above whole", async () => {
      opened();
      await pressCardEdit(FILE);
      await waitFor(() => expect(editorNow().value).toBe(script));
      const editor = editorNow();
      const pasted = "---\nagent: global/hook/other.sh\nhook-event: stop\n---\necho hi\n";
      fireEvent.change(editor, { target: { value: pasted } });
      await waitFor(() => expect(store.writes.length).toBeGreaterThan(0), { timeout: 3000 });
      expect(store.writes[store.writes.length - 1]?.body).toBe(`${front}${pasted}`);
      fireEvent.change(editor, { target: { value: "" } });
      await waitFor(() => expect(store.writes[store.writes.length - 1]?.body).toBe(front), {
        timeout: 3000,
      });
    });
  });

  it("draws a document with an agent line outside Agents as any other, once it is asked about", async () => {
    store.agent = null;
    const outside: Filed[] = [{ ...agentKnown[0], folder: null }];
    render(
      <Docs
        open="a3f1-0009"
        known={outside}
        folders={folders as never}
        onKept={vi.fn()}
        onError={vi.fn()}
      />,
    );
    await screen.findByTestId("sheet");
    await new Promise((done) => setTimeout(done, 50));
    expect(screen.getByTestId("sheet").hasAttribute("data-limited")).toBe(false);
    expect(cardOf(FILE)).toBeNull();
  });
});

describe("going from one document to another of the agents", () => {
  const paper = (id: string, file: string, folder: string | null): Filed => ({
    id,
    file,
    title: "",
    folder,
    archived: false,
    away: false,
  });
  const [A, B, C, PLAIN] = ["a3f1-0009", "a3f1-0010", "a3f1-0011", "a3f1-0012"];
  const papers = [
    paper("01A", A, "01C"),
    paper("01B", B, "01C"),
    paper("01D", C, "01C"),
    paper("01E", PLAIN, null),
  ];
  const folder = (id: string, name: string, parent: string | null, icon: string | null) => ({
    id,
    name,
    parent,
    icon,
    holds: 0,
    archived: false,
    away: false,
  });
  const folders = [folder("01R", "AGENTS", null, "robot"), folder("01C", "Claude", "01R", null)];
  const ruled = (name: string) => `---\nagent: claude/rule/${name}.md\n---\n# ${name}\n`;
  const carded = (label: string) => ({
    kind: "rule",
    level: "claude",
    named: "Claude",
    name: `${label}.md`,
    label,
    code: false,
    folderOff: false,
    here: "applied",
    print: "p1",
    proposal: null,
    places: [],
    own: { about: null, fields: [], raw: null },
    missed: [],
  });

  beforeEach(() => {
    for (const file of [A, B, C, PLAIN]) {
      cut(file);
      letAsideGo(file);
    }
    store.bodies = {
      [A]: ruled("Alpha"),
      [B]: ruled("Bravo"),
      [C]: ruled("Charlie"),
      [PLAIN]: "# Plain\n",
      "a3f1-0001": "# Compras\n",
      "a3f1-0002": "# Notas\n",
    };
    store.writes = [];
    store.delays = [];
    store.woven = null;
    store.shape = null;
    store.mute = false;
    store.clash = false;
    store.coming = false;
    store.refuse = null;
    store.agent = null;
    store.agentAsked = [];
    store.agentOf = {
      [A]: () => Promise.resolve(carded("Alpha")),
      [B]: () => Promise.resolve(carded("Bravo")),
      [C]: () => Promise.resolve(carded("Charlie")),
    };
    lendCard();
  });

  afterEach(takeCardBack);

  const at = (open: string, among = papers) => (
    <Docs open={open} known={among} folders={folders as never} onKept={vi.fn()} onError={vi.fn()} />
  );
  const files: Record<string, string> = { Alpha: A, Bravo: B, Charlie: C };
  const card = (name: string) => cardShown(files[name]);
  const anyCard = (name: string) => shownCard(files[name]);
  const held = () => screen.getByRole("main").hasAttribute("inert");
  const editor = () => screen.getByLabelText("editor") as HTMLTextAreaElement;
  const later = () => act(() => new Promise<void>((done) => setTimeout(done, 250)));
  // On a busy machine the page may take longer than the wait for its words, which has tests of its own.
  const neverTooLate = () => {
    const real = globalThis.setTimeout;
    const kept = ((go: () => void, after?: number) =>
      after === WORDS_WITHIN_MS ? 0 : real(go, after)) as typeof setTimeout;
    const spied = vi.spyOn(globalThis, "setTimeout").mockImplementation(kept);
    onTestFinished(() => spied.mockRestore());
  };
  const slowBravo = () => {
    let answer: () => void = () => undefined;
    const asked = new Promise((done) => {
      answer = () => done(carded("Bravo"));
    });
    store.agentOf[B] = () => asked;
    return () => act(async () => answer());
  };

  it("keeps the line over it from one skill to another, before the second card answers", async () => {
    const skill = (label: string) => () =>
      Promise.resolve({ ...carded(label), kind: "skill", name: `${label}/SKILL.md` });
    store.agentOf = { [A]: skill("Alpha"), [B]: skill("Bravo") };
    const view = render(at(A));
    await card("Alpha");
    const line = () => document.querySelector("[data-sheet-border]");
    const first = line();
    expect(first?.textContent).toContain(fill("pluginSheetBy", "Agents"));
    let answer: () => void = () => undefined;
    store.cardHeld = new Promise((done) => {
      answer = done;
    });

    view.rerender(at(B));
    await waitFor(() => expect(editor().value).toContain("Bravo"), { timeout: 3000 });

    expect(anyCard("Bravo")).toBeNull();
    expect(line()).toBe(first);
    expect(line()?.textContent).toContain(fill("pluginSheetBy", "Agents"));
    await act(async () => answer());
    await card("Bravo");
    expect(line()).toBe(first);
  });

  it.each(["rule", "skill"])(
    "keeps the same page from one %s to another, never mounting it anew",
    async (kind) => {
      const of = (label: string) => () =>
        Promise.resolve({
          ...carded(label),
          kind,
          name: kind === "skill" ? `${label}/SKILL.md` : `${label}.md`,
        });
      store.agentOf = { [A]: of("Alpha"), [B]: of("Bravo") };
      const view = render(at(A));
      await card("Alpha");
      const field = editor();

      view.rerender(at(B));
      await card("Bravo");
      await later();

      expect(editor()).toBe(field);
    },
  );

  it("opens one with no card without asking about it first nor holding anything", async () => {
    const view = render(at("a3f1-0001", known));
    await waitFor(() => expect(editor().value).toContain("Compras"));

    view.rerender(at("a3f1-0002", known));

    expect(held()).toBe(false);
    await waitFor(() => expect(editor().value).toContain("Notas"));
    expect(store.agentAsked).toEqual([]);
  });

  it("keeps the last one whole and out of reach until the next card is known", async () => {
    const view = render(at(A));
    await card("Alpha");
    const release = slowBravo();

    view.rerender(at(B));

    expect(held()).toBe(true);
    expect(anyCard("Alpha")).toBeTruthy();
    expect(editor().value).toContain("Alpha");
    await release();
    await card("Bravo");
    expect(anyCard("Alpha")).toBeNull();
    expect(held()).toBe(false);
  });

  it("keeps the card of the last one, out of reach, until the new words are drawn", async () => {
    const view = render(at(A));
    await card("Alpha");
    const drawn = () => act(async () => store.onPage?.(window, editor().value));
    const last = () => cardOf(A) as Element;
    await drawn();
    neverTooLate();

    view.rerender(at(B));
    await waitFor(() => expect(editor().value).toContain("Bravo"), { timeout: 3000 });

    expect(anyCard("Alpha")).toBeTruthy();
    expect(anyCard("Bravo")).toBeNull();
    expect(last().closest("[inert]")).not.toBeNull();
    await act(async () => store.onPage?.(window, "# Alpha\n"));
    expect(anyCard("Alpha")).toBeTruthy();

    await drawn();

    expect(anyCard("Alpha")).toBeNull();
    await card("Bravo");
    expect((cardOf(B) as Element).closest("[inert]")).toBeNull();
  });

  it("goes back to one already seen with the very card it left, waiting for nothing", async () => {
    const view = render(at(A));
    await card("Alpha");
    const first = cardOf(A);
    view.rerender(at(B));
    await card("Bravo");
    expect(cardOf(A)).toBe(first);
    expect(first?.closest("[inert]")).not.toBeNull();
    store.slow = [];
    const drawn = store.cards.length;

    view.rerender(at(A));
    await waitFor(() => expect(editor().value).toContain("Alpha"), { timeout: 3000 });

    expect(shownCard(A)).toBe(first);
    expect(screen.queryByText(t("viewOpening"))).toBeNull();
    expect(store.cards).toHaveLength(drawn);
  });

  it("draws anew the card that failed while another document was open", async () => {
    const view = render(at(A));
    await card("Alpha");
    const first = cardOf(A);
    view.rerender(at(B));
    await card("Bravo");

    act(() => store.cards.find(({ doc }) => doc === A)?.fails());
    await waitFor(() => expect(cardOf(A)).toBeNull());
    view.rerender(at(A));
    await card("Alpha");

    expect(cardOf(A)).not.toBe(first);
  });

  it("keeps the cards of a few documents and no more", async () => {
    const more = ["a3f1-0021", "a3f1-0022", "a3f1-0023", "a3f1-0024", "a3f1-0025"];
    const all = [...papers, ...more.map((file) => paper(file, file, "01C"))];
    for (const file of more) {
      store.bodies[file] = ruled(file);
      store.agentOf[file] = () => Promise.resolve(carded(file));
    }
    const view = render(at(A, all));
    await card("Alpha");
    for (const file of more) {
      view.rerender(at(file, all));
      await cardShown(file);
    }
    await later();
    expect(cardOf(A)).toBeNull();
    expect(document.querySelectorAll("iframe[data-of]")).toHaveLength(CARDS_KEPT + 1);
  });

  it("opens the third where the second was still on its way, and drops its card", async () => {
    const view = render(at(A));
    await card("Alpha");
    const release = slowBravo();

    view.rerender(at(B));
    expect(held()).toBe(true);
    await act(() => new Promise<void>((done) => setTimeout(done, 20)));
    view.rerender(at(C));
    await card("Charlie");
    await release();
    await later();

    expect(anyCard("Bravo")).toBeNull();
    expect(anyCard("Charlie")).toBeTruthy();
    expect(editor().value).toContain("Charlie");
    expect(held()).toBe(false);
  });

  it("stays on the first where the person goes back before the second is ready", async () => {
    const view = render(at(A));
    await card("Alpha");
    const release = slowBravo();

    view.rerender(at(B));
    expect(held()).toBe(true);
    view.rerender(at(A));
    await release();
    await later();

    expect(anyCard("Bravo")).toBeNull();
    expect(anyCard("Alpha")).toBeTruthy();
    expect(editor().value).toContain("Alpha");
    expect(held()).toBe(false);
  });

  it.each(["just before the jump", "while the next one is on its way"])(
    "saves words typed %s in the one they were typed in, and still opens the next",
    async (when) => {
      const view = render(at(PLAIN));
      await waitFor(() => expect(editor().value).toContain("Plain"));
      const release = slowBravo();
      const typed = () => fireEvent.change(editor(), { target: { value: "# Plain\n\nmore\n" } });

      if (when === "just before the jump") typed();
      view.rerender(at(B));
      if (when !== "just before the jump") typed();
      await release();

      await card("Bravo");
      await waitFor(() => expect(store.bodies[PLAIN]).toBe("# Plain\n\nmore\n"));
      expect(store.writes.map((one) => one.id)).not.toContain(B);
      expect(store.bodies[B]).toBe(ruled("Bravo"));
    },
  );
});

describe("words that land while another document comes in", () => {
  const [FIRST, NEXT] = ["a3f1-0001", "a3f1-0002"];
  const at = (open: string) => (
    <Docs open={open} known={known} onKept={vi.fn()} onError={vi.fn()} />
  );
  const editor = () => screen.getByLabelText("editor") as HTMLTextAreaElement;
  const typed = (value: string) => fireEvent.change(editor(), { target: { value } });

  beforeEach(() => {
    for (const file of [FIRST, NEXT]) {
      cut(file);
      letAsideGo(file);
    }
    store.bodies = { [FIRST]: "# Compras\n", [NEXT]: "# Notas\n" };
    store.writes = [];
  });
  afterEach(() => {
    store.readHeld = null;
  });

  const leaving = async () => {
    const view = render(at(FIRST));
    await waitFor(() => expect(editor().value).toContain("Compras"));
    let read: () => void = () => undefined;
    store.readHeld = new Promise((done) => {
      read = done;
    });
    view.rerender(at(NEXT));
    return read;
  };

  it("are saved in the one they are of, and the next one still opens at once", async () => {
    const read = await leaving();

    typed("# Compras\n\npan\n");
    await act(async () => read());

    expect(editor().value).toContain("Notas");
    await waitFor(() => expect(store.bodies[FIRST]).toBe("# Compras\n\npan\n"));
    expect(store.bodies[NEXT]).toBe("# Notas\n");
  });

  it("never show under the name of the next one, read and not drawn yet", async () => {
    const read = await leaving();

    await act(async () => {
      read();
      // Inside `act` nothing is drawn, so this is after the next one is put and before it is on screen.
      for (let turn = 0; turn < 50; turn++) await Promise.resolve();
      store.onWrite?.("# Compras\n\npan\n");
    });

    expect(editor().value).toContain("Notas");
    await waitFor(() => expect(store.bodies[FIRST]).toBe("# Compras\n\npan\n"));
    typed(`${editor().value}\nmore\n`);
    await waitFor(() => expect(store.bodies[NEXT]).toContain("more"), { timeout: 4000 });
    expect(store.bodies[NEXT]).toContain("# Notas");
  });

  it("are saved in the one they were written on, though the next one is the one open", async () => {
    const view = render(at(FIRST));
    await waitFor(() => expect(editor().value).toContain("Compras"));
    view.rerender(at(NEXT));
    await waitFor(() => expect(editor().value).toContain("Notas"));

    act(() => store.onWrite?.("# Compras\n\npan\n", FIRST));

    expect(editor().value).toContain("Notas");
    await waitFor(() => expect(store.bodies[FIRST]).toBe("# Compras\n\npan\n"));
    expect(store.writes.some((one) => one.id === NEXT)).toBe(false);
  });

  it.each([
    ["are laid over newer ones when their document is open again", "leche\n", "leche fría\n", null],
    [
      "are kept aside when the newer ones took their place",
      "leche\n",
      "todo nuevo\n",
      "leche fría",
    ],
  ])("%s", async (_how, was, next, aside) => {
    store.bodies[FIRST] = `# Compras\n\n${was}\npan\n`;
    const view = render(at(FIRST));
    await waitFor(() => expect(editor().value).toContain("pan"));
    const keep = store.onKeep;
    view.rerender(at(NEXT));
    await waitFor(() => expect(editor().value).toContain("Notas"));
    view.rerender(at(FIRST));
    await waitFor(() => expect(editor().value).toContain("pan"));
    typed(aside ? "# Compras\n\nhuevos\n" : `# Compras\n\n${was}\npan y sal\n`);

    act(() => keep?.(`# Compras\n\nleche fría\n\npan\n`, `# Compras\n\n${was}\npan\n`));

    expect(editor().value).toBe(
      aside ? "# Compras\n\nhuevos\n" : `# Compras\n\n${next}\npan y sal\n`,
    );
    if (aside) expect(asideWords(`${FIRST}\n`)).toContain(aside);
    await waitFor(() => expect(store.bodies[FIRST]).toBe(editor().value), { timeout: 4000 });
  });

  const steppedBack = async () => {
    const page = (fresh: number) => (
      <Docs open={FIRST} known={known} fresh={fresh} onKept={vi.fn()} onError={vi.fn()} />
    );
    const view = render(page(0));
    await waitFor(() => expect(editor().value).toContain("Compras"));
    store.bodies[FIRST] = "# Compras\n\nlo que dejo el agente\n";
    store.before[FIRST] = "# Compras\n\nlo que habia antes\n";
    view.rerender(page(1));
    const back = await screen.findByText(/Volver a lo que decía|Put back what it said/);
    let read: () => void = () => undefined;
    store.readHeld = new Promise((done) => {
      read = done;
    });
    store.agrees = true;
    store.backs = [];
    fireEvent.click(back);
    await waitFor(() => expect(store.backs).toEqual([FIRST]));
    return read;
  };

  it("stay on the page when they are typed while it is read again after a step back", async () => {
    const read = await steppedBack();
    typed("# Compras\n\nlo que dejo el agente y pan\n");

    await act(async () => read());

    expect(editor().value).toContain("y pan");
  });

  it("let the page show the step back once they are taken off again", async () => {
    const read = await steppedBack();
    typed("# Compras\n\nlo que dejo el agente y\n");
    await act(async () => read());
    typed("# Compras\n\nlo que dejo el agente\n");

    await waitFor(() => expect(editor().value).toContain("lo que habia antes"));
    expect(store.bodies[FIRST]).toContain("lo que habia antes");
    expect(screen.queryByText(/Volver a lo que decía|Put back what it said/)).toBeNull();
  });

  it("are saved before their document goes back to the library", async () => {
    const gone = [
      { ...known[0], goneWithTask: true, withTask: { id: "01T", title: "Pan", open: false } },
    ];
    store.order = [];
    render(<Docs open={FIRST} known={gone as never} onKept={vi.fn()} onError={vi.fn()} />);
    await waitFor(() => expect(editor().value).toContain("Compras"));
    typed("# Compras\n\npan\n");

    fireEvent.click(screen.getByRole("button", { name: t("asideShow") }));
    fireEvent.click(await screen.findByText("Info"));
    fireEvent.click(await screen.findByRole("button", { name: t("backToLibrary") }));

    await waitFor(() => expect(store.order).toContain("doc_back_to_library"));
    expect(store.order).toEqual(["doc_write", "doc_back_to_library"]);
    await act(() => settled());
    expect(editor().value).toContain("pan");
  });

  it("never come from a step back of the one before, answered once the next one is open", async () => {
    const view = render(
      <Docs open={FIRST} known={known} fresh={0} onKept={vi.fn()} onError={vi.fn()} />,
    );
    await waitFor(() => expect(editor().value).toContain("Compras"));
    store.bodies[FIRST] = "# Compras\n\nlo que dejo el agente\n";
    store.before[FIRST] = "# Compras\n\nlo que habia antes\n";
    view.rerender(<Docs open={FIRST} known={known} fresh={1} onKept={vi.fn()} onError={vi.fn()} />);
    const back = await screen.findByText(/Volver a lo que decía|Put back what it said/);
    let read: () => void = () => undefined;
    store.readHeld = new Promise((done) => {
      read = done;
    });
    store.agrees = true;
    store.backs = [];
    fireEvent.click(back);
    await waitFor(() => expect(store.backs).toEqual([FIRST]));
    await act(() => settled());
    store.readHeld = null;
    view.rerender(<Docs open={NEXT} known={known} fresh={1} onKept={vi.fn()} onError={vi.fn()} />);
    await waitFor(() => expect(editor().value).toContain("Notas"));

    await act(async () => read());
    await act(() => settled());

    expect(editor().value).toContain("Notas");
  });
});

describe("the sheet a document opens on", () => {
  const paper = {
    id: "a3f1-0001",
    file: "a3f1-0001",
    title: "Notes",
    folder: null,
    archived: false,
    away: false,
  };

  const opened = async (open?: string) => {
    const arriving: ((sheet: { default: () => string }) => void)[] = [];
    vi.doMock(
      "../ui/Sheet",
      () =>
        new Promise<{ default: () => string }>((resolve) => {
          arriving.push(resolve);
        }),
    );
    vi.resetModules();
    const { default: Fresh } = await import("../ui/Docs");
    render(<Fresh open={open} known={[paper]} onKept={vi.fn()} onError={vi.fn()} />);
    return arriving;
  };

  const column = () => document.querySelector('[data-bar-slot="desk"]');

  it("comes with the document's words, so the document is never open without it", async () => {
    const before = store.reads;
    const arriving = await opened(paper.file);

    expect(screen.queryByText(t("pickADoc"))).toBeNull();
    await waitFor(() => expect(arriving).toHaveLength(1));
    await waitFor(() => expect(store.reads).toBeGreaterThan(before));
    await new Promise((done) => setTimeout(done, 0));
    expect(column()).toBeNull();
    expect(screen.queryByText(t("pickADoc"))).toBeNull();

    arriving[0]({ default: () => "the sheet" });

    expect(await screen.findByText("the sheet")).toBeTruthy();
    expect(column()).not.toBeNull();
  });

  it("stays away while no document is asked for, and the column says to pick one", async () => {
    const arriving = await opened();

    await new Promise((done) => setTimeout(done, 0));

    expect(arriving).toEqual([]);
    expect(screen.getByText(t("pickADoc"))).toBeTruthy();
  });

  it("does not leave the column empty when the document asked for is not there", async () => {
    await opened("a3f1-9999");

    expect(await screen.findByText(t("pickADoc"))).toBeTruthy();
  });

  it("does not leave the column empty when the document cannot be read", async () => {
    store.refuse = { code: "documentGone", name: "" };

    await opened(paper.file);

    expect(await screen.findByText(t("pickADoc"))).toBeTruthy();
    store.refuse = null;
  });
});
