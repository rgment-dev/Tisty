import { renderHook } from "@testing-library/react";
import { HUES } from "tisty-editor/read";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin, PluginCreate } from "../api/pluginOpened";
import type { Folded, Papers } from "../core";
import { freshFence } from "../diagrams";
import { folderChoices, type Hands, hereChoices } from "../docMenus";
import { t } from "../locales";
import { draftedBy } from "../making";
import { askedAs, createAsked, openedIn } from "../plugins/calls/documents/creating";
import { createsOf, DIAGRAMS_PLUGIN, isDiagram, offered, spokenAs } from "../plugins/kept/offered";
import { setOpen } from "../plugins/kept/opened";
import { type Official, tellWent } from "../plugins/running/went";
import { type InsertAsked, insertChoices } from "../ui/InsertMenu";
import type { Choice } from "../ui/Menu";
import { useSlashAsks } from "../ui/slashAsks";

const core = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  folders: [] as unknown[],
  fails: false,
  open: [] as unknown[],
  started: undefined as unknown,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown>) => {
    core.calls.push({ cmd, args });
    if (cmd === "plugin_start")
      return core.fails
        ? Promise.reject({ code: "notAllowed" })
        : Promise.resolve(core.started ?? { source: "a\n", fence: "```charts\na\n```" });
    if (cmd === "plugins_open") return Promise.resolve(core.open);
    if (cmd === "docs") return Promise.resolve({ folders: core.folders });
    if (cmd === "folder_add") return Promise.resolve("new-folder");
    if (cmd === "doc_new") return Promise.resolve({ id: "d9" });
    return Promise.resolve(null);
  },
}));

const chart: PluginCreate = {
  id: "pie",
  title: "New chart",
  language: "charts",
  folder: { title: "Charts", icon: "shapes", hue: HUES[0] },
  starts: [{ id: "blank", title: "Blank", source: "starts/x.mmd" }],
};

const plugin = (create: PluginCreate[] = [chart], more: Partial<OpenPlugin> = {}): OpenPlugin => ({
  id: "charts",
  name: "Charts",
  granted: ["ui.blocks"],
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [{ language: "charts", title: "Bar chart", entry: "b.html" }],
    create,
  },
  ...more,
});

const drawer = (id = "mermaid"): OpenPlugin => ({
  id,
  name: "Mermaid",
  granted: ["ui.blocks"],
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [{ language: "mermaid", title: "Diagram", entry: "b.html", window: "w.html" }],
    create: [{ ...chart, id: "flow", title: "New flow", language: "mermaid" }],
  },
});

const asking = () => ({ plugin: plugin(), item: chart });

beforeEach(() => {
  core.calls.length = 0;
  core.folders = [];
  core.fails = false;
  core.started = undefined;
});

afterEach(() => setOpen(null));

