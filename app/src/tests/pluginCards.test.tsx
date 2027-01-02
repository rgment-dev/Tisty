import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { AgentDoc, Place } from "../agentDocs";
import type { MountedCard } from "../api/pluginCards";
import type { OpenPlugin } from "../api/pluginOpened";
import { above } from "./above";

interface Made {
  plugin: { id: string; page: string; entry?: string; card?: unknown };
  methods: Record<string, { permission: string; run: (args: unknown) => Promise<unknown> }>;
  frame: HTMLIFrameElement;
  call: ReturnType<typeof vi.fn>;
  stop: ReturnType<typeof vi.fn>;
  stopped: (fault: boolean) => void;
  acted: () => void;
}
const made = vi.hoisted(() => [] as Made[]);
const ipc = vi.hoisted(() => ({
  calls: [] as string[],
  copied: [] as unknown[],
  refusal: null as unknown,
  card: null as unknown,
  replies: {} as Record<string, () => Promise<unknown>>,
  sent: [] as { cmd: string; args: unknown }[],
  wrote: [] as string[],
  // Rust tells each place from the home folder.
  told: (at: string) => at.replace("/home/me", "{home}"),
  hold: undefined as Promise<void> | undefined,
  held: [] as string[],
  asked: [] as {
    method: string;
    args: unknown;
    call: string;
    answer: (said: unknown) => void;
    refuse: (said: unknown) => void;
  }[],
  cancelled: [] as string[],
}));

const focused = vi.hoisted(() => new Set<() => void>());
vi.mock("../api/events", async (real) => ({
  ...(await real<typeof import("../api/events")>()),
  onFocused: async (then: () => void) => {
    focused.add(then);
    return () => void focused.delete(then);
  },
}));
vi.mock("@tauri-apps/plugin-clipboard-manager", () => ({
  writeHtml: async () => {},
  writeText: async (text: string) => void ipc.wrote.push(text),
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (
    cmd: string,
    args?: { at: string; among: string[]; method: string; args: unknown; call: string },
  ) => {
    ipc.calls.push(cmd);
    ipc.sent.push({ cmd, args });
    const reply = ipc.replies[cmd];
    if (reply) return reply();
    if (cmd === "plugin_cancel") ipc.cancelled.push(args?.call ?? "");
    if (cmd === "plugin_call" && args && ipc.held.includes(args.method))
      return new Promise((answer, refuse) => {
        const { method, call } = args;
        ipc.asked.push({ method, args: args.args, call, answer, refuse });
      });
    if (cmd === "plugin_copy") {
      if (ipc.refusal) throw ipc.refusal;
      ipc.copied.push(args);
      return null;
    }
    if (cmd === "plugin_card_place")
      return args?.among.find((one) => ipc.told(one) === args.at) ?? null;
    if (cmd !== "plugin_card") return null;
    await ipc.hold;
    return ipc.card;
  },
}));
vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PICK_UP_AND_RELAY: false,
  PHONE_JOINING: false,
}));
const desk = vi.hoisted(() => ({ papersChanged: vi.fn() }));
vi.mock("../desk", () => ({ useDesk: () => desk, useDeskActs: () => desk }));
vi.mock("../sure", () => ({ sure: () => Promise.resolve(true) }));
const asks = vi.hoisted(() => ({ answer: { answer: "done" } as unknown, order: [] as string[] }));
vi.mock("../plugins/asking/linkedProposing", () => ({
  proposes: (_: unknown, hand: { claimToAsk(): Promise<unknown> }) => ({
    "agents.keep": {
      permission: "agents.resolve",
      run: async () => {
        if (!(await hand.claimToAsk())) throw new Error("denied");
        asks.order.push("asked");
        return asks.answer;
      },
    },
  }),
}));
vi.mock("../plugins/asking/processAsking", () => ({
  RUN_METHOD: "processes.run",
  TRY_METHOD: "agents.runHook",
  runs: (_: unknown, hand: { claimToAsk(): Promise<(() => boolean) | undefined> }) => ({
    "agents.runHook": {
      permission: "agents.hooks",
      run: async () => {
        if (!(await hand.claimToAsk())) throw new Error("denied");
        asks.order.push("tried");
        return { answer: "done" };
      },
    },
    "processes.run": {
      permission: "processes.run",
      run: async () => {
        const claim = await hand.claimToAsk();
        if (!claim?.()) throw new Error("denied");
        asks.order.push("ran");
        return { answer: "done" };
      },
    },
  }),
}));
vi.mock("../plugins/running/frame", async (original) => ({
  ...(await original<typeof import("../plugins/running/frame")>()),
  mountPlugin: vi.fn(
    (
      into: HTMLElement,
      plugin: Made["plugin"],
      wiring: {
        methods: Made["methods"];
        onStopped: (fault: boolean) => void;
        onActed: () => void;
      },
    ) => {
      const frame = document.createElement("iframe");
      into.append(frame);
      const call = vi.fn().mockResolvedValue(null);
      const stop = vi.fn(() => frame.remove());
      made.push({
        plugin,
        methods: wiring.methods,
        frame,
        call,
        stop,
        acted: wiring.onActed,
        stopped: (fault) => {
          frame.remove();
          wiring.onStopped(fault);
        },
      });
      return { frame, bridge: { call, stop, stopped: false }, stop };
    },
  ),
}));

import type { PluginCardAhead } from "tisty-api";
import { AGENTS_CHANGED } from "../agentsSync";
import { adopt, fill, t } from "../locales";
import { heightOf, keepHeight } from "../plugins/calls/interface/cards";
import LaidCards from "../plugins/calls/interface/LaidCards";
import { setOpen } from "../plugins/kept/opened";
import { seeWays } from "../plugins/kept/sheets";
import LentCard from "../ui/LentCard";
import * as keys from "../ui/menuKeys";
import type { CardShown } from "../ui/useProposal";

const FILE = "claude-rule.md";
const AT = "/home/me/.claude/CLAUDE.md";

