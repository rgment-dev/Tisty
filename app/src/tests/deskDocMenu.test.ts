import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Filed, Snapshot } from "../core";
import { deskOf } from "../desk";
import { withBars } from "../plugins/calls/interface/pluginChoices";
import { setOpen } from "../plugins/kept/opened";
import type { Choice } from "../ui/Menu";

const rust = vi.hoisted(() => ({ sheet: null as unknown }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => Promise.resolve(cmd === "plugin_sheet" ? rust.sheet : null),
}));
vi.mock("../plugins/calls/interface/pluginChoices", () => ({
  viewChoices: () => [],
  dropWaiting: () => () => last.now,
  withBars: vi.fn((...[, , , , open]: Parameters<typeof withBars>) => open(theirs)),
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: () => Promise.resolve(() => undefined) }));

const last = vi.hoisted(() => ({ now: true }));

const theirs: Choice[] = [{ key: "plugin:p:send", label: "Enviar", group: "P" }];

const one: Filed = {
  id: "D1",
  file: "f-D1",
  title: "Uno",
  folder: null,
  archived: false,
  away: false,
};

const stand = () => {
  const given: Record<string, unknown> = {
    tight: false,
    error: null,
    selected: undefined,
    mode: "side",
    found: null,
    docRoom: 1272,
    afoot: false,
    showing: null,
    held: undefined,
    greet: false,
    leaving: false,
    torn: false,
    asked: false,
    asking: false,
    marking: false,
    chosen: { named: "docs" },
    carries: { current: null },
    papers: { folders: [], docs: [one] },
    board: null,
    acted: { current: null },
    parcels: { asking: false },
    setMenu: vi.fn(),
  };
  const spies = new Map<string, ReturnType<typeof vi.fn>>();
  return new Proxy(given, {
    get: (target, key: string) => {
      if (key in target) return target[key];
      if (!spies.has(key)) spies.set(key, vi.fn());
      return spies.get(key);
    },
  });
};

const opened = (first?: Choice[]) => {
  const held = stand();
  const desk = deskOf(
    held as unknown as Parameters<typeof deskOf>[0],
    { tasks: [] } as unknown as Snapshot,
  );
  desk.docMenu(one, { x: 1, y: 2 }, first);
  return (held.setMenu as ReturnType<typeof vi.fn>).mock.calls[0][0] as {
    choices: Choice[];
    on: string;
  };
};

describe("the menu of a document a plugin draws", () => {
  const PAGE = { kind: "notebook/page", entry: "p.html" } as const;
  const asked = async () => {
    const held = stand();
    const desk = deskOf(
      held as unknown as Parameters<typeof deskOf>[0],
      { tasks: [] } as unknown as Snapshot,
    );
    desk.docMenu(one, { x: 1, y: 2 });
    await new Promise((done) => setTimeout(done, 0));
    const [menu] = (held.setMenu as ReturnType<typeof vi.fn>).mock.calls;
    return (menu?.[0] as { choices: Choice[] } | undefined)?.choices.map((each) => each.key);
  };

  beforeEach(() => {
    last.now = true;
    rust.sheet = { plugin: "notebook", ...PAGE };
    setOpen([
      {
        id: "notebook",
        name: "Notebook",
        provenance: "listed",
        granted: ["ui.sheets"],
        contributes: {
          commands: [],
          views: [],
          bars: [],
          blocks: [],
          sheets: [{ ...PAGE, hides: ["move", "languages"] }],
        },
      },
    ]);
  });
  afterEach(() => setOpen(null));

  it("leaves out what that plugin hides, and only over what it draws", async () => {
    const drawn = await asked();
    rust.sheet = null;
    const plain = await asked();

    expect(plain).toEqual(expect.arrayContaining(["move", "languages"]));
    expect(drawn).toEqual(plain?.filter((key) => key !== "move" && key !== "languages"));
  });

  it("does not open over another menu asked while it waited", async () => {
    last.now = false;
    expect(await asked()).toBeUndefined();
  });
});

describe("the menu of a document", () => {
  it("opens on its own choices alone when given nothing first", () => {
    const menu = opened();

    expect(menu.on).toBe("D1");
    expect(menu.choices.some((one) => one.key === "pick")).toBe(false);
  });

  it("hands a plugin the document by its public id, never by the internal one", () => {
    opened();

    expect(vi.mocked(withBars).mock.lastCall?.slice(0, 3)).toEqual([
      "doc",
      "f-D1",
      { doc: "f-D1" },
    ]);
  });

  it("keeps what plugins add at the end, after every option of Tisty", () => {
    expect(opened().choices.slice(-1)[0]).toBe(theirs[0]);
    expect(opened([{ key: "pick", label: "Elegir" }]).choices.slice(-1)[0]).toBe(theirs[0]);
  });

  it("puts what it is given at the head, and sets its own first choice apart", () => {
    const alone = opened().choices;
    const pick: Choice = { key: "pick", icon: "☐", label: "Elegir", onPick: vi.fn() };

    const menu = opened([pick]);

    expect(menu.choices[0]).toBe(pick);
    expect(menu.choices).toHaveLength(alone.length + 1);
    expect(menu.choices[1].key).toBe(alone[0].key);
    expect(menu.choices[1].apart).toBe(true);
    expect(menu.choices[2].apart).toBe(alone[1].apart);
  });
});

describe("the folder what is made goes to", () => {
  const sheet = (id: string, more: Partial<Filed> = {}): Filed => ({
    ...one,
    id,
    file: `f-${id}`,
    ...more,
  });
  const docs = [
    sheet("ideas"),
    sheet("year", { diary: true }),
    sheet("common"),
    sheet("rule", { folder: "AG" }),
  ];
  const shelf = (id: string, more: object = {}) => ({
    ...{ id, name: id, parent: null, away: false, archived: false, icon: null, color: null },
    ...more,
  });
  const folders = [shelf("F1"), shelf("AG", { name: "AGENTS", icon: "robot", agents: true })];
  const madeIn = (doc: string, here = "F1") => {
    const held = stand();
    Object.assign(held, {
      here,
      board: "f-ideas",
      chosen: { named: "docs", doc: `f-${doc}` },
      papers: { folders, docs },
    });
    return deskOf(
      held as unknown as Parameters<typeof deskOf>[0],
      { tasks: [] } as unknown as Snapshot,
    ).makesIn;
  };

  it("is none while Ideas or a year of the diary is open, and the open folder otherwise", () => {
    expect(madeIn("ideas")).toBeUndefined();
    expect(madeIn("year")).toBeUndefined();
    expect(madeIn("common")).toBe("F1");
  });

  it("is none with a file of Agents open, but for the rules of the folder of Agents that is open", () => {
    expect(madeIn("rule")).toBeUndefined();
    expect(madeIn("rule", "AG")).toBe("AG");
  });

  it("is none once the open folder is no longer on the shelves", () => {
    expect(madeIn("common", "gone")).toBeUndefined();
  });
});
