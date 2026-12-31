import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
const desk = vi.hoisted(() => ({ papersChanged: vi.fn() }));
vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDesk: () => desk,
  useDeskActs: () => desk,
  useDeskActsIfAny: () => desk,
}));
vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../plugins/kept/served", async (real) => ({
  ...(await real<typeof import("../plugins/kept/served")>()),
  DOORS: (await import("../plugins/kept/apiNext")).DOORS,
}));

import { pluginCall } from "../api/plugins";
import { t } from "../locales";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW, pressedAnew } from "../plugins/kept/noes";
import { nextMethods } from "../plugins/next";
import { REVIEWS_CHANGED } from "../reviewSettling";
import PluginAsking from "../ui/PluginAsking";
import { mild, strong } from "../ui/Rows";
import { SETTLES_MS } from "../ui/settled";
import { change } from "./agentChange";
import { shownClash, shownYes } from "./clashShown";
import { leaves, shownReview } from "./reviewShown";

const call = vi.mocked(pluginCall);
const DONE = { answer: "done", things: [] };
const DECLINED = { answer: "declined", things: [] };

type Word = Parameters<typeof t>[0];

const answers: Record<string, unknown> = {};
const sent = (command: string) => tauri.invoke.mock.calls.filter(([one]) => one === command);

const plugin = (over: Partial<OpenPlugin> = {}): OpenPlugin =>
  ({
    id: "acme",
    name: "Acme",
    granted: ["reviews.read", "reviews.propose"],
    hears: [],
    ...over,
  }) as unknown as OpenPlugin;

const methods = (who = plugin(), allowed: () => boolean = () => true) =>
  nextMethods(who, handOf(allowed), () => true);

const open = (args: object = { review: "p-1" }, who?: OpenPlugin) =>
  methods(who)["reviews.open"].run(args, undefined);

const button = (word: Word) => screen.getByRole("button", { name: t(word) }) as HTMLButtonElement;

const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));

async function press(word: Word) {
  await screen.findByRole("dialog");
  await settle();
  await userEvent.click(button(word));
}

const proposed = () => call.mockResolvedValue({ waits: "proposed", review: "p-1" });

const drafted = {
  id: "d1",
  print: "q1",
  by: "agent",
  at: "2026-11-19T10:42:00Z",
  kind: "rule",
  name: "style",
  whom: "here",
  assistant: null,
  computer: "here",
  files: [{ path: "style", text: "# Style\n" }],
  hook: null,
};

const torn = shownReview({
  stands: "torn",
  leaves: null,
  torn: [{ was: "old", mine: "mine words", theirs: "their words" }],
});

beforeEach(() => {
  call.mockReset();
  forgetNoes();
  desk.papersChanged.mockClear();
  for (const one of Object.keys(answers)) delete answers[one];
  answers.review_shown = shownReview();
  answers.plugin_review_made = [];
  tauri.invoke.mockReset().mockImplementation((command: string) => {
    const said = answers[command];
    return said instanceof Error ? Promise.reject(said) : Promise.resolve(said ?? null);
  });
});
afterEach(cleanup);