const plugin = (over: Partial<OpenPlugin> = {}): OpenPlugin => ({
  id: "board",
  name: "Board",
  provenance: "listed",
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    cards: [{ id: "file", title: "Files", root: "agents", entry: "card.html" }],
  },
  locales: { es: { cards: { file: "Archivos" } } },
  granted: ["ui.cards", "docs.read"],
  ...over,
});
const official = () =>
  plugin({ id: "agents", name: "Agents", provenance: "reviewedToChangeTisty" });

const mounted = (over: Partial<MountedCard> = {}): MountedCard => ({
  plugin: "board",
  card: "file",
  entry: "card.html",
  official: false,
  ...over,
});
const officials = () => mounted({ plugin: "agents", official: true });

const outside: Place = {
  assistant: "claude",
  named: "Claude",
  at: AT,
  said: { state: "outside", mine: true, gone: false },
  shared: 1,
  changed: null,
  bytes: 120,
  kept: [],
  heldBy: [],
  clash: false,
  theirs: null,
  readers: [],
  folder: "",
};

const doc = (more: Partial<AgentDoc> = {}): AgentDoc => ({
  kind: "rule",
  level: "claude",
  named: "Claude",
  name: "CLAUDE.md",
  label: "Hours",
  code: false,
  folderOff: false,
  here: "applied",
  print: "p1",
  proposal: null,
  called: { title: "Hours", of: { is: "mine" } },
  rivals: [],
  places: [outside],
  own: { about: null, fields: [], raw: null },
  missed: [],
  unasked: [],
  absent: [],
  copyTo: [],
  clipboard: false,
  ...more,
});

const hands = {
  onEdit: vi.fn(),
  onSettle: vi.fn(async () => void asks.order.push("saved")),
  onTaken: vi.fn(async () => undefined),
  onError: vi.fn(),
};

function Shown({
  file = FILE,
  one = doc(),
  locked = false,
  editing = false,
  onFailed = undefined as ((name: string) => void) | undefined,
  asleep = false,
}) {
  const card = { doc: one, file, id: "01R", editing, locked, ...hands };
  return <LentCard card={card} writing={editing} onFailed={onFailed} asleep={asleep} />;
}

const last = () => made[made.length - 1];
const resize = (height: unknown) =>
  act(async () => void (await last().methods["card.resize"].run({ height })));
const told = (more = {}) => ({
  doc: FILE,
  locked: false,
  editing: false,
  rowsAbove: false,
  ...more,
});

beforeEach(() => {
  adopt("en");
  localStorage.clear();
  made.length = 0;
  ipc.calls = [];
  ipc.copied = [];
  ipc.refusal = null;
  ipc.hold = undefined;
  ipc.card = officials();
  ipc.held = [];
  ipc.asked = [];
  ipc.cancelled = [];
  ipc.replies = { officials_carried: async () => ["agents"] };
  ipc.sent = [];
  asks.answer = { answer: "done" };
  asks.order = [];
  setOpen([official()]);
});
afterEach(async () => {
  cleanup();
  setOpen(null);
  await act(() => seeWays([]));
  vi.clearAllMocks();
});

const opened = async (more: Parameters<typeof Shown>[0] = {}) => {
  const view = render(<Shown {...more} />);
  await waitFor(() => expect(made).toHaveLength(1));
  return view;
};

describe("the card of a plugin over an agents document", () => {
  it("asks nothing and draws none of its own while no open plugin brings one", async () => {
    setOpen([plugin({ granted: ["docs.read"] })]);
    render(<Shown />);
    await act(async () => undefined);

    expect(ipc.calls).not.toContain("plugin_card");
    expect(document.querySelector("[data-card]")).toBeNull();
  });

  it("draws the card of the plugin over the document, with nothing of Tisty's own around it", async () => {
    const { container } = await opened();

    expect(last().plugin).toMatchObject({ page: "card", entry: "card.html", card: told() });
    expect(container.children).toHaveLength(1);
    expect(container.firstElementChild).toBe(last().frame.parentElement);
    expect(container.textContent).toBe("");
  });

  it("says which plugin it was when its card fails, and leaves nothing of it", async () => {
    ipc.card = mounted();
    setOpen([plugin()]);
    const onFailed = vi.fn();
    const { container } = render(<Shown onFailed={onFailed} />);
    await waitFor(() => expect(made).toHaveLength(1));

    act(() => last().stopped(true));

    expect(onFailed).toHaveBeenCalledWith("Board");
    expect(container.innerHTML).toBe("");
  });

  it.each([
    ["fails", true],
    ["is stopped with no fault told", false],
  ])("leaves no room for the card when the page of the plugin %s", async (_, fault) => {
    await opened();
    act(() => last().stopped(fault));

    expect(document.querySelector("[data-card]")).toBeNull();
  });

  it("tries the card again when the plugin is opened anew", async () => {
    await opened();
    act(() => last().stopped(false));
    act(() => setOpen([official()]));

    await waitFor(() => expect(made).toHaveLength(2));
  });

  it("takes no room and no focus until it says how tall it is, and again with nothing to say", async () => {
    await opened();
    const room = document.querySelector("[data-card]") as HTMLElement;
    expect(last().frame.style.height).toBe("0px");
    expect([room.hasAttribute("data-empty"), last().frame.tabIndex]).toEqual([true, -1]);

    await resize(24);
    expect(last().frame.style.height).toBe("24px");
    expect([room.hasAttribute("data-empty"), last().frame.tabIndex]).toEqual([false, 0]);

    await resize(0);
    expect([room.hasAttribute("data-empty"), last().frame.tabIndex]).toEqual([true, -1]);
    await expect(last().methods["card.resize"].run({ height: "tall" })).rejects.toThrow();
  });

  it("stands no taller than the contract lets a card ask", async () => {
    const { methods } = JSON.parse(
      readFileSync(above("packages/tisty-api/contract/openrpc.json"), "utf8"),
    ) as { methods: { name: string; "x-tisty-limits"?: { heightMost: number } }[] };
    const tallest = methods.find((one) => one.name === "card.resize")?.["x-tisty-limits"]
      ?.heightMost;
    await opened();

    await resize(12_000);

    expect(tallest).toBe(2_400);
    expect(last().frame.style.height).toBe(`${tallest}px`);
  });

  it("opens each document as tall as its card last was", async () => {
    const view = await opened();
    await resize(180);
    view.rerender(<Shown file="other.md" />);
    await waitFor(() => expect(made).toHaveLength(2));
    expect(made[0].stop).toHaveBeenCalled();
    expect(last().frame.style.height).toBe("0px");
    expect(last().plugin.card).toEqual(told({ doc: "other.md" }));

    view.rerender(<Shown />);
    await waitFor(() => expect(made).toHaveLength(3));
    expect(last().frame.style.height).toBe("180px");
  });

  it("tells the same page when the person locks or edits it, or its files change", async () => {
    const view = await opened();
    view.rerender(<Shown editing />);
    expect(last().call).toHaveBeenLastCalledWith("card.changed", told({ editing: true }), 2000);

    view.rerender(<Shown editing one={doc({ print: "p9" })} />);
    expect(last().call).toHaveBeenCalledTimes(2);

    view.rerender(<Shown locked />);
    await act(async () => undefined);
    expect(last().call).toHaveBeenLastCalledWith("card.changed", told({ locked: true }), 2000);

    last().call.mockClear();
    act(() => void window.dispatchEvent(new Event(AGENTS_CHANGED)));
    expect(last().call).toHaveBeenCalledWith("card.changed", told({ locked: true }), 2000);
    expect(made).toHaveLength(1);
  });

  it("tells the same page again when the window gets the focus back, not when the page does", async () => {
    await opened();
    last().call.mockClear();
    act(() => void window.dispatchEvent(new Event("focus")));
    expect(last().call).not.toHaveBeenCalled();
    act(() => {
      for (const back of focused) back();
    });
    expect(last().call).toHaveBeenCalledWith("card.changed", told(), 2000);
  });

  it("is named by its title in the language Tisty speaks", async () => {
    await opened();
    expect(last().frame.title).toBe("Files");
    act(() => adopt("es"));
    expect(last().frame.title).toBe("Archivos");
  });
});