describe("what a plugin offers to make", () => {
  it("is offered only with ui.blocks", () => {
    expect(offered(plugin()).create).toEqual([chart]);
    expect(offered(plugin([chart], { granted: [] })).create).toEqual([]);
    expect(createsOf([plugin([chart], { granted: [] })])).toEqual([]);
  });

  it("is said in the spoken language, keeping the manifest's words for what is not translated", () => {
    const spoken = spokenAs(
      plugin([chart], {
        locales: {
          es: {
            create: { pie: { title: "Nuevo", folder: "Gráficos", starts: { blank: "Vacío" } } },
          },
        },
      }),
      ["es"],
    );
    const half = spokenAs(
      plugin([chart], { locales: { es: { create: { pie: { title: "Nuevo" } } } } }),
      ["es"],
    );

    expect(spoken.contributes?.create?.[0]).toMatchObject({
      title: "Nuevo",
      folder: { title: "Gráficos", icon: "shapes" },
      starts: [{ id: "blank", title: "Vacío" }],
    });
    expect(half.contributes?.create?.[0]).toMatchObject({
      title: "Nuevo",
      folder: { title: "Charts" },
      starts: [{ title: "Blank" }],
    });
  });

  it("is found by the block it writes and by what the menu asks for", () => {
    setOpen([plugin(), drawer("diagrams")]);

    expect(createsOf([plugin()]).map((one) => one.item.id)).toEqual(["pie"]);
    expect(createsOf([plugin()]).some(isDiagram)).toBe(false);
    expect(createsOf([plugin(), drawer()]).some(isDiagram)).toBe(true);
    expect(createsOf([plugin(), drawer("diagrams")]).some(isDiagram)).toBe(true);
    expect(createAsked("create:charts/pie")?.item.id).toBe("pie");
    expect(createAsked("diagram")?.item.id).toBe("flow");
    expect(createAsked("diagramFrom")?.item.id).toBe("flow");
    expect(createAsked("create:charts/other")).toBeUndefined();
    expect(askedAs(asking())).toBe("create:charts/pie");
  });

  it("is offered with ui.commands when it starts a document, and never inside another", () => {
    const { language: _, ...letter } = { ...chart, id: "letter" };
    const both = (granted: string[]) => plugin([chart, letter], { granted });
    const ids = (one: OpenPlugin) => offered(one).create?.map((item) => item.id);

    expect(ids(both(["ui.blocks"]))).toEqual(["pie"]);
    expect(ids(both(["ui.commands"]))).toEqual(["letter"]);
    setOpen([both(["ui.blocks", "ui.commands"])]);
    expect(createAsked("create:charts/pie")?.item.id).toBe("pie");
    expect(createAsked("create:charts/letter")).toBeUndefined();
    expect(keys(hereChoices(hands()))).toContain("create:charts/letter");
  });

  it("opens the block's window only when the block has one", async () => {
    const paper = { id: "", file: "d9", title: "Ventas", place: "Charts" };
    await openedIn(asking(), paper, 4, 0, "a\n");
    expect(core.calls).toEqual([]);

    await openedIn(
      { plugin: drawer(), item: drawer().contributes!.create![0] },
      paper,
      4,
      1,
      "a\n",
    );

    expect(core.calls).toEqual([
      {
        cmd: "plugin_block",
        args: {
          asked: {
            kind: "open",
            paper,
            at: 4,
            nth: 1,
            source: "a\n",
            plugin: "mermaid",
            language: "mermaid",
          },
        },
      },
    ]);
  });
});

const folder = { id: "f1", name: "Casa", away: false, archived: false } as unknown as Folded;
const agents = {
  id: "a1",
  name: "AGENTS",
  icon: "robot",
  parent: null,
  away: false,
  archived: false,
} as unknown as Folded;
const inside = { ...agents, id: "a2", name: "Claude", parent: "a1" } as unknown as Folded;

const hands = () => {
  const h = {
    papers: { folders: [folder, agents, inside], docs: [] } as unknown as Papers,
    newDoc: vi.fn(),
    newDiagram: vi.fn(),
    newFrom: vi.fn(),
    bringIn: vi.fn(),
    makeFolderIn: vi.fn(),
    parcels: { takeParcel: vi.fn(), packUp: vi.fn() },
    failWith: vi.fn(),
  };
  return h as unknown as typeof h & Hands;
};

const keys = (list: Choice[]) => list.map((one) => one.key);
const more = (h: Hands, one: Folded) =>
  folderChoices(one, h).find((choice) => choice.key === "more")?.into?.choices ?? [];

describe("the New menus with a plugin that makes something", () => {
  it("mark a plugin's entry with its name, and leave the one of Tisty's own diagrams unmarked", () => {
    setOpen([plugin(), drawer("diagrams")]);
    const list = hereChoices(hands());
    const marked = (key: string) => list.find((choice) => choice.key === key)?.mark;

    expect(marked("create:charts/pie")).toBe("Charts");
    expect(marked("create:diagrams/flow")).toBeUndefined();
  });

  it("give Tisty's new diagram its place to its own plugin", () => {
    setOpen([drawer("diagrams")]);
    const h = hands();

    for (const list of [hereChoices(h), more(h, folder)]) {
      expect(keys(list)).not.toContain("newDiagram");
      expect(keys(list)).toContain("create:diagrams/flow");
    }
    expect(createAsked("diagram")?.item.id).toBe("flow");
  });

  it("offer nothing to make inside the AGENTS folders", () => {
    setOpen([plugin(), drawer()]);
    const h = hands();

    for (const list of [folderChoices(inside, h), more(h, inside)]) {
      expect(keys(list).filter((key) => key.startsWith("create:"))).toEqual([]);
    }
    expect(keys(hereChoices(h, "a1"))).toEqual(keys(hereChoices(h)));
  });
});

