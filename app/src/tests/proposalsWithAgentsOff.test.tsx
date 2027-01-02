import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Filed } from "../core";
import { fill, t } from "../locales";
import { cardFell } from "../plugins/calls/interface/around";
import { tellAgentsWork } from "../plugins/kept/agentsWork";
import { setOpen } from "../plugins/kept/opened";
import { tellWent } from "../plugins/running/went";
import Docs from "../ui/Docs";
import { SETTLES_MS } from "../ui/settled";
import { change } from "./agentChange";

const RULE = "---\nagent: claude/rule/CLAUDE.md\n---\n# Reglas\n\nSé breve.\n";

vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDesk: () => ({ papersChanged: () => {} }),
  useDeskActs: () => ({ papersChanged: () => {} }),
}));

const ipc = vi.hoisted(() => ({
  card: null as unknown,
  proposed: true,
  here: "applied",
  asked: 0,
  settled: [] as string[],
}));

interface Wired {
  readonly methods: Record<string, { run(args: unknown): Promise<unknown> }>;
  readonly onActed?: () => void;
}
const stopped = vi.hoisted(() => ({ last: undefined as (() => void) | undefined }));
const card = vi.hoisted(() => ({
  wired: null as unknown,
  opened: undefined as { editing: boolean } | undefined,
  told: vi.fn(),
}));

vi.mock("../plugins/running/frame", async (original) => ({
  ...(await original<typeof import("../plugins/running/frame")>()),
  mountPlugin: (
    into: HTMLElement,
    whose: { card?: { editing: boolean } },
    wiring: Wired & { onStopped?: () => void },
  ) => {
    stopped.last = wiring.onStopped;
    card.opened = whose.card;
    card.wired = wiring;
    const frame = document.createElement("iframe");
    into.append(frame);
    queueMicrotask(() => void wiring.methods["card.resize"].run({ height: 80 }));
    const call = (name: string, args: unknown) => {
      card.told(name, args);
      return Promise.resolve(null);
    };
    const bridge = { call, stop: () => {}, stopped: false };
    return { frame, bridge, stop: () => frame.remove() };
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  ask: () => Promise.resolve(true),
  save: () => Promise.resolve(null),
  open: () => Promise.resolve(null),
}));

vi.mock("@tauri-apps/api/core", async () => ({
  invoke: (await import("./opened")).opening(
    (cmd: string, { asked }: { asked?: { do: string } } = {}) => {
      switch (cmd) {
        case "plugin_card":
          ipc.asked += 1;
          return Promise.resolve(ipc.card);
        case "agent_change":
          return Promise.resolve(change());
        case "doc_read":
          return Promise.resolve(RULE);
        case "doc_backable":
          return Promise.resolve(false);
        case "capture_known":
          return Promise.resolve({ lists: [], tags: [] });
        case "read":
          return Promise.resolve({ title: "", tags: [], spans: [], offers: [] });
        case "agent_hook_look_wsl":
          return Promise.resolve([]);
        case "agent_doc":
          if (asked?.do) ipc.settled.push(asked.do);
          return Promise.resolve({
            kind: "rule",
            level: "claude",
            named: "Claude",
            name: "CLAUDE.md",
            label: "Reglas",
            code: false,
            folderOff: false,
            here: ipc.here,
            print: "p1",
            proposal: ipc.proposed
              ? {
                  print: "q1",
                  via: "Claude Code",
                  at: "2026-11-19T10:42:00Z",
                  stale: false,
                  unfit: null,
                  against: null,
                  signals: [],
                  lines: [{ side: "file", text: "Tests always." }],
                }
              : null,
            called: { title: "CLAUDE.md", of: { is: "mine" } },
            rivals: [],
            places: [],
            own: { about: null, fields: [], raw: null },
            missed: [],
            unasked: [],
            absent: [],
            copyTo: [],
            clipboard: false,
          });
        default:
          return Promise.resolve(null);
      }
    },
  ),
}));

vi.mock("../ui/Sheet", () => ({
  default: ({ above, reading }: { above?: React.ReactNode; reading?: boolean }) => (
    <div data-testid="sheet" data-reading={reading}>
      {above}
    </div>
  ),
}));

const known: Filed[] = [
  { id: "01A", file: "a3f1-0009", title: "", folder: "01C", archived: false, away: false },
];
const folder = (id: string, name: string, parent: string | null) => ({
  id,
  name,
  parent,
  icon: null,
  holds: 1,
  archived: false,
  away: false,
});
const folders = [folder("01R", "AGENTS", null), folder("01C", "Claude", "01R")];

beforeEach(() => {
  ipc.card = null;
  ipc.proposed = true;
  ipc.here = "applied";
  ipc.asked = 0;
  ipc.settled = [];
  tellWent(["agents"]);
  setOpen([]);
  tellAgentsWork(false);
});
afterEach(() => {
  cleanup();
  setOpen(null);
  tellWent([]);
  tellAgentsWork(true);
});

const board: OpenPlugin = {
  id: "board",
  name: "Board",
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    cards: [{ id: "file", title: "Files", root: "agents", entry: "card.html" }],
  },
  granted: ["ui.cards", "docs.read"],
};