describe("the menu of a folder a card asks Tisty to open", () => {
  const folder = "/home/me/.claude/skills/review";
  const place: Place = {
    ...outside,
    at: `${folder}/SKILL.md`,
    folder,
    said: { state: "synced", writable: true } as unknown as Place["said"],
  };
  const skill = (more: Partial<Place> = {}) =>
    doc({ kind: "skill", name: "review", places: [{ ...place, ...more }] });
  const at = "{home}/.claude/skills/review/SKILL.md";
  const ask = (args: object) =>
    last().methods["card.openMenu"].run({ kind: "agent-place", path: at, x: 0, y: 0, ...args });
  const menu = () => screen.queryByRole("menu");
  const pressed = (args: object = {}) =>
    act(async () => {
      last().acted();
      expect(await ask(args)).toBeNull();
    });

  it("is Tisty's own, says which folder it is of, and pauses it", async () => {
    await opened({ one: skill() });
    expect(last().methods["card.openMenu"].permission).toBe("ui.cards");
    await pressed();

    expect(menu()?.textContent).toContain(folder);
    act(() => screen.getByRole("menuitem").click());
    expect(menu()).toBeNull();
    await waitFor(() => expect(ipc.calls).toContain("agents_turn"));
  });

  it("resumes the folder when it is paused", async () => {
    await opened({ one: skill({ said: { state: "off" } }) });
    await pressed();

    expect(screen.getByRole("menuitem").textContent).toContain(fill("agentResume", "Claude"));
  });

  it("opens only for a click or a key of the person, once for each", async () => {
    await opened({ one: skill() });
    await expect(ask({})).rejects.toMatchObject({
      code: "denied",
      data: { lacks: { by: "person", permission: "gesture", ask: "now" } },
    });
    expect(menu()).toBeNull();

    await pressed();
    await act(async () => void (await expect(ask({})).rejects.toMatchObject({ code: "denied" })));
  });

  it("answers that a place of no part of the document is missing, and leaves the click unspent", async () => {
    await opened({ one: skill() });
    last().acted();
    await expect(ask({ path: "{home}/.codex/hooks.json" })).rejects.toMatchObject({
      code: "missing",
    });
    expect(menu()).toBeNull();

    await act(async () => void (await ask({})));
    expect(menu()).not.toBeNull();
  });

  const whole = { top: 60, tall: 200 };
  it.each([
    ["past its right and its foot", whole, { x: 9_000, y: 9_000 }, { x: 700, top: 260 }],
    ["before its left and its top", whole, { x: -50, y: -9 }, { x: 100, top: 60 }],
    [
      "in the part scrolled off above",
      { top: -900, tall: 2_000 },
      { x: 10, y: 0 },
      { x: 110, top: 0 },
    ],
    [
      "in the part below the window",
      { top: 60, tall: 2_000 },
      { x: 10, y: 1_900 },
      { x: 110, top: window.innerHeight },
    ],
  ])("keeps a point %s within what is seen of the card", async (_, card, asked, kept) => {
    await opened({ one: skill() });
    last().frame.getBoundingClientRect = () => new DOMRect(100, card.top, 600, card.tall);
    const placed = vi.spyOn(keys, "placement");
    await pressed(asked);

    expect(placed.mock.calls[0][0]).toEqual({ ...kept, y: kept.top + 4, right: kept.x });
    placed.mockRestore();
  });

  it("answers the same and opens nothing where there is nothing to pause", async () => {
    await opened({ one: skill({ said: { state: "noConsent" } }) });
    await pressed();
    expect(menu()).toBeNull();
  });

  it.each([{ kind: undefined }, { kind: "doc" }, { path: 3 }, { x: "1" }, { y: Number.NaN }])(
    "refuses %o",
    async (wrong) => {
      await opened({ one: skill() });
      last().acted();
      await expect(ask(wrong)).rejects.toMatchObject({ code: "invalid" });
    },
  );

  it("offers no menu while the whole folder of the agents does not sync", async () => {
    await opened({ one: doc({ kind: "skill", name: "review", places: [place], folderOff: true }) });
    await pressed();

    expect(menu()).toBeNull();
  });
});

