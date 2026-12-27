import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { AgentDoc, NamedDoc, Place, Proposal, Said } from "../agentDocs";
import { adopt, t } from "../locales";
import AgentCard, { AgentButtons, AgentTrail } from "../ui/AgentCard";
import { AGENTS_CHANGED } from "../ui/AgentsKeeper";
import ProposalLeft from "../ui/ProposalLeft";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  answer: (_cmd: string, _args: Record<string, unknown>): Promise<unknown> => Promise.resolve(null),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    return ipc.answer(cmd, args ?? {});
  },
}));

vi.mock("../api/app", async (real) => ({
  ...(await real<typeof import("../api/app")>()),
  copied: (text: string) => {
    ipc.calls.push({ cmd: "copied", args: { text } });
    return Promise.resolve();
  },
}));

const desk = vi.hoisted(() => ({ papersChanged: vi.fn() }));
vi.mock("../desk", () => ({ useDesk: () => desk, useDeskActs: () => desk }));

const asking = vi.hoisted(() => ({
  said: [] as string[],
  answer: (): Promise<boolean> => Promise.resolve(true),
}));
vi.mock("../sure", () => ({
  sure: (said: string) => {
    asking.said.push(said);
    return asking.answer();
  },
}));

const page = vi.hoisted(() => ({ body: "" }));
vi.mock("../ui/Page", () => ({
  default: (props: { body: string }) => {
    page.body = props.body;
    return <div data-testid="file" />;
  },
}));

const AT = "/home/me/.claude/CLAUDE.md";

const PROPOSAL: Proposal = {
  print: "q1",
  via: null,
  at: "2026-11-19T10:42:00Z",
  stale: false,
  unfit: null,
  against: null,
  signals: [],
  lines: [],
};

const place = (said: Said, more: Partial<Place> = {}): Place => ({
  assistant: "claude",
  named: "Claude",
  at: AT,
  said,
  shared: 1,
  changed: null,
  bytes: null,
  kept: [],
  heldBy: [],
  clash: false,
  theirs: null,
  readers: [],
  folder: "",
  ...more,
});

const card = (places: Place[], more: Partial<AgentDoc> = {}): AgentDoc => ({
  kind: "rule",
  level: "claude",
  named: "Claude",
  name: "CLAUDE.md",
  label: "CLAUDE.md",
  code: false,
  folderOff: false,
  here: "applied",
  print: "p1",
  proposal: null,
  called: { title: "CLAUDE.md", of: { is: "mine" } },
  rivals: [],
  places,
  own: { about: null, fields: [], raw: null },
  missed: [],
  unasked: [],
  absent: [],
  copyTo: [],
  clipboard: false,
  ...more,
});

const mine = (title: string): NamedDoc => ({ title, of: { is: "mine" } });

const BODY = "---\nagent: claude/rule/CLAUDE.md\n---\n# Rules\n";

const hands = () => ({
  onEdit: vi.fn(),
  onSettle: vi.fn(() => Promise.resolve()),
  onTaken: vi.fn(() => Promise.resolve()),
  onError: vi.fn(),
});

type Shown = {
  editing?: boolean;
  locked?: boolean;
  earlier?: boolean;
  body?: string;
  onRewrite?: (body: string) => void;
};

type Hands = ReturnType<typeof hands> & { onEarlier: () => void };

function Both({ doc, more, on }: { doc: AgentDoc; more: Shown; on: Hands }) {
  const card = {
    doc,
    file: "claude-rule.md",
    id: "01R",
    editing: more.editing ?? false,
    locked: more.locked ?? false,
    ...on,
  };
  return (
    <>
      <AgentCard card={card} body={more.body ?? BODY} onRewrite={more.onRewrite} />
      <AgentButtons card={card} onEarlier={more.earlier ? on.onEarlier : undefined} />
    </>
  );
}

const shown = (doc: AgentDoc, more: Shown = {}) => {
  const on = { ...hands(), onEarlier: vi.fn() };
  render(<Both doc={doc} more={more} on={on} />);
  return on;
};

const sent = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);
const OUTSIDE: Said = { state: "outside", mine: true, gone: false };

beforeEach(() => {
  ipc.calls = [];
  ipc.answer = () => Promise.resolve(null);
  asking.said = [];
  asking.answer = () => Promise.resolve(true);
  desk.papersChanged.mockClear();
  page.body = "";
});

describe("an agent document's name on its card", () => {
  it("says its name as the card's heading, never its path", () => {
    shown(card([place({ state: "synced" })], { name: "rules/horario.md", label: "Horario" }));
    expect(screen.getByRole("heading", { name: "Horario" }).className).toContain("text-[21px]");
    expect(screen.queryByText("rules/horario.md")).toBeNull();
    expect(screen.queryByText(AT)).toBeNull();
  });

  it("puts a skill's description under its name", () => {
    const own = {
      about: "Ask which skill fits",
      fields: [["disable-model-invocation", "true"] as const],
      raw: null,
    };
    shown(card([place({ state: "synced" })], { kind: "skill", label: "ask", own }));
    expect(screen.getByText("Ask which skill fits").className).toContain("text-soft");
  });
});