const theirs = (over: object = {}): OpenPlugin => ({
  ...board,
  id: "agents",
  provenance: "reviewedToChangeTisty",
  ...over,
});
const lent = { plugin: "agents", card: "file", entry: "card.html", official: true };

const docs = () => (
  <Docs
    open="a3f1-0009"
    known={known}
    folders={folders as never}
    onKept={vi.fn()}
    onError={vi.fn()}
  />
);

describe("an agent's document with a proposal while Agents is off", () => {
  it("shows the proposal without the card, and the card without the notice once it is on", async () => {
    render(docs());
    const proposal = { name: t("agentProposalLabel") };
    expect(await screen.findByRole("status", proposal, { timeout: 3000 })).toBeTruthy();
    expect(screen.getByText(t("agentProposalsOff"))).toBeTruthy();
    expect(document.querySelector("[data-card]")).toBeNull();

    ipc.card = lent;
    act(() => {
      tellWent([]);
      tellAgentsWork(true);
      setOpen([theirs()]);
    });
    await waitFor(() => expect(document.querySelector("[data-card] iframe")).not.toBeNull());
    expect(screen.getByRole("status", proposal)).toBeTruthy();
    expect(screen.queryByText(t("agentProposalsOff"))).toBeNull();
  });

  it("gives no notice once another plugin keeps the folder, since what is approved reaches the files", async () => {
    tellAgentsWork(true);
    render(docs());

    const proposal = { name: t("agentProposalLabel") };
    expect(await screen.findByRole("status", proposal, { timeout: 3000 })).toBeTruthy();
    expect(screen.queryByText(t("agentProposalsOff"))).toBeNull();
  });

  it("gives the notice too where Agents was never installed", async () => {
    tellWent([]);
    setOpen([]);
    render(docs());

    expect(await screen.findByText(t("agentProposalsOff"))).toBeTruthy();
  });
});

describe("a document under the card of another plugin while Agents is off", () => {
  const turn = (on: boolean) =>
    act(async () => {
      const { methods, onActed } = card.wired as Wired;
      onActed?.();
      expect(await methods["card.setEditing"].run({ on })).toBeNull();
    });
  const reading = () => screen.getByTestId("sheet").dataset.reading;
  const editing = () =>
    (card.told.mock.calls.filter(([name]) => name === "card.changed").pop()?.[1] ?? card.opened)
      ?.editing;

  it("closes and opens for writing as the card says, and opens if the card fails", async () => {
    ipc.card = { plugin: "board", card: "file", entry: "card.html", official: false };
    setOpen([board]);
    render(docs());
    await waitFor(() => expect(document.querySelector("[data-card] iframe")).toBeTruthy());
    await waitFor(() => expect(reading()).toBe("false"));

    await turn(false);
    expect(reading()).toBe("true");
    expect(editing()).toBe(false);
    await turn(true);
    expect(reading()).toBe("false");
    expect(editing()).toBe(true);

    await turn(false);
    act(() => stopped.last?.());
    await waitFor(() => expect(reading()).toBe("false"));
  });

  it("opens to be read when the card says so, until it opens it, and for writing if it fails", async () => {
    ipc.card = { plugin: "board", card: "file", entry: "card.html", official: false };
    const [first] = board.contributes.cards ?? [];
    setOpen([
      { ...board, contributes: { ...board.contributes, cards: [{ ...first, reading: true }] } },
    ] as OpenPlugin[]);
    render(docs());
    await waitFor(() => expect(document.querySelector("[data-card] iframe")).toBeTruthy());
    expect(reading()).toBe("true");
    expect(editing()).toBe(false);

    await turn(true);
    expect(reading()).toBe("false");
    await turn(false);
    expect(reading()).toBe("true");

    act(() => stopped.last?.());
    await waitFor(() => expect(reading()).toBe("false"));
  });
});