describe("a document a card opens to be written in", () => {
  const ask = (args: unknown = { on: true }) => last().methods["card.setEditing"].run(args);

  it.each([
    ["a memory, which its agent writes", { one: doc({ kind: "memory" }) }],
    ["a document of another computer", { one: doc({ here: "otherComputer" }) }],
    ["a locked document", { locked: true }],
  ])("refuses to open %s", async (_, more) => {
    await opened(more);
    last().acted();

    await expect(ask()).rejects.toMatchObject({ code: "locked" });
    expect(hands.onEdit).not.toHaveBeenCalled();
  });

  it("opens and closes for a click or a key of the person, once for each", async () => {
    await opened();
    expect(last().methods["card.setEditing"].permission).toBe("ui.cards");
    await expect(ask()).rejects.toMatchObject({ code: "denied" });
    expect(hands.onEdit).not.toHaveBeenCalled();

    last().acted();
    expect(await ask()).toBeNull();
    await expect(ask()).rejects.toMatchObject({ code: "denied" });
    last().acted();
    expect(await ask({ on: false })).toBeNull();
    expect(hands.onEdit.mock.calls).toEqual([[true], [false]]);
  });

  it.each([
    ["it is locked", { locked: true }],
    ["it is the memory of an assistant", { one: doc({ kind: "memory" }) }],
    ["it is a file of another computer", { one: doc({ here: "otherComputer" }) }],
  ])("stays closed where %s", async (_, more) => {
    await opened(more);
    last().acted();
    await expect(ask()).rejects.toMatchObject({ code: "locked" });
    expect(hands.onEdit).not.toHaveBeenCalled();
  });

  it("refuses what does not say whether", async () => {
    await opened();
    last().acted();
    for (const wrong of [null, {}, { on: 1 }])
      await expect(ask(wrong)).rejects.toMatchObject({ code: "invalid" });
  });
});

describe("the path of a place a card asks Tisty to copy", () => {
  const other = "/home/me/.codex/AGENTS.md";
  const both = () => doc({ places: [outside, { ...outside, at: other }] });
  const copy = (args: object) =>
    last().methods["card.copyPath"].run({ kind: "agent-place", ...args });
  const code = async (args: object) =>
    ((await copy(args).catch((error) => error)) as { code?: string } | null)?.code;
  const given = (over: Partial<OpenPlugin> = {}) =>
    plugin({
      id: "agents",
      name: "Agents",
      provenance: "reviewedToChangeTisty",
      granted: ["ui.cards", "docs.read", "ui.copy"],
      ...over,
    });
  beforeEach(() => setOpen([given()]));

  it.each([
    ["never", {}],
    ["settings", { off: [{ id: "ui.copy" }] }],
    ["now", { off: [{ id: "ui.copy", unasked: true }] }],
  ])("is denied without ui.copy, asked %s, and spends no press", async (ask, over) => {
    setOpen([given({ granted: ["ui.cards", "docs.read"], ...over })]);
    await opened({ one: both() });
    const at = "{home}/.claude/CLAUDE.md";
    last().acted();

    await expect(copy({ path: at })).rejects.toMatchObject({
      code: "denied",
      data: { lacks: { by: "person", permission: "ui.copy", ask } },
    });
    expect(ipc.copied).toEqual([]);
    await act(async () => {
      expect(
        await last().methods["card.openMenu"].run({ kind: "agent-place", path: at, x: 0, y: 0 }),
      ).toBeNull();
    });
  });

  it.each([
    ["{home}/.claude/CLAUDE.md", AT],
    ["{home}/.codex/AGENTS.md", other],
  ])("is the whole one of %s, which the page is never told", async (at, text) => {
    await opened({ one: both() });
    expect(last().methods["card.copyPath"].permission).toBe("ui.cards");
    last().acted();

    expect(await copy({ path: at })).toBeNull();
    expect(ipc.copied).toEqual([{ id: "agents", content: { text } }]);
  });

  it("is copied only for a click or a key of the person, once for each", async () => {
    await opened({ one: both() });
    const at = "{home}/.claude/CLAUDE.md";
    await expect(copy({ path: at })).rejects.toMatchObject({
      code: "denied",
      data: { lacks: { by: "person", permission: "gesture", ask: "now" } },
    });

    last().acted();
    const answers = await Promise.all([code({ path: at }), code({ path: at })]);
    expect(answers.filter((one) => one === "denied")).toHaveLength(1);
    expect(ipc.copied).toHaveLength(1);
  });

  it.each([
    ["missing", { path: "{home}/.codex/hooks.json" }],
    ["missing", { path: AT }],
    ["invalid", { path: 3 }],
    ["invalid", { kind: undefined, path: "{home}/.claude/CLAUDE.md" }],
    ["invalid", { kind: "doc", path: "{home}/.claude/CLAUDE.md" }],
  ])("is refused as %s for %o, and nothing is copied", async (why, args) => {
    await opened({ one: both() });
    last().acted();
    expect(await code(args)).toBe(why);
    expect(ipc.copied).toEqual([]);
  });

  it("is refused as invalid with no arguments at all", async () => {
    await opened({ one: both() });
    last().acted();

    await expect(last().methods["card.copyPath"].run(null)).rejects.toMatchObject({
      code: "invalid",
    });
    expect(ipc.copied).toEqual([]);
  });

  it.each([
    ["failed", "failed"],
    ["stopped", "stopped"],
    ["denied", "failed"],
  ])("passes on %s from the copy as %s", async (told, why) => {
    ipc.refusal = { code: told };
    await opened({ one: both() });
    last().acted();
    expect(await code({ path: "{home}/.claude/CLAUDE.md" })).toBe(why);
  });
});

it.each(["card.copyPath", "card.openMenu"])(
  "a card of a plugin made for the first minor is refused a place of it by %s",
  async (method) => {
    setOpen([official()]);
    ipc.sent = [];
    await opened({ one: doc({ places: [outside] }) });
    last().acted();
    const args = { kind: "place", place: "notes", path: "one.md", x: 0, y: 0 };
    await expect(last().methods[method].run(args)).rejects.toMatchObject({ code: "invalid" });
    expect(ipc.sent.filter((one) => one.cmd === "plugin_placed_at")).toEqual([]);
  },
);

