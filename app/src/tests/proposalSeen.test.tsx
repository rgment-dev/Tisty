import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { Filed } from "../core";
import { t } from "../locales";
import { tellAgentsWork } from "../plugins/kept/agentsWork";
import { setOpen } from "../plugins/kept/opened";
import { tellWent } from "../plugins/running/went";
import Docs from "../ui/Docs";
import { SETTLES_MS } from "../ui/settled";
import { change } from "./agentChange";

const ruled = (front = "") =>
  `---\nagent: claude/rule/CLAUDE.md\n${front}---\n# Reglas\n\nSé breve.\n`;

vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDesk: () => ({ papersChanged: () => {} }),
  useDeskActs: () => ({ papersChanged: () => {} }),
}));

const ipc = vi.hoisted(() => ({
  card: null as unknown,
  proposed: true,
  asked: 0,
  settled: [] as string[],
  rule: "",
  sheet: null as unknown,
  settling: undefined as Promise<void> | undefined,
}));

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGINS: true,
}));

vi.mock("../plugins/running/frame", async (original) => ({
  ...(await original<typeof import("../plugins/running/frame")>()),
  mountPlugin: (into: HTMLElement) => {
    const frame = document.createElement("iframe");
    into.append(frame);
    const bridge = { call: () => Promise.resolve(null), stop: () => {}, stopped: false };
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
        case "doc_read":
          return Promise.resolve(ipc.rule);
        case "plugin_sheet":
          return Promise.resolve(ipc.sheet);
        case "plugin_sheet_ways":
          return Promise.resolve([]);
        case "doc_backable":
          return Promise.resolve(false);
        case "capture_known":
          return Promise.resolve({ lists: [], tags: [] });
        case "read":
          return Promise.resolve({ title: "", tags: [], spans: [], offers: [] });
        case "agent_hook_look_wsl":
          return Promise.resolve([]);
        case "agent_change":
          return Promise.resolve(change());
        case "agent_doc":
          if (asked?.do) ipc.settled.push(asked.do);
          if (asked?.do === "approve" || asked?.do === "discard")
            return ipc.settled.length > 1
              ? Promise.reject({ code: "agentProposalChanged" })
              : (ipc.settling ?? Promise.resolve()).then(() => null);
          return Promise.resolve({
            kind: "rule",
            level: "claude",
            named: "Claude",
            name: "CLAUDE.md",
            label: "Reglas",
            code: false,
            folderOff: false,
            here: "applied",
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
  default: ({ above }: { above?: React.ReactNode }) => <div data-testid="sheet">{above}</div>,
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
  ipc.asked = 0;
  ipc.settled = [];
  ipc.rule = ruled();
  ipc.sheet = null;
  ipc.settling = undefined;
  tellWent([]);
  setOpen([]);
});
afterEach(() => {
  failed.mockClear();
  cleanup();
  setOpen(null);
  tellWent([]);
  tellAgentsWork(true);
});

const sheets = (kind: string): OpenPlugin => ({
  id: "board",
  name: "Board",
  contributes: {
    commands: [],
    views: [],
    bars: [],
    blocks: [],
    sheets: [{ kind, entry: "sheet.html" }],
  },
  granted: ["ui.sheets", "ui.sheets-others", "docs.read", "docs.write"],
});

const own = (kind: string) => ({
  plugin: "board",
  kind,
  entry: "sheet.html",
  sheet: {
    doc: "a3f1-0009",
    title: "Reglas",
    pageOfTitle: null,
    today: "2026-12-24",
    writable: true,
  },
});

const failed = vi.fn();
const docs = () => (
  <Docs
    open="a3f1-0009"
    known={known}
    folders={folders as never}
    onKept={vi.fn()}
    onError={failed}
  />
);

const proposal = { name: t("agentProposalLabel") };
const seen = () => screen.findByRole("status", proposal, { timeout: 1500 });

describe("what an assistant proposed", () => {
  const states: [string, readonly ("agents" | "ideas")[]][] = [
    ["Agents running", []],
    ["Agents off", ["agents"]],
  ];
  describe.each(states)("with %s", (_, went) => {
    beforeEach(() => {
      tellWent(went);
      tellAgentsWork(went.length === 0);
    });

    it("is seen over a document like any other", async () => {
      render(docs());
      expect(await seen()).toBeTruthy();
    });

    it("is seen over one kept as notes", async () => {
      ipc.rule = ruled("view: notes\n");
      render(docs());
      expect(await seen()).toBeTruthy();
      expect(screen.queryByText(t("agentProposalsOff")) !== null).toBe(went.length > 0);
    });

    it("is seen over one kept as a sheet of ideas", async () => {
      ipc.rule = ruled("view: notes\nbrainstorm: on\n");
      render(docs());
      expect(await seen()).toBeTruthy();
    });

    it("is seen over one that a plugin draws on a page of its own", async () => {
      ipc.rule = ruled("kind: board/recipe\n");
      ipc.sheet = own("board/recipe");
      setOpen([sheets("board/recipe")]);
      render(docs());
      expect(await seen()).toBeTruthy();
    });
  });

  it("is one press away over a page that a plugin draws, of ideas or of its own", async () => {
    const back = async (name: string) => {
      fireEvent.click(await screen.findByRole("button", { name }));
      expect(await seen()).toBeTruthy();
      cleanup();
    };
    ipc.rule = ruled("kind: board/recipe\n");
    ipc.sheet = own("board/recipe");
    setOpen([sheets("board/recipe")]);
    render(docs());
    await back(t("pluginSheetPlain"));

    ipc.rule = ruled("view: notes\nbrainstorm: on\n");
    ipc.sheet = own("ideas");
    setOpen([sheets("ideas")]);
    render(docs());
    await back(t("pluginSheetPlain"));
  });

  it("is in sight over notes and ideas that no plugin draws, with nothing to press", async () => {
    for (const front of ["view: notes\n", "view: notes\nbrainstorm: on\n"]) {
      ipc.rule = ruled(front);
      render(docs());
      expect(await seen()).toBeTruthy();
      cleanup();
    }
  });
});

describe.each([
  ["Approve", "agentApproveChange", "approve"],
  ["Discard", "agentDiscardChange", "discard"],
] as const)("%s, in the one window that shows the change", (_, word, act_) => {
  const press = async () => act(async () => screen.getByRole("button", { name: t(word) }).click());
  let end = () => {};
  beforeEach(async () => {
    ipc.settling = new Promise<void>((done) => {
      end = done;
    });
    render(docs());
    await seen();
    await act(async () => screen.getByRole("button", { name: t("agentProposalSee") }).click());
    await screen.findByRole("dialog");
  });

  it("takes no press meant for what was there before", async () => {
    await press();
    expect(ipc.settled).toEqual([]);
  });

  it("settles once however many times it is pressed, and closes", async () => {
    await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
    await press();
    await press();
    expect(ipc.settled).toEqual([act_]);
    await act(async () => end());
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(failed.mock.calls).toEqual([]);
    expect(ipc.settled).toEqual([act_]);
  });
});