const ran = () => core.calls.map((one) => one.cmd);

describe("making a document from a plugin's start", () => {
  it("writes the title and the fence, and says where the block begins", async () => {
    const drafted = await draftedBy("  Ventas é ", asking(), "blank");

    expect(core.calls.find((one) => one.cmd === "plugin_start")?.args).toEqual({
      plugin: "charts",
      create: "pie",
      start: "blank",
      tongue: "en",
    });
    expect(core.calls.find((one) => one.cmd === "doc_write")?.args).toMatchObject({
      id: "d9",
      body: "# Ventas é\n\n```charts\na\n```\n",
    });
    expect(drafted).toEqual({
      id: "d9",
      title: "Ventas é",
      folder: undefined,
      at: new TextEncoder().encode("# Ventas é\n\n").length,
      source: "a\n",
    });
  });

  it("writes the text of a whole document under its header and its title, and opens no window", async () => {
    const { language: _, ...letter } = { ...chart, id: "letter" };
    const asked = { plugin: plugin([letter]), item: letter };
    core.started = { source: "Dear…", fence: "Dear…", header: "---\nkind: charts/letter\n---\n" };

    const drafted = await draftedBy("Ana", asked, "blank", "f1");
    await openedIn(asked, { id: "", file: "d9", title: "Ana", place: "" }, drafted.at, 0, "Dear…");

    expect(core.calls.find((one) => one.cmd === "doc_write")?.args).toMatchObject({
      id: "d9",
      body: "---\nkind: charts/letter\n---\n# Ana\n\nDear…\n",
      anyway: true,
    });
    expect(ran()).not.toContain("plugin_block");
  });

  it("makes no folder of the create's nor looks for one: with none open it stays in none", async () => {
    core.folders = [{ id: "there", name: "Charts", away: false }];

    const drafted = await draftedBy("V", asking(), "blank");

    expect(drafted.folder).toBeUndefined();
    expect(core.calls.find((one) => one.cmd === "doc_new")?.args).toEqual({
      folder: undefined,
      making: "diagram",
    });
    expect(ran()).not.toContain("folder_add");
    expect(ran()).not.toContain("docs");
  });

  it("keeps the folder it was asked in", async () => {
    const drafted = await draftedBy("V", asking(), "blank", "f1");

    expect(drafted.folder).toBe("f1");
    expect(core.calls.find((one) => one.cmd === "doc_new")?.args).toMatchObject({ folder: "f1" });
    expect(ran()).not.toContain("folder_add");
    expect(ran()).not.toContain("docs");
  });

  it("makes nothing without a name or when the start is refused", async () => {
    await expect(draftedBy("  ", asking(), "blank")).rejects.toThrow("untitled");
    core.fails = true;
    await expect(draftedBy("V", asking(), "blank")).rejects.toEqual({ code: "notAllowed" });

    expect(ran()).toEqual(["plugin_start"]);
  });
});

const inserted = (more: Partial<InsertAsked> = {}) => {
  const pick = vi.fn();
  const rows = insertChoices({
    kinds: ["diagram"],
    steps: [],
    sections: false,
    pick,
    ...more,
  }).choices;
  return { rows, pick };
};

describe("the Insert menu with a plugin that makes something", () => {
  const picked = (kinds: InsertAsked["kinds"], create: PluginCreate[]) => {
    setOpen([plugin(create)]);
    const { rows, pick } = inserted({ kinds });
    rows.find((one) => one.key === "plugin charts")?.onPick?.();
    return pick.mock.calls[0][0].put;
  };

  it("asks what to start from for a block the plugin can make", () => {
    expect(picked(["diagram"], [chart])).toEqual({ ask: "create:charts/pie", block: true });
  });

  it("inserts the block as before when the plugin makes nothing for it", () => {
    expect(picked(["diagram"], [])).toEqual({ block: "```charts\n\n```", at: 14 });
  });

  it("inserts the block where the document may not hold a diagram, as an agent's file does", () => {
    expect(picked([], [chart])).toEqual({ block: "```charts\n\n```", at: 14 });
  });

  it("offers the diagram of whichever plugin draws them once, under Tisty's diagram row", () => {
    for (const id of [DIAGRAMS_PLUGIN, "mermaid"]) {
      setOpen([drawer(id)]);

      const listed = keys(inserted().rows);
      expect(listed).toContain("diagram");
      expect(listed).not.toContain("plugin mermaid");
    }
  });
});