describe("the path a card copies of what is in a place of its plugin", () => {
  const whole = "/home/me/notes/review/one.md";
  const args = { kind: "place", place: "notes", path: "review/one.md" };
  const copy = (asked: object) => last().methods["card.copyPath"].run(asked);
  const asks = () => ipc.sent.filter((one) => one.cmd === "plugin_placed_at");
  beforeEach(async () => {
    setOpen([
      plugin({
        id: "agents",
        name: "Agents",
        provenance: "reviewedToChangeTisty",
        granted: ["ui.cards", "docs.read", "ui.copy"],
        speaksNext: true,
      }),
    ]);
    ipc.replies = { plugin_placed_at: async () => whole };
    ipc.copied = [];
    ipc.sent = [];
    await opened({ one: doc({ places: [outside] }) });
  });
  afterEach(() => {
    ipc.replies = {};
  });

  it.each([
    [args, "review/one.md"],
    [{ ...args, path: "." }, null],
  ])("is found by Tisty, and the page is told nothing", async (asked, file) => {
    last().acted();
    expect(await copy(asked)).toBeNull();
    expect(asks()).toEqual([
      { cmd: "plugin_placed_at", args: { id: "agents", place: "notes", file } },
    ]);
    expect(ipc.copied).toEqual([{ id: "agents", content: { text: whole } }]);
  });

  it("is looked for only after a click or a key of the person", async () => {
    await expect(copy(args)).rejects.toMatchObject({ code: "denied" });
    expect(asks()).toEqual([]);
  });

  it.each([
    ["missing", async () => null],
    ["invalid", async () => Promise.reject({ code: "invalid" })],
    ["failed", async () => Promise.reject({ code: "unwritable" })],
  ])("is refused as %s when Tisty says so", async (code, reply) => {
    ipc.replies = { plugin_placed_at: reply };
    last().acted();
    await expect(copy(args)).rejects.toMatchObject({ code });
    expect(ipc.copied).toEqual([]);
  });

  it.each([
    { kind: "place", path: "one.md" },
    { kind: "agent-place", place: "notes", path: "one.md" },
    { kind: "place", place: "notes" },
  ])("is refused when it is not said whole: %o", async (asked) => {
    last().acted();
    await expect(copy(asked)).rejects.toMatchObject({ code: "invalid" });
    expect(asks()).toEqual([]);
  });
});

describe("the menu a card opens of what is in a place of its plugin", () => {
  const whole = "/home/me/notes/review/one.md";
  const args = { kind: "place", place: "notes", path: "review/one.md", x: 0, y: 0 };
  const sentTo = (cmd: string) => ipc.sent.filter((one) => one.cmd === cmd).map((one) => one.args);
  const ask = async (asked: object = args) => {
    last().acted();
    let said: unknown;
    await act(async () => {
      said = await last().methods["card.openMenu"].run(asked);
    });
    return said;
  };
  const pick = (name: string) =>
    act(async () => {
      fireEvent.click(screen.getByRole("menuitem", { name }));
    });
  beforeEach(async () => {
    // No ui.copy: it is the person who copies, in a menu of Tisty.
    setOpen([
      plugin({
        id: "agents",
        name: "Agents",
        granted: ["ui.cards", "docs.read"],
        speaksNext: true,
      }),
    ]);
    ipc.replies = { plugin_placed_at: async () => whole };
    ipc.copied = [];
    ipc.sent = [];
    ipc.wrote = [];
    await opened({ one: doc({ places: [outside] }) });
  });
  afterEach(() => {
    ipc.replies = {};
  });

  it("copies its whole path, and the page is told neither that nor what was chosen", async () => {
    expect(await ask()).toBeNull();
    await pick(t("pluginPlaceCopy"));

    expect(ipc.wrote).toEqual([whole]);
    expect(ipc.copied).toEqual([]);
    expect(sentTo("plugin_placed_show")).toEqual([]);
  });

  it("shows it in its folder by the names the plugin gave, for Rust to look again", async () => {
    await ask({ ...args, path: "." });
    await pick(t("pluginPlaceShow"));

    expect(sentTo("plugin_placed_show")).toEqual([{ id: "agents", place: "notes", file: null }]);
  });

  it("has no pause where none of its mirrors goes, or when that cannot be told", async () => {
    for (const reply of [async () => null, async () => Promise.reject({ code: "unreadable" })]) {
      ipc.replies = { plugin_placed_at: async () => whole, plugin_placed_going: reply };
      await ask();
      expect(screen.getAllByRole("menuitem")).toHaveLength(2);
      await pick(t("pluginPlaceCopy"));
    }
    expect(sentTo("plugin_placed_pause")).toEqual([]);
  });

  it.each([
    [false, "agentPause"],
    [true, "agentResume"],
  ] as const)("turns what goes to its place, paused %s", async (paused, word) => {
    ipc.replies = {
      plugin_placed_at: async () => whole,
      plugin_placed_going: async () => ({ title: "Notes", paused }),
      plugin_placed_pause: async () => null,
    };
    expect(await ask()).toBeNull();
    await pick(fill(word, "Notes"));

    expect(sentTo("plugin_placed_pause")).toEqual([
      { id: "agents", place: "notes", paused: !paused },
    ]);
    expect(screen.queryByRole("menu")).toBeNull();
  });

  it("tells the person when more than that place is paused", async () => {
    ipc.replies = {
      plugin_placed_at: async () => whole,
      plugin_placed_going: async () => ({ title: "Notes", paused: true }),
      plugin_placed_pause: async () => Promise.reject({ code: "pluginPlaceHeld" }),
    };
    await ask();
    await pick(fill("agentResume", "Notes"));

    await waitFor(() => expect(hands.onError).toHaveBeenCalledWith(t("pluginPlaceHeld")));
  });

  it("opens none of what the plugin may not read, nor without the person", async () => {
    await expect(last().methods["card.openMenu"].run(args)).rejects.toMatchObject({
      code: "denied",
    });
    ipc.replies = { plugin_placed_at: async () => null };
    await expect(ask()).rejects.toMatchObject({ code: "missing" });
    expect(screen.queryByRole("menu")).toBeNull();
  });
});