describe("a plugin opens what waits", () => {
  it("is refused without a press and asks Tisty nothing", async () => {
    render(<PluginAsking />);

    await expect(
      methods(plugin(), () => false)["reviews.open"].run({ review: "p-1" }, undefined),
    ).rejects.toMatchObject({ message: "denied" });

    expect(call).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each(["reviewTake", "agentDiscardChange", "close"] as const)(
    "answers done and the same after %s, telling nothing of the choice",
    async (word) => {
      render(<PluginAsking />);
      proposed();
      const answered = open();

      await press(word);

      await expect(answered).resolves.toStrictEqual(DONE);
      expect(call).toHaveBeenCalledExactlyOnceWith(
        "acme",
        "reviews.open",
        { review: "p-1" },
        "token",
      );
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(sent("review_take").length).toBe(word === "reviewTake" ? 1 : 0);
      expect(sent("review_leave").length).toBe(word === "agentDiscardChange" ? 1 : 0);
      expect(desk.papersChanged).toHaveBeenCalledTimes(word === "reviewTake" ? 1 : 0);
    },
  );

  it.each(["clashKeepDoc", "clashKeepFile", "close"] as const)(
    "opens what a mirror of its own waits for, and after %s tells nothing of the choice",
    async (word) => {
      render(<PluginAsking />);
      call.mockResolvedValue({ waits: "clash", review: "o-1" });
      answers.clash_shown = shownClash();
      const answered = open({ review: "o-1" }, plugin({ granted: ["mirror.in"] } as never));

      await press(word);

      await expect(answered).resolves.toStrictEqual(DONE);
      const kept = sent("clash_settle").map(([, args]) => args.keep);
      const keeps = { clashKeepDoc: ["doc"], clashKeepFile: ["file"], close: [] };
      expect(kept).toStrictEqual(keeps[word]);
    },
  );

  it.each(["yesLet", "close"] as const)(
    "opens what waits for a yes, and after %s tells nothing of the answer",
    async (word) => {
      render(<PluginAsking />);
      call.mockResolvedValue({ waits: "clash", review: "o-1" });
      answers.clash_shown = shownYes();
      const answered = open({ review: "o-1" }, plugin({ granted: ["mirror.out"] } as never));

      await press(word);

      await expect(answered).resolves.toStrictEqual(DONE);
      const yes = ["waiting_let", { review: "o-1", print: "print-of-it-all" }];
      expect(sent("waiting_let")).toStrictEqual(word === "yesLet" ? [yes] : []);
      expect(sent("clash_settle")).toStrictEqual([]);
    },
  );

  it("keeps a refused yes open with its reason", async () => {
    render(<PluginAsking />);
    proposed();
    answers.review_take = Object.assign(new Error("no"), { code: "reviewChanged" });
    const answered = open();

    await press("reviewTake");

    expect((await screen.findByRole("alert")).textContent).toBe(t("reviewChanged"));
    expect(screen.queryByRole("dialog")).not.toBeNull();
    await userEvent.click(button("close"));
    await expect(answered).resolves.toStrictEqual(DONE);
  });

  it("hands no registration with a change of an agent", async () => {
    render(<PluginAsking />);
    call.mockResolvedValue({ waits: "change", file: "a3f1-0009", print: "q1" });
    answers.agent_change = change({
      against: "registered",
      registers: {
        does: "registers",
        name: "guard.sh",
        script: null,
        event: "before-tool",
        tools: "shell",
        seconds: 10,
        agents: ["claude-code"],
        source: null,
        distro: null,
        came: null,
        needs: null,
        warns: [],
        everywhere: false,
        door: true,
        files: [],
        idle: [],
      },
    });
    const answered = open();

    await screen.findByRole("dialog");

    expect(screen.queryByRole("button", { name: t("agentApproveRegister") })).toBeNull();
    await press("close");
    await expect(answered).resolves.toStrictEqual(DONE);
  });

  it.each([
    ["a change that moved", { waits: "change", file: "f", print: "q0" }, "agent_change", change()],
    ["a change that is gone", { waits: "change", file: "f", print: "q1" }, "agent_change", null],
    ["a draft that moved", { waits: "draft", id: "d1", print: "q0" }, "agents_drafts", [drafted]],
    ["a draft that is gone", { waits: "draft", id: "d2", print: "q1" }, "agents_drafts", [drafted]],
  ])("says changed for %s", async (_, opening, command, found) => {
    render(<PluginAsking />);
    call.mockResolvedValue(opening);
    answers[command] = found;

    await expect(open()).rejects.toMatchObject({ message: "changed" });

    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each([
    ["take", "reviewTake", "agentDiscardChange"],
    ["leave", "agentDiscardChange", "reviewTake"],
    ["merge", "reviewTake", "agentDiscardChange"],
  ] as const)("marks the button for %s", async (suggest, marked, other) => {
    render(<PluginAsking />);
    proposed();
    const answered = open({ review: "p-1", suggest });

    await screen.findByRole("dialog");

    expect(button(marked).className).toBe(strong);
    expect(button(other).className).toBe(mild);
    await press("close");
    await answered;
  });

  it.each([
    ["take", "theirs", "reviewTheirs"],
    ["leave", "mine", "reviewMine"],
    ["merge", "both", "reviewBoth"],
  ] as const)("begins with the picks of %s", async (suggest, pick, word) => {
    render(<PluginAsking />);
    proposed();
    answers.review_shown = { ...torn, leaves: leaves() };
    const answered = open({ review: "p-1", suggest });

    await screen.findByRole("dialog");

    expect((screen.getByRole("radio", { name: t(word) }) as HTMLInputElement).checked).toBe(true);
    expect(tauri.invoke).toHaveBeenCalledWith("review_shown", {
      review: "p-1",
      picks: [pick],
      bared: false,
    });
    await press("close");
    await answered;
  });

  it("stops asking after noes in a row, until the person presses a button Tisty draws", async () => {
    render(<PluginAsking />);
    proposed();
    for (let n = 0; n < NOES_IN_A_ROW; n++) {
      const answered = open();
      await press("close");
      await expect(answered).resolves.toStrictEqual(DONE);
    }
    call.mockClear();

    await expect(open()).resolves.toStrictEqual(DECLINED);

    expect(call).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
    pressedAnew(plugin().id);
    const again = open();
    await press("close");
    await expect(again).resolves.toStrictEqual(DONE);
  }, 20_000);
});

describe("the document made in the window", () => {
  it("is told once it is closed, and what keeps it from being told is not", async () => {
    const made = [{ doc: "7q1f8k2a-0044" }];
    render(<PluginAsking />);
    proposed();
    answers.review_shown = shownReview({ new: true, leaves: leaves() });
    answers.plugin_review_made = made;
    const told = open();
    await press("close");
    await expect(told).resolves.toStrictEqual({ answer: "done", things: made });
    expect(sent("plugin_review_made")).toEqual([
      ["plugin_review_made", { id: "acme", review: "p-1", doc: null }],
    ]);

    answers.plugin_review_made = new Error("gone");
    const quiet = open();
    await press("close");
    await expect(quiet).resolves.toStrictEqual(DONE);
  }, 20_000);

  it("is the one the yes to the draft of an agent made", async () => {
    const made = [{ doc: "style.md" }];
    render(<PluginAsking />);
    call.mockResolvedValue({ waits: "draft", id: "d1", print: "q1" });
    const whom = { here: true, assistant: null, suggested: true, files: [], lands: [] };
    answers.agents_drafts = [{ ...drafted, fits: true, whoms: [{ ...whom, blocked: null }] }];
    answers.agent_draft_approve = { id: "style.md", title: "style" };
    answers.plugin_review_made = made;

    const told = open({ review: "d-d1" });
    await press("agentDraftApprove");

    await expect(told).resolves.toStrictEqual({ answer: "done", things: made });
    expect(sent("plugin_review_made")).toEqual([
      ["plugin_review_made", { id: "acme", review: "d-d1", doc: "style.md" }],
    ]);
  }, 20_000);
});

describe("what a plugin proposes or takes back", () => {
  it.each(["reviews.propose", "reviews.drop"])("%s tells the notices", async (name) => {
    const heard = vi.fn();
    window.addEventListener(REVIEWS_CHANGED, heard);
    call.mockResolvedValue({ answer: "done" });

    await methods()[name].run({}, undefined);

    expect(heard).toHaveBeenCalledOnce();
    window.removeEventListener(REVIEWS_CHANGED, heard);
  });
});
