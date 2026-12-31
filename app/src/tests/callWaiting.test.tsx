import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";
import type { CallShown } from "../api/reviews";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
vi.mock("../plugins/kept/served", async (real) => ({
  ...(await real<typeof import("../plugins/kept/served")>()),
  DOORS: (await import("../plugins/kept/apiNext")).DOORS,
}));

import { fill, t } from "../locales";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes } from "../plugins/kept/noes";
import { nextMethods } from "../plugins/next";
import PluginAsking from "../ui/PluginAsking";
import ReviewNotice from "../ui/ReviewNotice";
import { SETTLES_MS } from "../ui/settled";

const FIRST = { code: 10, message: "unfit", reason: { code: "agentDocShownFirst", name: null } };
const SETS = { items: [{ id: "rule-1", fields: { agent: "codex/rule/AGENTS.md" } }] };
const WAITING = { answer: "waiting", things: [], print: null, review: "a-1" };

const waits = (over: Partial<CallShown> = {}): CallShown => ({
  review: "a-1",
  plugin: "acme",
  by: "Acme",
  provenance: "loose",
  title: "Voice",
  at: "2026-12-30T10:42:00Z",
  print: "print-of-call",
  question: {
    ticket: "ticket-1",
    print: "print-1",
    kind: "agents",
    does: "words",
    title: "Voice",
    titles: [],
    to: null,
    loses: [],
    loose: [],
    untouched: [],
    everywhere: false,
    rule: null,
    files: [],
  },
  stale: false,
  shut: null,
  ...over,
});

let answers: Record<string, (args: Record<string, unknown>) => unknown>;
const sent = (command: string) =>
  tauri.invoke.mock.calls.filter(([one]) => one === command).map(([, args]) => args);

const plugin = (granted: readonly string[]): OpenPlugin =>
  ({ id: "acme", name: "Acme", granted, hears: [] }) as unknown as OpenPlugin;

const run = (method: string, args: unknown, pressed: boolean, granted = ["reviews.propose"]) =>
  nextMethods(
    plugin(granted),
    handOf(() => pressed),
    () => true,
  )[method].run(args);

const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
const press = async (word: Parameters<typeof t>[0]) => {
  await screen.findByRole("dialog");
  await settle();
  await userEvent.click(screen.getByRole("button", { name: t(word) }));
};

beforeEach(() => {
  forgetNoes();
  answers = {
    plugin_call: ({ method }) => (method === "reviews.open" ? OPENING : Promise.reject(FIRST)),
    plugin_call_left: () => WAITING,
    reviews_told: () => [{ review: "a-1", by: "Acme", title: "Voice" }],
    call_shown: () => waits(),
    call_take: () => ({ id: null, left: [] }),
    plugin_review_made: () => [],
  };
  tauri.invoke.mockReset().mockImplementation(async (command: string, args) => {
    const said = answers[command];
    return said ? said(args) : null;
  });
});
afterEach(cleanup);

const OPENING = { waits: "call", review: "a-1" };

describe("a call made with nobody there", () => {
  it("waits, and the plugin hears no more than its name", async () => {
    await expect(run("docs.setFields", SETS, false)).resolves.toStrictEqual(WAITING);

    expect(sent("plugin_call_left")).toStrictEqual([
      { id: "acme", method: "docs.setFields", args: SETS },
    ]);
    expect(sent("plugin_docs_shown")).toStrictEqual([]);
  });

  it("is told of a new document the same way, with none made yet", async () => {
    const said = await run("docs.create", { text: "x" }, false);

    expect(said).toStrictEqual({
      answer: "waiting",
      id: "",
      print: "",
      things: [],
      entry: null,
      review: "a-1",
    });
  });

  it("is refused to a plugin that may leave nothing waiting", async () => {
    await expect(run("docs.setFields", SETS, false, [])).rejects.toThrow();

    expect(sent("plugin_call_left")).toStrictEqual([]);
  });

  it("is asked right then when the person pressed for it", async () => {
    answers.plugin_docs_shown = () => ({ kind: "settled" });
    await run("docs.setFields", SETS, true);

    expect(sent("plugin_docs_shown")).toHaveLength(1);
    expect(sent("plugin_call_left")).toStrictEqual([]);
  });
});