describe("what a card asks to write", () => {
  const keep = () =>
    act(async () => {
      last().acted();
      await last().methods["agents.keep"].run({});
    });

  it("waits for the words not saved yet, then ends the writing and reads the document again", async () => {
    await opened({ editing: true });
    await keep();

    expect(asks.order).toEqual(["saved", "asked"]);
    expect(hands.onEdit).toHaveBeenCalledWith(false);
    await waitFor(() => expect(hands.onTaken).toHaveBeenCalled());
    await waitFor(() => expect(desk.papersChanged).toHaveBeenCalled());
  });

  it("tries a hook with the words saved, and leaves the person writing", async () => {
    await opened({ editing: true });
    await act(async () => {
      last().acted();
      await last().methods["agents.runHook"].run({});
    });

    expect(asks.order).toEqual(["saved", "tried"]);
    expect(hands.onEdit).not.toHaveBeenCalled();
    expect(desk.papersChanged).not.toHaveBeenCalled();
  });

  it("runs a script with the words saved, once for each press in the card, and leaves the person writing", async () => {
    setOpen([
      plugin({
        id: "agents",
        name: "Agents",
        provenance: "reviewedToChangeTisty",
        speaksNext: true,
      }),
    ]);
    await opened({ editing: true });
    const script = last().methods["processes.run"];
    expect(script.permission).toBe("processes.run");
    await expect(script.run({})).rejects.toThrow("denied");
    await act(async () => {
      last().acted();
      await script.run({});
    });
    await expect(script.run({})).rejects.toThrow("denied");

    expect(asks.order).toEqual(["saved", "ran"]);
    expect(hands.onEdit).not.toHaveBeenCalled();
    expect(desk.papersChanged).not.toHaveBeenCalled();
  });

  it("asks nothing once its document was left, though the person had just pressed in it", async () => {
    setOpen([plugin({ id: "agents", provenance: "reviewedToChangeTisty", speaksNext: true })]);
    const view = await opened();
    const { methods, acted } = last();
    view.rerender(<Shown asleep />);
    acted();

    await expect(methods["processes.run"].run({})).rejects.toThrow("denied");
    await expect(methods["agents.runHook"].run({})).rejects.toThrow("denied");
    view.rerender(<Shown />);
    await act(async () => void (await methods["processes.run"].run({})));

    expect(asks.order).toEqual(["saved", "ran"]);
  });

  it("counts a hook from now on and leaves the person writing", async () => {
    ipc.held = ["agents.setMeterMark"];
    await opened({ editing: true });
    await act(async () => {
      last().acted();
      const marked = last().methods["agents.setMeterMark"].run({ id: FILE, on: true });
      await waitFor(() => expect(ipc.asked).toHaveLength(1));
      ipc.asked[0].answer({ answer: "done" });
      await expect(marked).resolves.toEqual({ answer: "done" });
    });

    expect(asks.order).toEqual([]);
    expect(hands.onEdit).not.toHaveBeenCalled();
    expect(desk.papersChanged).not.toHaveBeenCalled();
  });

  it("takes the hooks of the agents, and no script of its own before the API 1.1", async () => {
    await opened();

    for (const name of [
      "agents.createHook",
      "agents.setHook",
      "agents.setHookEntry",
      "agents.setMeterMark",
    ])
      expect(last().methods[name].permission).toBe("agents.hooks");
    expect(last().methods["processes.run"]).toBeUndefined();
  });

  it.each(["declined", "failed"])(
    "leaves the person writing when it ends as %s",
    async (answer) => {
      asks.answer = { answer };
      await opened({ editing: true });
      await keep();

      expect(hands.onEdit).not.toHaveBeenCalled();
      expect(hands.onTaken).not.toHaveBeenCalled();
    },
  );

  it("asks nothing when the words could not be saved, and the person is told", async () => {
    hands.onSettle.mockRejectedValueOnce({ code: "unsavedStays" });
    await opened();
    last().acted();

    await expect(last().methods["agents.keep"].run({})).rejects.toMatchObject({ code: "failed" });
    expect(asks.order).toEqual([]);
    expect(hands.onError).toHaveBeenCalledWith(t("unsavedStays"));
  });
});