describe("the panel at the right of an agent's document", () => {
  const panel = () =>
    screen.queryByRole("button", { name: new RegExp(`${t("asideShow")}|${t("asideHide")}`) });
  const showing = (over: object): OpenPlugin => ({
    ...board,
    contributes: {
      ...board.contributes,
      cards: board.contributes.cards?.map((one) => ({ ...one, ...over })),
    },
  });
  const own = (over: object): OpenPlugin => ({
    ...showing(over),
    id: "agents",
    provenance: "reviewedToChangeTisty",
  });

  it.each([
    ["stays away unless the card asks for it", [], own({}), false],
    ["stands beside the card that asks for it", [], own({ panel: "shown" }), true],
    ["is of any document while no plugin shows the folder", ["agents"], null, true],
  ] as const)("%s", async (_, went, plugin, there) => {
    tellWent(went);
    ipc.card = plugin ? lent : null;
    setOpen(plugin ? [plugin] : []);
    render(docs());
    await screen.findByRole("status", { name: t("agentProposalLabel") }, { timeout: 3000 });
    expect(panel() !== null).toBe(there);
  });

  it("comes back while the card is down", async () => {
    tellWent([]);
    ipc.card = lent;
    setOpen([own({})]);
    render(docs());
    await screen.findByRole("status", { name: t("agentProposalLabel") }, { timeout: 3000 });
    let answered = () => {};
    act(() => {
      answered = cardFell("a3f1-0009");
    });
    expect(panel()).toBeTruthy();
    act(() => answered());
    expect(panel()).toBeNull();
  });
});