describe("asking for something a plugin makes from the slash menu", () => {
  const asks = (first: boolean) => {
    const heard = { error: vi.fn(), picked: vi.fn() };
    const { result } = renderHook(() =>
      useSlashAsks({
        bolted: false,
        leafy: true,
        lodged: { agents: false, diary: false, agentFile: false },
        file: "ab12-0001",
        tags: [],
        linkable: [],
        headsOf: () => Promise.resolve([]),
        onError: heard.error,
        onPicked: heard.picked,
      } as unknown as Parameters<typeof useSlashAsks>[0]),
    );
    result.current?.ask("create:charts/pie", { x: 0, y: 0 }, () => true, first, "");
    return heard;
  };

  it("warns that the document needs its title first", () => {
    const heard = asks(true);

    expect(heard.error).toHaveBeenCalledWith(t("pluginCreateNeedsTitle"));
    expect(heard.picked).not.toHaveBeenCalled();
  });

  it("opens the picker once the document says something", () => {
    const heard = asks(false);

    expect(heard.picked).toHaveBeenCalledWith(
      expect.objectContaining({ kind: "create:charts/pie", file: "ab12-0001" }),
    );
  });
});

const asked = () => {
  const heard = { error: vi.fn(), picked: vi.fn() };
  const { result } = renderHook(() =>
    useSlashAsks({
      bolted: false,
      leafy: true,
      lodged: { agents: false, diary: false, agentFile: false },
      file: "ab12-0001",
      tags: [],
      linkable: [],
      headsOf: () => Promise.resolve([]),
      onError: heard.error,
      onPicked: heard.picked,
    } as unknown as Parameters<typeof useSlashAsks>[0]),
  );
  return { ...heard, asking: result.current };
};

describe("a diagram asked for while no plugin draws it", () => {
  it("is offered neither in the slash menu nor among the new documents", () => {
    setOpen([]);

    expect(asked().asking?.kinds).not.toContain("diagram");
    expect(asked().asking?.drawn).toBe(false);
    const here = hereChoices({ papers: { folders: [], docs: [] } } as unknown as Hands);
    expect(here.filter((one) => one.key.startsWith("create:"))).toEqual([]);
  });
});

describe("a diagram made by a plugin other than Tisty's own", () => {
  afterEach(() => tellWent([]));

  it.each<[string, Official[]]>([
    ["wanted", []],
    ["turned off", [DIAGRAMS_PLUGIN]],
  ])("is picked at once while Tisty's own is %s", async (_, went: Official[]) => {
    setOpen([drawer()]);
    tellWent(went);
    const { asking, picked, error } = asked();
    expect(asking?.kinds).toEqual(expect.arrayContaining(["diagram", "diagramFrom"]));

    for (const kind of ["diagram", "diagramFrom"] as const) {
      asking?.ask(kind, { x: 0, y: 0 }, () => true, false, "");
      expect(picked).toHaveBeenLastCalledWith(expect.objectContaining({ kind }));
    }
    await new Promise((ready) => setTimeout(ready, 0));

    const sent = core.calls.map((one) => one.cmd);
    expect(sent).not.toContain("plugins_open");
    expect(sent).not.toContain("plugin_turn_on");
    expect(error).not.toHaveBeenCalled();
  });
});

describe("the block just written in a language of a plugin", () => {
  it("is the new one among those of that language", () => {
    const before = "```charts\nb\n```\n";
    const after = `${before}\n\`\`\`mermaid\na\n\`\`\`\n\n\`\`\`charts\na\n\`\`\`\n`;

    expect(freshFence(before, after, "a\n", "charts")?.nth).toBe(1);
    expect(freshFence(before, after, "a\n", "other")).toBeNull();
    expect(freshFence(before, after, "a\n")?.nth).toBe(0);
  });
});