describe("what a card asks ahead", () => {
  const READ = ["agents.get", "docs.get"];
  const GRANTED = ["ui.cards", "docs.read", "agents.read"];
  const AHEAD = [{ method: "agents.get" }, { method: "docs.get" }] as const;
  const reader = (granted = GRANTED, ahead: readonly PluginCardAhead[] = AHEAD) => {
    const { contributes } = plugin();
    const cards = contributes.cards?.map((one) => ({ ...one, ahead }));
    return plugin({ granted, contributes: { ...contributes, cards } });
  };
  const without = (lacked: string) => reader(GRANTED.filter((one) => one !== lacked));
  const ask = (method: string, id = FILE) => last().methods[method].run({ id });
  const askedFor = () => ipc.asked.map(({ method, args }) => ({ method, args }));
  const both = (id = FILE) => READ.map((method) => ({ method, args: { id } }));
  const tokens = () => ipc.asked.slice(0, 2).map((one) => one.call);
  const answered = (from: number, word: string, to = from + 2) => {
    for (const one of ipc.asked.slice(from, to)) one.answer(`${word} ${one.method}`);
  };
  const askedAnew = async () => {
    const got = READ.map((method) => ask(method));
    expect(askedFor()).toEqual([...both(), ...both()]);
    answered(0, "old");
    answered(2, "new");
    expect(await Promise.all(got)).toEqual(["new agents.get", "new docs.get"]);
  };

  beforeEach(() => {
    ipc.held = READ;
    ipc.card = mounted();
    setOpen([reader()]);
  });

  it("asks both before the card asks anything, and hands it those answers", async () => {
    await opened();
    expect(askedFor()).toEqual(both());
    answered(0, "early");

    expect(await Promise.all(READ.map((method) => ask(method)))).toEqual([
      "early agents.get",
      "early docs.get",
    ]);
    expect(ipc.asked).toHaveLength(2);
    expect(ipc.cancelled).toEqual([]);
  });

  it.each(READ)(
    "hands the card the refusal of %s, asked ahead, and the other answer",
    async (no) => {
      await opened();
      const data = { id: FILE };
      for (const one of ipc.asked)
        if (one.method === no) one.refuse({ code: -1, message: "denied", data });
        else one.answer(`early ${one.method}`);

      for (const method of READ)
        if (method === no)
          await expect(ask(method)).rejects.toMatchObject({ code: "denied", data });
        else expect(await ask(method)).toBe(`early ${method}`);
      expect(ipc.asked).toHaveLength(2);
    },
  );

  it("asks nothing ahead for a card that did not say so, an official's too", async () => {
    ipc.card = officials();
    setOpen([{ ...official(), granted: GRANTED }]);
    await opened();

    expect(ipc.asked).toEqual([]);
  });

  it("asks only for what the card said, in its order", async () => {
    setOpen([reader(GRANTED, [...AHEAD].reverse())]);
    const view = await opened();
    expect(askedFor()).toEqual(both().reverse());

    view.unmount();
    ipc.asked.length = 0;
    setOpen([reader(GRANTED, [{ method: "docs.get" }])]);
    render(<Shown />);
    await waitFor(() => expect(askedFor()).toEqual([{ method: "docs.get", args: { id: FILE } }]));
  });

  it.each([
    ["mirror.list", "mirror.in"],
    ["mirror.list", "mirror.out"],
    ["reviews.list", "reviews.read"],
    ["reviews.list", "reviews.propose"],
  ] as const)("asks %s ahead of its document alone, with %s", async (method, opens) => {
    ipc.held = [method];
    setOpen([reader(["ui.cards", opens], [{ method }, { method: "docs.get" }])]);
    await opened();
    const args = { of: { doc: FILE } };
    expect(askedFor()).toEqual([{ method, args }]);
    ipc.asked[0].answer("early");

    expect(await last().methods[method].run(args)).toBe("early");
    expect(ipc.asked).toHaveLength(1);
  });

  it.each([
    ["agents.read", "docs.get"],
    ["docs.read", "agents.get"],
  ])("without %s asks ahead only %s", async (lacked, left) => {
    setOpen([without(lacked)]);
    await opened();

    expect(askedFor()).toEqual([{ method: left, args: { id: FILE } }]);
  });

  it("never hands the card of another document what was asked for the one before", async () => {
    const view = await opened();
    view.rerender(<Shown file="other.md" />);
    await waitFor(() => expect(made).toHaveLength(2));
    expect(ipc.cancelled).toEqual(tokens());
    expect(askedFor()).toEqual([...both(), ...both("other.md")]);
    answered(2, "other");
    answered(0, "late");

    expect(await Promise.all(READ.map((method) => ask(method, "other.md")))).toEqual([
      "other agents.get",
      "other docs.get",
    ]);
    expect(ipc.asked).toHaveLength(4);
  });

  it("hands nothing asked ahead to a call for another document", async () => {
    await opened();
    answered(0, "early");

    const got = ask("agents.get", "other.md");
    expect(askedFor()[2]).toEqual({ method: "agents.get", args: { id: "other.md" } });
    answered(2, "other");

    expect(await got).toBe("other agents.get");
    expect(ipc.cancelled).toEqual([ipc.asked[0].call]);
  });

  it.each([
    [
      "the places of the document change",
      (view: ReturnType<typeof render>) =>
        view.rerender(<Shown one={doc({ places: [{ ...outside, at: "/elsewhere" }] })} />),
    ],
    [
      "the document is locked",
      (view: ReturnType<typeof render>) => view.rerender(<Shown locked />),
    ],
    [
      "the agents change",
      () => void act(() => void window.dispatchEvent(new Event(AGENTS_CHANGED))),
    ],
  ])("asks again when %s before the card asks", async (_, changes) => {
    const view = await opened();
    changes(view);
    await act(async () => undefined);
    expect(made).toHaveLength(1);
    expect(ipc.cancelled).toEqual(tokens());

    await askedAnew();
  });

  it.each([
    ["agents.read", "docs.get"],
    ["docs.read", "agents.get"],
  ])("drops what was asked while the plugin still had %s", async (taken, left) => {
    await opened();
    act(() => setOpen([without(taken)]));
    await waitFor(() => expect(made).toHaveLength(2));
    expect(ipc.cancelled).toEqual(tokens());
    expect(askedFor()).toEqual([...both(), { method: left, args: { id: FILE } }]);
    answered(0, "old");
    answered(2, "new");

    expect(await ask(left)).toBe(`new ${left}`);
  });

  it("asks again after the card writes and before it takes what was asked ahead", async () => {
    await opened();
    await act(async () => {
      last().acted();
      await last().methods["agents.runHook"].run({});
    });
    expect(asks.order).toEqual(["saved", "tried"]);
    expect(ipc.cancelled).toEqual(tokens());

    await askedAnew();
  });
});

describe("the click behind what a card asks", () => {
  it("counts from the call, however long the words take to be kept", async () => {
    let settled = () => {};
    hands.onSettle.mockImplementationOnce(
      () =>
        new Promise<undefined>((done) => {
          settled = () => done(undefined);
        }),
    );
    await opened();
    const clock = vi.spyOn(performance, "now");
    clock.mockReturnValue(1_000);
    last().acted();
    const asked = last().methods["agents.keep"].run({});
    await waitFor(() => expect(hands.onSettle).toHaveBeenCalled());
    clock.mockReturnValue(9_000);
    settled();

    await act(async () => void (await asked));
    expect(asks.order).toEqual(["asked"]);
    clock.mockRestore();
  });

  it("is needed before the words are touched at all", async () => {
    await opened();

    await expect(last().methods["agents.keep"].run({})).rejects.toThrow("denied");
    expect(hands.onSettle).not.toHaveBeenCalled();
  });
});

describe("the heights kept", () => {
  it("keeps the last two hundred and lets the oldest go", () => {
    for (let at = 0; at <= 200; at += 1) keepHeight(mounted(), `${at}.md`, at + 1);

    expect(heightOf(mounted(), "0.md")).toBe(0);
    expect(heightOf(mounted(), "1.md")).toBe(2);
    expect(heightOf(mounted(), "200.md")).toBe(201);
    expect(Object.keys(JSON.parse(localStorage.getItem("tisty.cards") ?? "{}"))).toHaveLength(200);
  });
});