describe("an agent's document with a proposal, whatever becomes of the plugins", () => {
  const signed = { plugin: "board", card: "file", entry: "card.html", official: false };
  const official: OpenPlugin = {
    ...board,
    id: "agents",
    name: "Agents",
    provenance: "reviewedToChangeTisty",
  };
  const states: [string, readonly "agents"[], OpenPlugin[], unknown][] = [
    ["Agents turned off or removed", ["agents"], [], null],
    ["Agents stopped, and no other plugin", [], [], null],
    [
      "Agents running, and its card",
      [],
      [official],
      { ...signed, plugin: "agents", official: true },
    ],
    ["Agents running, and Tisty chosen", [], [official], null],
    ["Agents off, and another plugin showing the folder", ["agents"], [board], signed],
    ["Agents stopped, and another plugin showing the folder", [], [board], signed],
  ];

  const see = () => screen.findByRole("button", { name: t("agentProposalSee") }, { timeout: 3000 });

  it.each(states)("is told once, and settled in Tisty's window, with %s", async (...state) => {
    const [, went, open, card] = state;
    ipc.card = card;
    tellWent(went);
    setOpen(open);
    render(docs());
    const button = await see();
    expect(screen.getAllByRole("status", { name: t("agentProposalLabel") })).toHaveLength(1);
    expect(button.closest("[data-card]")).toBeNull();

    await act(async () => button.click());
    await screen.findByRole("dialog");
    await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
    await act(async () => screen.getByRole("button", { name: t("agentApproveChange") }).click());
    await waitFor(() => expect(ipc.settled).toEqual(["approve"]));
  });

  it.each(states)("tells a text not approved once, with %s", async (...state) => {
    const [, went, open, card] = state;
    ipc.card = card;
    ipc.proposed = false;
    ipc.here = "notAgreed";
    tellWent(went);
    setOpen(open);
    render(docs());
    const button = { name: t("agentsSettingsReview") };
    expect(await screen.findByRole("button", button, { timeout: 3000 })).toBeTruthy();
    expect(screen.getAllByText(t("agentHereNotAgreed"))).toHaveLength(1);
  });

  const telling = (shows?: readonly "proposal"[], granted = ["agents.resolve"]): OpenPlugin => ({
    ...official,
    granted: [...official.granted, ...granted],
    contributes: {
      ...official.contributes,
      cards: [{ id: "file", title: "Files", root: "agents", entry: "card.html", shows }],
    },
  });
  const ofAgents = { ...signed, plugin: "agents", official: true };

  it("is left to a card that says it tells it, and told again once that card fails", async () => {
    ipc.card = ofAgents;
    tellWent([]);
    setOpen([telling(["proposal"])]);
    render(docs());
    await waitFor(() => expect(document.querySelector("[data-card] iframe")).not.toBeNull());
    await act(async () => undefined);
    expect(screen.queryByRole("status", { name: t("agentProposalLabel") })).toBeNull();

    await act(async () => stopped.last?.());
    expect(await see()).toBeTruthy();
  });

  it.each([
    ["says nothing of it", telling()],
    ["says it tells it and may not read it", telling(["proposal"], [])],
  ])("is told over a card that %s", async (_, plugin) => {
    ipc.card = ofAgents;
    tellWent([]);
    setOpen([plugin]);
    render(docs());
    expect(await see()).toBeTruthy();
  });
});

describe("the card of another plugin over an agent's document while Agents is off", () => {
  const proposal = { name: t("agentProposalLabel") };

  it("is drawn over the document and signed, under what Tisty still shows of the proposal", async () => {
    ipc.card = { plugin: "board", card: "file", entry: "card.html", official: false };
    setOpen([board]);
    render(docs());

    expect(await screen.findByText(fill("pluginSheetBy", "Board"))).toBeTruthy();
    await waitFor(() => expect(document.querySelector("[data-card] iframe")).not.toBeNull());
    expect(screen.getByRole("status", proposal)).toBeTruthy();
  });

  it("adds nothing where no plugin gives one", async () => {
    setOpen([board]);
    render(docs());

    expect(await screen.findByRole("status", proposal, { timeout: 3000 })).toBeTruthy();
    await act(async () => undefined);
    expect(document.querySelector("[data-card]")).toBeNull();
    expect(document.querySelector("[data-card-by]")).toBeNull();
  });

  it("is drawn and signed over a document with nothing proposed, with no word of a proposal", async () => {
    ipc.proposed = false;
    ipc.card = { plugin: "board", card: "file", entry: "card.html", official: false };
    setOpen([board]);
    render(docs());

    expect(await screen.findByText(fill("pluginSheetBy", "Board"))).toBeTruthy();
    await waitFor(() => expect(document.querySelector("[data-card] iframe")).not.toBeNull());
    expect(screen.queryByRole("status", proposal)).toBeNull();
    expect(screen.queryByText(t("agentProposalsOff"))).toBeNull();
  });

  it("adds nothing at all with nothing proposed and no card to give", async () => {
    ipc.proposed = false;
    setOpen([board]);
    render(docs());

    await waitFor(() => expect(ipc.asked).toBeGreaterThan(0), { timeout: 3000 });
    await act(async () => undefined);
    expect(screen.queryByRole("status", proposal)).toBeNull();
    expect(screen.queryByText(t("agentProposalsOff"))).toBeNull();
    expect(document.querySelector("[data-card]")).toBeNull();
    expect(document.querySelector("[data-card-by]")).toBeNull();
  });
});