describe("a call that waits, in its document", () => {
  const see = async (onTaken = vi.fn(async () => undefined)) => {
    render(<ReviewNotice doc="rule-1" onTaken={onTaken} />);
    await userEvent.click(await screen.findByRole("button", { name: t("agentProposalSee") }));
    return onTaken;
  };

  it("asks what the call would ask, and writes with that very ticket", async () => {
    const onTaken = await see();
    await press("pluginAgentsWordsYes");

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    expect(sent("call_take")).toStrictEqual([{ review: "a-1", ticket: "ticket-1" }]);
    expect(onTaken).toHaveBeenCalledOnce();
    expect(sent("review_leave")).toStrictEqual([]);
  });

  it("stays when it is only closed, and goes when it is discarded", async () => {
    await see();
    await press("pluginWriteNo");
    expect(sent("review_leave")).toStrictEqual([]);

    await userEvent.click(screen.getByRole("button", { name: t("agentProposalSee") }));
    await press("agentDiscardChange");
    expect(sent("review_leave")).toStrictEqual([{ review: "a-1", print: "print-of-call" }]);
    expect(sent("call_take")).toStrictEqual([]);
  });

  it("takes no answer that goes against the one being written", async () => {
    let written = (_: unknown) => undefined as undefined;
    answers.call_take = () =>
      new Promise((done) => {
        written = (said) => void done(said);
      });
    await see();
    await press("pluginAgentsWordsYes");

    const discard = screen.getByRole("button", { name: t("agentDiscardChange") });
    expect((discard as HTMLButtonElement).disabled).toBe(true);
    await userEvent.click(discard);
    expect(sent("review_leave")).toStrictEqual([]);
    act(() => written({ id: null, left: [] }));
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("says who answers for whoever asks", async () => {
    await see();

    const dialog = await screen.findByRole("dialog");
    expect(dialog.querySelector("[data-plugin-from]")?.textContent).toBe(
      `acme · ${t("pluginFromLoose")}`,
    );
  });

  it("says that its document changed since", async () => {
    answers.call_shown = () => waits({ stale: true });
    await see();

    expect((await screen.findByRole("dialog")).textContent).toContain(t("reviewCallMoved"));
  });

  it("says why it can only be discarded", async () => {
    answers.call_shown = () => waits({ question: null, shut: { code: "reviewByNobody" } });
    await see();

    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain(fill("reviewChangeTitle", "Acme"));
    expect(screen.getByRole("alert").textContent).toBe(t("reviewByNobody"));
    expect(screen.queryByRole("button", { name: t("pluginAgentsWordsYes") })).toBeNull();
    await press("agentDiscardChange");
    expect(sent("review_leave")).toHaveLength(1);
  });

  it("opens nothing when there is nothing left to do", async () => {
    answers.call_shown = () => null;
    await see();
    await waitFor(() => expect(sent("call_shown")).toHaveLength(1));

    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("tells a yes that came too late, and offers no second one", async () => {
    answers.call_take = () => Promise.reject({ code: "changed" });
    await see();
    await press("pluginAgentsWordsYes");

    await screen.findByRole("alert");
    expect(screen.queryByRole("button", { name: t("pluginAgentsWordsYes") })).toBeNull();
  });
});

describe("a call that waits, opened by its plugin", () => {
  it("names whoever left it, and not whoever opens it", async () => {
    answers.call_shown = () => waits({ plugin: "other", by: "Other", provenance: "listed" });
    render(<PluginAsking />);
    void run("reviews.open", { review: "a-1" }, true);

    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain(fill("pluginAgentsWordsTitle", "Other", "Voice"));
    expect(dialog.querySelector("[data-plugin-from]")?.textContent).toBe(
      `other · ${t("pluginFromListed")}`,
    );
    await press("pluginWriteNo");
  });

  it("is decided by the person, and the plugin hears only that it was opened", async () => {
    render(<PluginAsking />);
    const opened = run("reviews.open", { review: "a-1" }, true);
    await press("agentDiscardChange");

    await expect(opened).resolves.toStrictEqual({ answer: "done", things: [] });
    expect(sent("review_leave")).toHaveLength(1);
  });

  it("is written on their yes", async () => {
    render(<PluginAsking />);
    const opened = run("reviews.open", { review: "a-1" }, true);
    await press("pluginAgentsWordsYes");

    await expect(opened).resolves.toStrictEqual({ answer: "done", things: [] });
    expect(sent("call_take")).toHaveLength(1);
  });
});