const pageCard = (file: string, one = doc()): CardShown => ({
  card: { doc: one, file, id: file, editing: false, locked: false, ...hands },
});

const Laid = (props: {
  shown: CardShown | null;
  unseen: readonly (CardShown | null)[];
  leaving?: boolean;
}) => (
  <LaidCards
    {...props}
    fileOf={(one) => one.card.file}
    draw={(one) => <LentCard {...one} writing={false} />}
  />
);

const pageFor = (file: string) => {
  const found = made.find((one) => (one.plugin.card as { doc: string }).doc === file);
  if (!found) throw new Error(`no page for ${file}`);
  return found;
};

const slotOf = (file: string) => pageFor(file).frame.closest("[data-card]")?.parentElement;

describe("the card drawn unseen before its document is shown", () => {
  const first = pageCard("first.md", doc({ label: "First" }));
  const second = pageCard("second.md", doc({ label: "Second" }));

  const drawnUnseen = async () => {
    const view = render(<Laid shown={first} unseen={[null, second]} />);
    await waitFor(() => expect(made).toHaveLength(2));
    return view;
  };

  it("is out of reach and out of the reading while unseen, unlike the one shown", async () => {
    await drawnUnseen();

    expect(slotOf("second.md")?.hasAttribute("inert")).toBe(true);
    expect(slotOf("second.md")?.getAttribute("aria-hidden")).toBe("true");
    expect(slotOf("first.md")?.hasAttribute("inert")).toBe(false);
    expect(slotOf("first.md")?.hasAttribute("aria-hidden")).toBe(false);
  });

  it("is shown on the very page it was drawn in, never taken out nor told to look again", async () => {
    const { container, rerender } = await drawnUnseen();
    const [one, next] = [pageFor("first.md"), pageFor("second.md")];
    const slot = slotOf("second.md") as HTMLElement;
    const moved = new MutationObserver(() => undefined);
    moved.observe(container, { childList: true, subtree: true });

    rerender(<Laid shown={first} unseen={[second, null]} />);
    rerender(<Laid shown={second} unseen={[null, null]} />);
    await act(async () => undefined);

    const removed = moved.takeRecords().flatMap((record) => [...record.removedNodes]);
    moved.disconnect();
    expect(removed.some((node) => node.contains(next.frame))).toBe(false);
    expect(made).toHaveLength(2);
    expect(document.querySelector("iframe")).toBe(next.frame);
    expect(next.stop).not.toHaveBeenCalled();
    expect(next.call).not.toHaveBeenCalledWith("card.changed", expect.anything(), 2000);
    expect(one.stop).toHaveBeenCalled();
    expect(slot.hasAttribute("inert")).toBe(false);
    expect(slot.hasAttribute("aria-hidden")).toBe(false);
  });

  it("puts the one left behind out of reach, still in sight and read aloud", async () => {
    const { rerender } = await drawnUnseen();

    rerender(<Laid shown={first} unseen={[second, null]} leaving />);

    expect(slotOf("first.md")?.hasAttribute("inert")).toBe(true);
    expect(slotOf("first.md")?.hasAttribute("aria-hidden")).toBe(false);
    expect(slotOf("first.md")?.classList).toContain("card-leaving");
    expect(pageFor("first.md").frame.closest('[aria-hidden="true"]')).toBeNull();
  });

  it("lays the one left behind only once when it is asked for again", async () => {
    const warned = vi.spyOn(console, "error").mockImplementation(() => undefined);
    const { rerender } = await drawnUnseen();
    const { frame } = pageFor("first.md");

    rerender(<Laid shown={first} unseen={[second, { ...first }]} leaving />);
    rerender(<Laid shown={first} unseen={[null, null]} />);

    expect(warned).not.toHaveBeenCalled();
    warned.mockRestore();
    expect([...document.querySelectorAll("iframe")]).toEqual([frame]);
    expect(made).toHaveLength(2);
  });

  it("takes no room over the page while unseen", async () => {
    await drawnUnseen();

    const said = [...(slotOf("second.md")?.classList ?? [])];
    const tall = said.find((one) => one.startsWith("h-"));
    expect(said).toContain(`-mb-${tall?.slice(2)}`);
    expect(said).toContain("overflow-clip");
  });
});

describe("a card that says it is drawn", () => {
  const drawnBy = async (onDrawn: () => void) => {
    render(<Laid shown={null} unseen={[{ ...pageCard(FILE), onDrawn }]} />);
    await act(async () => undefined);
  };
  const sizedTo = (height: number) =>
    act(async () => void (await last().methods["card.resize"].run({ height })));

  it.each([120, 0])("waits for its page to say it is %i tall", async (height) => {
    const onDrawn = vi.fn();
    await drawnBy(onDrawn);
    await waitFor(() => expect(made).toHaveLength(1));
    expect(onDrawn).not.toHaveBeenCalled();

    await sizedTo(height);

    expect(onDrawn).toHaveBeenCalled();
  });

  it("says so where it turns out that no plugin draws it", async () => {
    let answer: () => void = () => undefined;
    ipc.hold = new Promise((done) => {
      answer = done;
    });
    ipc.card = null;
    const onDrawn = vi.fn();
    await drawnBy(onDrawn);
    expect(onDrawn).not.toHaveBeenCalled();

    await act(async () => answer());

    expect(onDrawn).toHaveBeenCalled();
    expect(made).toHaveLength(0);
  });

  it("says so where no open plugin brings a card at all", async () => {
    setOpen([plugin({ granted: ["docs.read"] })]);
    const onDrawn = vi.fn();
    await drawnBy(onDrawn);

    expect(onDrawn).toHaveBeenCalled();
    expect(ipc.calls).not.toContain("plugin_card");
  });

  it("says so where its page stops before saying anything", async () => {
    const onDrawn = vi.fn();
    await drawnBy(onDrawn);
    await waitFor(() => expect(made).toHaveLength(1));
    expect(onDrawn).not.toHaveBeenCalled();

    await act(async () => last().stopped(true));

    expect(onDrawn).toHaveBeenCalled();
  });
});