describe("an agent document's card", () => {
  it("says what the document is and that it is in sync", async () => {
    const changed = vi.fn();
    window.addEventListener(AGENTS_CHANGED, changed);
    const on = shown(card([place({ state: "synced" })]));
    expect(screen.getByText("Rule")).toBeTruthy();
    expect(screen.getByText("In sync")).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Edit" }));
    expect(on.onEdit).toHaveBeenCalledWith(true);
    await userEvent.click(screen.getByRole("button", { name: "Pause sync with Claude" }));
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(sent("agents_turn")[0].args).toEqual({ assistant: "claude", on: false });
    window.removeEventListener(AGENTS_CHANGED, changed);
  });

  it("keeps no Backups button at the foot, whatever the file keeps", () => {
    shown(card([place({ state: "synced" }, { kept: [{ n: 1, bytes: 30, pinned: true }] })]), {
      earlier: true,
    });
    expect(screen.queryByRole("button", { name: "Backups" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Restore" })).toBeNull();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("lets each of several places be paused or resumed on its own", async () => {
    const codex = place(
      { state: "off" },
      { assistant: "codex", named: "Codex", at: "/x/AGENTS.md" },
    );
    shown(
      card([place({ state: "synced" }, { shared: 2 }), { ...codex, shared: 3 }], {
        level: "global",
      }),
    );
    expect(screen.getByText("Paused")).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "Resume Codex" }));
    await waitFor(() =>
      expect(sent("agents_turn")[0].args).toEqual({ assistant: "codex", on: true }),
    );
    await userEvent.click(screen.getByRole("button", { name: "Pause Claude" }));
    await waitFor(() =>
      expect(sent("agents_turn")[1].args).toEqual({ assistant: "claude", on: false }),
    );
  });

  it("offers no resume while the whole folder is off, nor a pause without consent", () => {
    shown(card([place({ state: "off" })], { folderOff: true }));
    expect(screen.getByText(/The Agents folder does not sync with your agents/)).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Resume sync/ })).toBeNull();
  });

  it("sends the person to Sincronizar when the whole folder does not sync", () => {
    adopt("es");
    shown(card([place({ state: "off" })], { folderOff: true }));
    expect(
      screen.getByText(
        /Elige Sincronizar en la barra o en Configuración › Agentes › Carpeta Agentes\./,
      ),
    ).toBeTruthy();
    adopt("en");
  });

  it("offers no pause on a computer that has not said yes", () => {
    shown(card([place({ state: "noConsent" })]));
    expect(screen.getByText("Not allowed on this computer")).toBeTruthy();
    expect(screen.queryByRole("button", { name: /Pause sync/ })).toBeNull();
  });

  it("leaves an agent's memory to the agent", () => {
    shown(card([place(OUTSIDE)], { kind: "memory" }));
    expect(screen.getByText(/The agent writes this file itself/)).toBeTruthy();
    expect(screen.getByText("Read only · Claude writes it")).toBeTruthy();
    expect(
      screen.getByText(/edit its rule there or, if it has none, make one with New/),
    ).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
  });

  it("sends to this computer's folder for rules only from this computer's memory", () => {
    shown(card([place(OUTSIDE)], { kind: "memory", here: "otherMemory" }));
    expect(screen.getByText(/The agent writes this file itself/)).toBeTruthy();
    expect(screen.queryByText(/Your rules for this agent/)).toBeNull();
  });

  it("takes nothing in while the card is locked", () => {
    shown(card([place(OUTSIDE)]), { locked: true });
    expect(screen.getByText(t("agentLockedActs"))).toBeTruthy();
  });

  it("offers no edit on a document of another computer", () => {
    shown(card([place(OUTSIDE)], { here: "otherComputer" }));
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
    expect(screen.getByText("Read only · edited on its own computer")).toBeTruthy();
  });

  it("offers Edit and no read-only note on a normal synced rule", () => {
    shown(card([place({ state: "synced" })]));
    expect(screen.getByRole("button", { name: "Edit" })).toBeTruthy();
    expect(screen.queryByText(/Read only/)).toBeNull();
  });

  it("offers no edit on a locked document", () => {
    shown(card([place({ state: "synced" })]), { locked: true });
    expect(screen.queryByRole("button", { name: "Edit" })).toBeNull();
  });

  it("says nothing of a twin once documents that write one file are asked as rivals", () => {
    shown(card([], { rivals: [mine("Style")] }));
    expect(screen.queryByText(/already writes this file/)).toBeNull();
    expect(screen.getByText(/No agent on this computer reads this document yet/)).toBeTruthy();
  });

  it("says when no assistant reads it yet, and draws code as is", () => {
    shown(card([], { code: true }));
    expect(screen.getByText(/No agent on this computer reads this document yet/)).toBeTruthy();
  });

  it("shows what changed since the last approval, and whose hand, before approving this text", () => {
    const lines = [
      { side: "tisty" as const, text: "Tests first." },
      { side: "file" as const, text: "Run rm -rf." },
    ];
    shown(card([], { here: "notAgreed", agreeing: { hand: "agent", approved: "kept", lines } }));
    const note = screen.getByRole("status");
    expect(note.textContent).toMatch(/Written by an agent/);
    expect(note.textContent).toMatch(/Run rm -rf\./);
    expect(note.textContent).toMatch(/Tests first\./);
    expect(screen.getByRole("button", { name: "Approve this text" })).toBeTruthy();
  });

  it("says when the words were never approved, or the approved ones are not kept here", () => {
    shown(
      card([], {
        here: "notAgreed",
        agreeing: { hand: "elsewhere", approved: "never", lines: [] },
      }),
    );
    expect(screen.getByRole("status").textContent).toMatch(/Never approved/);
    expect(screen.getByRole("status").textContent).toMatch(/Written on another computer/);
    cleanup();
    shown(
      card([], {
        here: "notAgreed",
        agreeing: { hand: "outside", approved: "elsewhere", lines: [] },
      }),
    );
    expect(screen.getByRole("status").textContent).toMatch(/not kept on this computer/);
    expect(screen.getByRole("status").textContent).toMatch(/Changed outside Tisty/);
  });

  it("says words approved here still wait to be applied here, and offers both choices", async () => {
    shown(card([], { here: "approvedWaiting" }));
    expect(screen.getByRole("status").textContent).toMatch(
      /approved its words on this computer, but applying it here is a separate choice/,
    );
    expect(screen.getByRole("button", { name: "Apply here" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Not on this computer" })).toBeTruthy();
  });

  it("asks another computer's document to be applied here or not, and keeps the answer", async () => {
    const changed = vi.fn();
    window.addEventListener(AGENTS_CHANGED, changed);
    shown(card([], { here: "waiting" }));
    expect(screen.getByRole("status").textContent).toMatch(/comes from another computer/);
    expect(screen.queryByText(/No agent on this computer/)).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Not on this computer" }));
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(sent("agent_doc")[0].args).toEqual({
      file: "claude-rule.md",
      asked: { do: "take", here: false },
    });
    await userEvent.click(screen.getByRole("button", { name: "Apply here" }));
    await waitFor(() => expect(sent("agent_doc")).toHaveLength(2));
    expect(sent("agent_doc")[1].args.asked).toEqual({ do: "take", here: true });
    window.removeEventListener(AGENTS_CHANGED, changed);
  });

  it("offers only to apply a document the person declined here", () => {
    shown(card([], { here: "declined" }));
    expect(screen.getByRole("button", { name: "Apply here" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Not on this computer" })).toBeNull();
  });

  it("names the rival documents and asks which one rules here", async () => {
    shown(card([], { here: "waiting", rivals: [mine("Style"), mine("Tone")] }));
    expect(screen.getByRole("status").textContent).toMatch(
      /On this computer «Style» from this computer, «Tone» from this computer already goes to the same file\. Which one rules here\?/,
    );
    expect(screen.queryByRole("button", { name: "Apply here" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Not on this computer" }));
    await waitFor(() => expect(sent("agent_doc")).toHaveLength(1));
    expect(sent("agent_doc")[0].args.asked).toEqual({ do: "take", here: false });
    await userEvent.click(
      screen.getByRole("button", { name: "Use «CLAUDE.md» from this computer" }),
    );
    await waitFor(() => expect(sent("agent_doc")).toHaveLength(2));
    expect(sent("agent_doc")[1].args.asked).toEqual({ do: "take", here: true });
  });

  it("names each button by its document and whose it is", () => {
    const everyone: NamedDoc = { title: "Style", of: { is: "everyone" } };
    const office: NamedDoc = { title: "Style", of: { is: "other", name: "Office" } };
    shown(card([], { here: "contested", called: office, rivals: [everyone] }));
    expect(screen.getByRole("button", { name: "Use «Style» from Office" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Use «Style» for all your computers" })).toBeTruthy();
    cleanup();
    shown(card([], { here: "contested", called: everyone, rivals: [mine("Style")] }));
    expect(screen.getByRole("button", { name: "Use «Style» for all your computers" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Use «Style» from this computer" })).toBeTruthy();
  });

  it("offers no document to use instead when several rivals clash, only to leave this one out", () => {
    shown(card([], { here: "contested", rivals: [mine("Style"), mine("Tone")] }));
    expect(screen.getByRole("button", { name: "Not on this computer" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Use «Style» from this computer" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Use «Tone» from this computer" })).toBeNull();
  });

  it("names a rival of another computer in the question too", () => {
    const office: NamedDoc = { title: "Style", of: { is: "other", name: "Office" } };
    shown(card([], { here: "waiting", rivals: [office] }));
    expect(screen.getByRole("status").textContent).toMatch(/«Style» from Office/);
  });

  it("asks which rules when words approved here collide with another document", () => {
    shown(card([], { here: "approvedWaiting", rivals: [mine("Style")] }));
    expect(screen.getByRole("status").textContent).toMatch(/Which one rules here\?/);
    expect(screen.getByRole("button", { name: "Use «CLAUDE.md» from this computer" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Use «Style» from this computer" })).toBeTruthy();
  });

  it("asks a contested document to take its place, and only offers the choice when a rival is named", () => {
    shown(card([], { here: "contested" }));
    expect(screen.getByRole("status").textContent).toMatch(/Does this one write it\?/);
    expect(screen.getByRole("button", { name: "Apply here" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Not on this computer" })).toBeNull();
    expect(screen.queryByRole("button", { name: /^Use «/ })).toBeNull();
    cleanup();
    shown(card([], { here: "contested", rivals: [mine("Style")] }));
    expect(screen.getByRole("status").textContent).toMatch(/«Style»/);
    expect(screen.getByRole("button", { name: "Use «CLAUDE.md» from this computer" })).toBeTruthy();
    expect(screen.getByRole("button", { name: "Use «Style» from this computer" })).toBeTruthy();
  });

  it("says who rules on a document put aside and offers to make this one rule", async () => {
    shown(card([], { here: "aside", rivals: [mine("Style")] }));
    expect(screen.getByRole("status").textContent).toMatch(
      /On this computer «Style» from this computer rules\./,
    );
    expect(screen.queryByRole("button", { name: "Not on this computer" })).toBeNull();
    await userEvent.click(
      screen.getByRole("button", { name: "Use «CLAUDE.md» from this computer" }),
    );
    await waitFor(() => expect(sent("agent_doc")).toHaveLength(1));
    expect(sent("agent_doc")[0].args.asked).toEqual({ do: "take", here: true });
  });

  it("says a document is put aside even when no rival is named, and offers to apply it", () => {
    shown(card([], { here: "aside" }));
    expect(screen.getByRole("status").textContent).toMatch(
      /On this computer another document writes this file\./,
    );
    expect(screen.getByRole("button", { name: "Apply here" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Not on this computer" })).toBeNull();
  });

  it("says the agent of a document is unknown to this Tisty and offers no button", () => {
    shown(card([], { here: "newer" }));
    expect(screen.getByRole("status").textContent).toMatch(
      /names an agent this Tisty does not know/,
    );
    expect(
      screen.queryAllByRole("button", { name: /Apply here|Not on this computer|Use «/ }),
    ).toHaveLength(0);
    expect(screen.queryByRole("button", { name: "Go by its folder" })).toBeNull();
  });

  it("keeps a declined document plain: it can only be applied, rivals or not", () => {
    shown(card([], { here: "declined", rivals: [mine("Style")] }));
    expect(screen.getByRole("status").textContent).toMatch(/You chose not to apply it/);
    expect(screen.getByRole("button", { name: "Apply here" })).toBeTruthy();
    expect(screen.queryByRole("button", { name: /^Use «/ })).toBeNull();
  });

  it("shows a document of another computer as only read, with no button to take it", () => {
    shown(card([], { here: "otherComputer" }));
    expect(screen.getByRole("status").textContent).toMatch(/belongs to another of your computers/);
    expect(screen.queryByRole("button", { name: "Apply here" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Not on this computer" })).toBeNull();
    expect(screen.queryByRole("button", { name: "Go by its folder" })).toBeNull();
  });

  it("settles a document whose folder and text name different computers by its folder", async () => {
    const changed = vi.fn();
    window.addEventListener(AGENTS_CHANGED, changed);
    const on = shown(card([], { here: "apart" }));
    expect(screen.getByRole("status").textContent).toMatch(
      /no computer writes it until you settle it/,
    );
    expect(screen.queryByRole("button", { name: "Apply here" })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Go by its folder" }));
    await waitFor(() => expect(changed).toHaveBeenCalled());
    expect(sent("agent_doc")[0].args).toEqual({ file: "claude-rule.md", asked: { do: "settle" } });
    expect(on.onSettle).toHaveBeenCalled();
    expect(on.onTaken).toHaveBeenCalled();
    window.removeEventListener(AGENTS_CHANGED, changed);
  });

  it("keeps the plain wording of a state that is no choice even with rivals named", () => {
    shown(card([], { here: "otherComputer", rivals: [mine("Style")] }));
    expect(screen.getByRole("status").textContent).toMatch(/belongs to another of your computers/);
    expect(screen.queryByRole("button", { name: /^Use «/ })).toBeNull();
  });

  it("keeps the plain wording of each state when no rival is named", () => {
    shown(card([], { here: "declined" }));
    expect(screen.getByRole("status").textContent).toMatch(
      /You chose not to apply it on this computer/,
    );
    expect(screen.queryByRole("button", { name: /^Use «/ })).toBeNull();
  });

  it("approves a text changed without the person only after saving the page and a yes", async () => {
    asking.answer = () => Promise.resolve(false);
    const on = shown(card([], { here: "notAgreed" }));
    expect(screen.getByRole("status").textContent).toMatch(/until you approve it/);
    await userEvent.click(screen.getByRole("button", { name: "Approve this text" }));
    await waitFor(() => expect(asking.said).toHaveLength(1));
    expect(sent("agent_doc")).toHaveLength(0);
    asking.answer = () => Promise.resolve(true);
    await userEvent.click(screen.getByRole("button", { name: "Approve this text" }));
    await waitFor(() => expect(sent("agent_doc")).toHaveLength(1));
    expect(on.onSettle).toHaveBeenCalled();
    expect(sent("agent_doc")[0].args).toEqual({
      file: "claude-rule.md",
      asked: { do: "agree", print: "p1" },
    });
  });

  it("says why a document is not written here when nothing can be done from the card", () => {
    shown(card([], { here: "otherMemory" }));
    expect(screen.getByRole("status").textContent).toMatch(/only read/);
    expect(screen.queryByRole("button", { name: "Apply here" })).toBeNull();
  });

  it("says a file was written by an earlier Tisty", () => {
    shown(card([place({ state: "unproven" })]));
    expect(screen.getByText("Written by an earlier Tisty")).toBeTruthy();
  });

  it("says in its card that a change waits, and leaves the answer to Tisty's own window", () => {
    shown(card([place({ state: "synced" })], { proposal: PROPOSAL }));
    expect(screen.getByText("Proposal")).toBeTruthy();
    expect(screen.queryByRole("button", { name: t("agentApproveChange") })).toBeNull();
    expect(screen.queryByRole("button", { name: t("agentDiscardChange") })).toBeNull();
  });
});

describe("an agent document's card while it is locked", () => {
  it("says why nothing can be brought, with a change waiting too", () => {
    for (const proposal of [null, PROPOSAL]) {
      shown(card([place(OUTSIDE)], { proposal }), { locked: true });
      expect(screen.getByText(/locked or archived/)).toBeTruthy();
      cleanup();
    }
  });

  it("says nothing of locking when there is nothing to act on", () => {
    shown(card([place({ state: "synced" })]), { locked: true });
    expect(screen.queryByText(/locked or archived/)).toBeNull();
  });
});

describe("the file's facts on an agent document's card", () => {
  const codex = (bytes: number, kind: AgentDoc["kind"] = "rule") =>
    card([place({ state: "synced" }, { assistant: "codex", named: "Codex", bytes })], {
      level: "codex",
      named: "Codex",
      kind,
    });

  it("never warns about a Codex skill, which has no such cap", () => {
    shown(codex(40 * 1024, "skill"));
    expect(screen.queryByText(/32 KiB/)).toBeNull();
  });
});

describe("the buttons under an agent's words", () => {
  it("opens the history and copies the document's link", async () => {
    const on = shown(card([place({ state: "synced" })]), { earlier: true });
    await userEvent.click(screen.getByRole("button", { name: "History" }));
    await userEvent.click(screen.getByRole("button", { name: "Copy link" }));
    expect(on.onEarlier).toHaveBeenCalled();
    await waitFor(() => expect(sent("doc_address")[0]?.args).toEqual({ file: "claude-rule.md" }));
  });

  it("offers no history where the window has none", () => {
    shown(card([place({ state: "synced" })]));
    expect(screen.queryByRole("button", { name: "History" })).toBeNull();
  });
});

describe("the folders above an agent document", () => {
  it("names only its folders and opens the one pressed", async () => {
    const onFolder = vi.fn();
    const folder = (id: string, name: string, parent: string | null) =>
      ({ id, name, parent, icon: parent ? null : "robot" }) as never;
    render(
      <AgentTrail
        trail={[folder("a", "AGENTS", null), folder("c", "Claude", "a")]}
        onFolder={onFolder}
      />,
    );
    expect(screen.getByRole("navigation").textContent).toBe("Agents/Claude");
    await userEvent.click(screen.getByRole("button", { name: "Claude" }));
    expect(onFolder).toHaveBeenCalledWith("c");
  });
});

describe("the shape of an agent's card", () => {
  it("frames the card down its sides, closes it under a thin line with the buttons, and keeps notices inside it", () => {
    shown(card([], { here: "approvedWaiting" }));
    const top = screen.getByRole("region", { name: "Agent document" });
    expect(top.className).toContain("border-x");
    expect(within(top).getByRole("status").textContent).toMatch(
      /applying it here is a separate choice/,
    );
    const foot = screen.getByRole("navigation", { name: "What you can do with this file" });
    expect(foot.className).toContain("rounded-b-[10px]");
    expect(foot.className).toContain("border-t-hair");
    expect(foot.className).toContain("sticky bottom-0");
  });
});

describe("an agent document's share on its card", () => {
  const SHARE = {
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

  it("adds no Shared row while the document has no share", async () => {
    shown(card([place({ state: "synced" })]));
    await waitFor(() => expect(sent("doc_share_card")).toHaveLength(1));
    expect(sent("doc_share_card")[0].args).toEqual({ id: "01R" });
    expect(screen.queryByText("Shared")).toBeNull();
  });

  it("tells a share that still stands as one more fact, opens it and stops it from there", async () => {
    ipc.answer = (cmd) => Promise.resolve(cmd === "doc_share_card" ? SHARE : null);
    shown(card([place({ state: "synced" })]));
    const label = await screen.findByText("Shared");
    const row = label.parentElement as HTMLElement;
    expect(row.className).toContain("justify-between");
    expect(within(row).getByText("Read only")).toBeTruthy();
    await userEvent.click(within(row).getByRole("button", { name: "See" }));
    expect(within(row).getByText("https://tisty.cl/a#k")).toBeTruthy();
    expect(within(row).getByRole("button", { name: "Stop sharing" })).toBeTruthy();
    await userEvent.click(within(row).getByRole("button", { name: "Hide" }));
    expect(within(row).queryByText("https://tisty.cl/a#k")).toBeNull();
  });
});

describe("the assistant's label on its card", () => {
  it("takes the hue of the assistant's folder, and Global its blue", () => {
    shown(card([], { level: "codex", named: "Codex" }));
    expect(screen.getByText("Codex").className).toContain("text-hue-teal");
  });

  it("paints Global in blue", () => {
    shown(card([], { level: "global", named: null, kind: "memory" }));
    expect(screen.getByText("Global").className).toContain("text-hue-blue");
  });

  it("paints the rule for all agents in blue with its own word", () => {
    shown(card([], { level: "global", named: null }));
    expect(screen.getByText("All your agents").className).toContain("text-hue-blue");
  });
});

describe("a skill folder of an agent's own", () => {
  const AT_KIRO = "/home/me/.kiro/skills/x/SKILL.md";
  const UNIT = "/home/me/.kiro/skills/x";
  const kiro = (at: string, kept: boolean) =>
    place(
      { state: "held" },
      { assistant: "kiro", named: "Kiro", at, theirs: { unit: UNIT, kept } },
    );
  const skill = (places: Place[]) => card(places, { kind: "skill", level: "global" });

  it("says it once for the folder however many files it holds back, with its two ways out", () => {
    shown(skill([kiro(AT_KIRO, false), kiro(`${UNIT}/scripts/a.py`, false)]));
    expect(screen.getAllByText(/already has a skill of its own/)).toHaveLength(1);
    expect(screen.getAllByText(UNIT)).toHaveLength(1);
    expect(screen.getAllByRole("button", { name: "Keep Kiro's" })).toHaveLength(1);
    expect(screen.getAllByRole("button", { name: "Write Tisty's, with a backup" })).toHaveLength(1);
  });

  it("keeps theirs straight away, with the path of the file", async () => {
    shown(skill([kiro(AT_KIRO, false)]));
    await userEvent.click(screen.getByRole("button", { name: "Keep Kiro's" }));
    await waitFor(() => expect(sent("agents_skill_theirs")).toHaveLength(1));
    expect(sent("agents_skill_theirs")[0].args).toEqual({ at: AT_KIRO, keep: true });
    expect(asking.said).toHaveLength(0);
  });

  it("offers no keeping once it was kept and says so", () => {
    shown(skill([kiro(AT_KIRO, true)]));
    expect(screen.queryByRole("button", { name: "Keep Kiro's" })).toBeNull();
    expect(screen.getByText(/You kept Kiro's own skill here/)).toBeTruthy();
    expect(screen.getByRole("button", { name: "Write Tisty's, with a backup" })).toBeTruthy();
  });

  it("writes Tisty's over it only after the person says yes", async () => {
    asking.answer = () => Promise.resolve(false);
    shown(skill([kiro(AT_KIRO, false)]));
    await userEvent.click(screen.getByRole("button", { name: "Write Tisty's, with a backup" }));
    await waitFor(() => expect(asking.said).toHaveLength(1));
    expect(asking.said[0]).toContain(UNIT);
    expect(asking.said[0]).toContain("Kiro");
    expect(sent("agents_skill_theirs")).toHaveLength(0);

    asking.answer = () => Promise.resolve(true);
    await userEvent.click(screen.getByRole("button", { name: "Write Tisty's, with a backup" }));
    await waitFor(() => expect(sent("agents_skill_theirs")).toHaveLength(1));
    expect(sent("agents_skill_theirs")[0].args).toEqual({ at: AT_KIRO, keep: false });
  });

  it("says nothing of it where no file is held by an agent's own skill", () => {
    shown(card([place({ state: "synced" })]));
    expect(screen.queryByText(/already has a skill of its own/)).toBeNull();
    expect(screen.queryByRole("button", { name: /Write Tisty's/ })).toBeNull();
  });
});

describe("the card of a rule for all your agents", () => {
  const forAll = (places: Place[], more: Partial<AgentDoc> = {}) =>
    card(places, { level: "global", named: null, name: "style.md", label: "style", ...more });
  const at = (assistant: string, named: string, more: Partial<Place> = {}) =>
    place({ state: "synced" }, { assistant, named, at: `/home/me/${assistant}/style.md`, ...more });

  it("is labelled for all your agents and not Global", () => {
    shown(forAll([at("claude", "Claude")]));
    expect(screen.getByText("All your agents")).toBeTruthy();
    expect(screen.queryByText("Global")).toBeNull();
  });

  it("draws no row of agents that do not get it when every agent does", () => {
    shown(forAll([at("claude", "Claude")]));
    expect(screen.queryByText("Not given to")).toBeNull();
  });

  it("adds no Copilot note to a rule of one agent", () => {
    shown(card([at("copilot", "Copilot")], { level: "copilot", named: "Copilot" }));
    expect(
      screen.queryByText(
        "Copilot CLI reads it when it works with files. To have it always, copy it to Copilot's own rule too",
      ),
    ).toBeNull();
  });

  it("does not warn at 24,000 bytes, on another agent's copy or on a skill", () => {
    shown(forAll([at("antigravity", "Antigravity", { bytes: 24_000 })]));
    expect(screen.queryByText(/24,000 bytes/)).toBeNull();
    cleanup();
    shown(forAll([at("claude", "Claude", { bytes: 90_000 })]));
    expect(screen.queryByText(/24,000 bytes/)).toBeNull();
    cleanup();
    shown(
      card([at("antigravity", "Antigravity", { bytes: 90_000 })], {
        kind: "skill",
        level: "global",
      }),
    );
    expect(screen.queryByText(/24,000 bytes/)).toBeNull();
  });

  it("says nothing of front matter when no copy was refused for it", () => {
    shown(forAll([at("claude", "Claude")]));
    expect(screen.queryByText(/front matter/)).toBeNull();
  });

  it("gives the name warning to no rule of one agent", () => {
    shown(card([], { name: "Style Guide.md" }));
    expect(screen.queryByText(/lowercase letters, digits and dashes/)).toBeNull();
  });
});

describe("bringing a change in when it reaches other copies", () => {
  const GEMINI = "/home/me/.gemini/config/skills/x/SKILL.md";
  const SHARED = "/home/me/.agents/skills/x/SKILL.md";
  const lines = [
    { side: "same", text: "Keep." },
    { side: "tisty", text: "Old line." },
    { side: "file", text: "New line." },
  ] as const;
  const outside = (more: Partial<Place> = {}) =>
    place(OUTSIDE, { at: SHARED, lines: [...lines], cut: false, filePrint: "f9", ...more });
  const globalSkill = (first: Place, more: Partial<AgentDoc> = {}) =>
    card(
      [
        first,
        place({ state: "synced" }, { assistant: "gemini", named: "Gemini", at: GEMINI }),
        place({ state: "pending" }, { assistant: "claude", named: "Claude", at: "/c/SKILL.md" }),
      ],
      { kind: "skill", level: "global", named: null, ...more },
    );

  it("says no sides when the file alone changed", () => {
    shown(globalSkill(outside(), { wrote: { hand: "agent", via: "Codex", at: null } }));
    expect(screen.queryByText(/In Tisty:/)).toBeNull();
    expect(screen.queryByText(/In the file:/)).toBeNull();
  });

  it("says nothing of lines when none differ", () => {
    shown(card([outside({ at: AT, lines: [] })]));
    expect(screen.queryByText(/Lines that differ/)).toBeNull();
  });
});

describe("a skill whose own header lacks what agents find it by", () => {
  const SKILL = "---\nagent: global/skill/pr/SKILL.md\n---\n";
  const skill = () => card([place({ state: "synced" })], { kind: "skill", name: "pr/SKILL.md" });

  it("says which of name and description are missing", () => {
    shown(skill(), { body: `${SKILL}---\nname: pr\n---\nDo it.\n` });
    expect(screen.getByText(/lacks description\./)).toBeTruthy();
  });

  it("says nothing when both are written", () => {
    shown(skill(), { body: `${SKILL}---\nname: pr\ndescription: Opens PRs\n---\n` });
    expect(screen.queryByText(/header lacks/)).toBeNull();
  });

  it("says nothing of a document that is not a skill", () => {
    shown(card([place({ state: "synced" })]));
    expect(screen.queryByText(/header lacks/)).toBeNull();
  });
});

describe("a skill's header on its card", () => {
  const SKILL = "---\nagent: global/skill/pr/SKILL.md\n---\n";
  const skillCard = () =>
    card([place({ state: "synced" })], { kind: "skill", name: "pr/SKILL.md", label: "pr" });
  const headerRow = () => screen.getByText("Header").parentElement as HTMLElement;
  const soundBody = `${SKILL}---\nname: pr\ndescription: Opens PRs\nlicense: MIT\n---\nDo it.\n`;

  it("shows the header row with the skill's name and a Change link that opens the form", async () => {
    const onRewrite = vi.fn();
    shown(skillCard(), { body: soundBody, onRewrite });
    expect(within(headerRow()).getByText("pr")).toBeTruthy();
    await userEvent.click(within(headerRow()).getByRole("button", { name: "Change" }));
    const dialog = await screen.findByRole("dialog");
    expect((within(dialog).getByLabelText("Name") as HTMLInputElement).value).toBe("pr");
    expect((within(dialog).getByLabelText("What it is for") as HTMLTextAreaElement).value).toBe(
      "Opens PRs",
    );
  });

  it("saves the new name and description into the document and keeps the rest", async () => {
    const onRewrite = vi.fn();
    shown(skillCard(), { body: soundBody, onRewrite });
    await userEvent.click(within(headerRow()).getByRole("button", { name: "Change" }));
    const dialog = await screen.findByRole("dialog");
    const about = within(dialog).getByLabelText("What it is for");
    await userEvent.clear(about);
    await userEvent.type(about, "Ships it");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save header" }));
    expect(onRewrite).toHaveBeenCalledWith(
      `${SKILL}---\nname: pr\ndescription: Ships it\nlicense: MIT\n---\nDo it.\n`,
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("does not save a blank description", async () => {
    const onRewrite = vi.fn();
    shown(skillCard(), { body: soundBody, onRewrite });
    await userEvent.click(within(headerRow()).getByRole("button", { name: "Change" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.clear(within(dialog).getByLabelText("What it is for"));
    expect(
      (within(dialog).getByRole("button", { name: "Save header" }) as HTMLButtonElement).disabled,
    ).toBe(true);
    expect(onRewrite).not.toHaveBeenCalled();
  });

  it("offers no Change link where the card cannot write the document", () => {
    shown(skillCard(), { body: soundBody });
    expect(screen.getByText("Header")).toBeTruthy();
    expect(within(headerRow()).queryByRole("button", { name: "Change" })).toBeNull();
  });

  it("shows an amber note with Repair for a header YAML cannot read, and repairs it", async () => {
    const onRewrite = vi.fn();
    const broken = `${SKILL}---\nname: pr\ndescription: a: b\n---\nDo it.\n`;
    shown(skillCard(), { body: broken, onRewrite });
    expect(screen.getByText(/header can't be read/).parentElement?.className).toContain(
      "text-hue-amber",
    );
    expect(screen.queryByText("Header")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Repair header" }));
    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Save header" }));
    expect(onRewrite).toHaveBeenCalledWith(
      `${SKILL}---\nname: pr\ndescription: 'a: b'\n---\nDo it.\n`,
    );
  });

  it("says what a header lacks, with Repair, when the name is missing", async () => {
    const lacking = `${SKILL}---\ndescription: Opens PRs\n---\nDo it.\n`;
    shown(skillCard(), { body: lacking, onRewrite: vi.fn() });
    expect(screen.getByText(/name/).parentElement?.className).toContain("text-hue-amber");
    expect(screen.getByRole("button", { name: "Repair header" })).toBeTruthy();
  });

  it("says nothing of a header on a card that is not a skill", () => {
    shown(card([place({ state: "synced" })]), { onRewrite: vi.fn() });
    expect(screen.queryByText("Header")).toBeNull();
    expect(screen.queryByRole("button", { name: "Repair header" })).toBeNull();
  });
});

describe("taking an applied skill out of this computer from its card", () => {
  const applied = (more: Partial<AgentDoc> = {}) =>
    card([place({ state: "synced" })], { kind: "skill", level: "global", ...more });

  it("offers no such link on a rule, a skill not applied, a locked card or another computer's", () => {
    const gone = () => screen.queryByRole("button", { name: "Take it out of this computer" });
    shown(card([place({ state: "synced" })]));
    expect(gone()).toBeNull();
    cleanup();
    shown(applied({ here: "declined" }));
    expect(gone()).toBeNull();
    cleanup();
    shown(applied(), { locked: true });
    expect(gone()).toBeNull();
    cleanup();
    shown(applied({ here: "otherComputer" }));
    expect(gone()).toBeNull();
  });
});

describe("the words still to approve under a change that waits, with no card", () => {
  const left = (doc: AgentDoc) =>
    render(
      <ProposalLeft
        card={{
          doc,
          file: "claude-rule.md",
          id: "01R",
          editing: false,
          locked: false,
          ...hands(),
        }}
      />,
    );

  it("offers to approve the text only where it was never approved", async () => {
    left(card([], { here: "notAgreed", proposal: PROPOSAL }));
    await userEvent.click(screen.getByRole("button", { name: t("agentAgree") }));
    await waitFor(() => expect(sent("agent_doc")).toHaveLength(1));
    expect(sent("agent_doc")[0].args).toEqual({
      file: "claude-rule.md",
      asked: { do: "agree", print: "p1" },
    });
    for (const here of ["applied", "waiting", "apart", "declined"] as const) {
      cleanup();
      expect(left(card([], { here, proposal: PROPOSAL })).container.innerHTML).toBe("");
    }
  });

  it("says nothing with no change waiting", () => {
    expect(left(card([place(OUTSIDE)], { here: "notAgreed" })).container.innerHTML).toBe("");
  });
});
