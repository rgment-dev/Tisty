import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  pluginDocsShown: vi.fn(),
  pluginAgentsWrite: vi.fn(),
  callToken: () => "token",
}));

import { pluginAgentsWrite, pluginCall, pluginDocsShown } from "../api/plugins";
import { fill, t } from "../locales";
import { nextMethods } from "../plugins/door/families";
import { reads } from "../plugins/door/methods";
import { handOf, oneGesture } from "../plugins/kept/gesture";
import { forgetNoes } from "../plugins/kept/noes";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const shown = vi.mocked(pluginDocsShown);
const write = vi.mocked(pluginAgentsWrite);

const METHOD = "docs.setFields";
const ARGS = { items: [{ id: "rule-1", fields: { agent: "codex/rule/AGENTS.md" } }] };
const DONE = { answer: "done", things: [{ doc: "rule-1" }], print: "after", review: null };
const DECLINED = { answer: "declined", things: [], print: null, review: null };
const FIRST = { code: 10, message: "unfit", reason: { code: "agentDocShownFirst", name: null } };

const header = (title: string, over: Record<string, unknown> = {}) => ({
  at: "",
  title,
  does: "changes",
  lines: [
    { side: "tisty", text: "agent: claude/rule/CLAUDE.md" },
    { side: "file", text: "agent: codex/rule/AGENTS.md" },
  ],
  onlyEndings: false,
  endings: false,
  ...over,
});

const looked = (over: Record<string, unknown> = {}) => ({
  kind: "agents",
  ticket: "ticket-1",
  print: "print-1",
  does: "words",
  title: "Voice",
  titles: [],
  to: null,
  loses: [],
  loose: [],
  untouched: [],
  everywhere: true,
  rule: null,
  files: [{ assistant: "Codex", ...header("Voice", { at: "~/.codex/AGENTS.md" }) }],
  docs: [header("Voice")],
  ...over,
});

const plugin = (): OpenPlugin =>
  ({ id: "acme", name: "Acme", granted: ["docs.organize"], hears: [] }) as unknown as OpenPlugin;

const sets = (allowed: () => boolean = () => true, args: unknown = ARGS) =>
  nextMethods(plugin(), handOf(allowed), () => true)[METHOD].run(args);

const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));

async function answer(word: Parameters<typeof t>[0]) {
  const dialog = await screen.findByRole("dialog");
  await settle();
  await userEvent.click(screen.getByRole("button", { name: t(word) }));
  return dialog;
}

beforeEach(() => {
  for (const one of [call, shown, write]) one.mockReset();
  forgetNoes();
});
afterEach(cleanup);

describe("the fields of a document", () => {
  it("are written with no question and no gesture when Tisty needs none", async () => {
    render(<PluginAsking />);
    call.mockResolvedValue(DONE);

    await expect(sets(() => false)).resolves.toStrictEqual(DONE);

    expect(call).toHaveBeenCalledExactlyOnceWith("acme", METHOD, ARGS, "token");
    expect(shown).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keep the turn and the permission of any other write of documents", () => {
    const { run: _, ...mine } = nextMethods(
      plugin(),
      handOf(() => true),
      () => true,
    )[METHOD];
    const { run: __, ...plain } = reads("acme")[METHOD];

    expect(mine).toStrictEqual(plain);
  });

  it("stay as they are when Tisty refuses them for anything else", async () => {
    render(<PluginAsking />);
    call.mockRejectedValue({ ...FIRST, reason: { code: "agentDocNotForPlugins", name: null } });

    await expect(sets()).rejects.toMatchObject({ message: "unfit" });
    expect(shown).not.toHaveBeenCalled();
  });
});

describe("the fields an assistant is told of", () => {
  beforeEach(() => {
    call.mockRejectedValue(FIRST);
  });

  it("are never asked about without the hand of the person", async () => {
    render(<PluginAsking />);

    await expect(sets(() => false)).rejects.toMatchObject({ message: "denied" });
    expect(shown).not.toHaveBeenCalled();
  });

  it("take the gesture before Tisty looks, so one never tells how two would end", async () => {
    render(<PluginAsking />);
    shown.mockRejectedValue({ ...FIRST, reason: null });
    const hand = oneGesture();
    hand.made();
    const run = () => nextMethods(plugin(), hand, () => true)[METHOD].run(ARGS);

    await expect(run()).rejects.toMatchObject({ message: "unfit" });
    await expect(run()).rejects.toMatchObject({ message: "denied" });

    expect(shown).toHaveBeenCalledOnce();
  });

  it("are shown with the files they reach, and written on the yes", async () => {
    render(<PluginAsking />);
    shown.mockResolvedValue(looked());
    write.mockResolvedValue({ id: null, left: [], print: "after" });
    const answered = sets();

    const dialog = await screen.findByRole("dialog", {
      name: fill("pluginAgentsWordsTitle", "Acme", "Voice"),
    });
    expect(dialog.textContent).toContain("agent: claude/rule/CLAUDE.md");
    expect(dialog.textContent).toContain("agent: codex/rule/AGENTS.md");
    expect(dialog.textContent).toContain("~/.codex/AGENTS.md");
    expect(dialog.textContent).toContain(t("pluginAgentsEverywhere"));
    expect(write).not.toHaveBeenCalled();
    await answer("pluginAgentsWordsYes");

    await expect(answered).resolves.toStrictEqual(DONE);
    expect(shown).toHaveBeenCalledExactlyOnceWith("acme", METHOD, ARGS);
    expect(write).toHaveBeenCalledExactlyOnceWith("acme", "ticket-1");
  });

  it("are asked about once for several documents, each under its title", async () => {
    render(<PluginAsking />);
    shown.mockResolvedValue(looked({ title: null, docs: [header("Voice"), header("Tone")] }));
    write.mockResolvedValue({ id: null, left: [] });
    const args = { items: [...ARGS.items, { id: "rule-2", fields: {} }] };
    const answered = sets(() => true, args);

    await screen.findByRole("dialog", { name: fill("pluginAgentsWordsTitleSeveral", "Acme") });
    for (const name of ["Voice", "Tone"]) screen.getByRole("heading", { name });
    await answer("pluginAgentsWordsYes");

    await expect(answered).resolves.toStrictEqual({
      ...DONE,
      things: [{ doc: "rule-1" }, { doc: "rule-2" }],
      print: null,
    });
  });

  it("change nothing on a no, which is not asked again", async () => {
    render(<PluginAsking />);
    shown.mockResolvedValue(looked());
    const answered = sets();
    await answer("pluginWriteNo");

    await expect(answered).resolves.toStrictEqual(DECLINED);
    await expect(sets()).resolves.toStrictEqual(DECLINED);
    expect(write).not.toHaveBeenCalled();
  });

  it("tell a yes that came too late as changed", async () => {
    render(<PluginAsking />);
    shown.mockResolvedValue(looked());
    write.mockRejectedValue({ code: "changed" });
    const ended = expect(sets()).rejects.toMatchObject({ message: "changed" });
    await answer("pluginAgentsWordsYes");
    await screen.findByRole("alert");
    await userEvent.click(screen.getByRole("button", { name: t("close") }));
    await ended;
  });

  it("are done with no question when they already say so", async () => {
    render(<PluginAsking />);
    shown.mockResolvedValue({ kind: "settled" });

    await expect(sets()).resolves.toStrictEqual({ ...DONE, print: null });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("reach no page that cannot ask: it is refused, and told nothing of the files", async () => {
    await expect(reads("acme")[METHOD].run(ARGS)).rejects.toMatchObject({ message: "unfit" });
    expect(shown).not.toHaveBeenCalled();
  });
});

describe("the other calls that touch what an assistant obeys", () => {
  const asks = (method: string, args: unknown, allowed = () => true) =>
    nextMethods(plugin(), handOf(allowed), () => true)[method].run(args);
  const whole = { ...header(""), does: "takes" };

  beforeEach(() => {
    call.mockRejectedValue(FIRST);
    write.mockResolvedValue({ id: null, left: [] });
  });

  it("say where documents go and who reads them there", async () => {
    render(<PluginAsking />);
    const args = { ids: ["rule-1", "rule-2"], folder: "folder-1" };
    shown.mockResolvedValue(
      looked({ does: "goesHere", title: null, titles: ["Voice", ""], to: "Mine", docs: [] }),
    );
    const answered = asks("docs.move", args);

    const dialog = await screen.findByRole("dialog", {
      name: fill("pluginAgentsGoesTitleSeveral", "Acme"),
    });
    for (const said of [
      fill("pluginAgentsGoesTo", "Mine"),
      t("pluginAgentsGoesHere"),
      t("pluginAgentsGoesThese"),
      "Voice",
      t("untitledDoc"),
    ])
      expect(dialog.textContent).toContain(said);
    await answer("pluginAgentsGoesYes");

    await expect(answered).resolves.toStrictEqual({
      answer: "done",
      things: [{ doc: "rule-1" }, { doc: "rule-2" }],
      print: null,
      review: null,
    });
  });

  it.each([
    ["sorts", "pluginAgentsSorts", "pluginAgentsGoesYes"],
    ["words", "pluginAgentsWordsToo", "pluginAgentsWordsYes"],
  ] as const)("says with %s the folder that one goes to", async (does, says, yes) => {
    render(<PluginAsking />);
    shown.mockResolvedValue(looked({ does, goes: [{ title: "Voice", to: "Codex" }] }));
    void asks("docs.setFields", { items: [{ id: "rule-1", folder: "folder-1" }] });

    const dialog = await screen.findByRole("dialog");
    expect(dialog.textContent).toContain(fill("pluginAgentsGoesTo", "Codex"));
    expect(dialog.textContent).toContain(t(says));
    await answer(yes);
  });

  it("names those that go to each folder, and those that go to none", async () => {
    render(<PluginAsking />);
    const goes = [
      { title: "Voice", to: "Codex" },
      { title: "Trip", to: null },
      { title: "", to: "Codex" },
    ];
    shown.mockResolvedValue(looked({ does: "sorts", title: null, goes, docs: [] }));
    void asks("docs.setFields", { items: [{ id: "rule-1" }, { id: "trip-1" }, { id: "rule-2" }] });

    const dialog = await screen.findByRole("dialog", {
      name: fill("pluginAgentsGoesTitleSeveral", "Acme"),
    });
    const into = `${fill("pluginAgentsGoesInto", "Codex")}Voice${t("untitledDoc")}`;
    expect(dialog.textContent).toContain(into);
    expect(dialog.textContent).toContain(`${t("pluginAgentsGoesNone")}Trip`);
    await answer("pluginAgentsGoesYes");
  });

  it.each([
    ["docs.create", { text: "New." }, "founds", ""],
    ["docs.append", { id: "rule-1", text: "More." }, "adds", "rule-1"],
  ] as const)(
    "tell with %s the document that was written, or that they said no",
    async (method, args, does, id) => {
      render(<PluginAsking />);
      shown.mockResolvedValue(looked({ does, rule: whole, docs: [] }));
      write.mockResolvedValue({ id: id === "" ? "rule-9" : null, left: [], print: "after" });
      const no = asks(method, args);
      await answer("pluginWriteNo");
      await expect(no).resolves.toStrictEqual({
        answer: "declined",
        id,
        print: "",
        things: [],
        entry: null,
        review: null,
      });
      expect(write).not.toHaveBeenCalled();

      forgetNoes();
      const yes = asks(method, args);
      await answer(does === "founds" ? "pluginAgentsFoundsYes" : "pluginAgentsAddsYes");
      await expect(yes).resolves.toStrictEqual({
        answer: "done",
        id: id || "rule-9",
        print: "after",
        things: [],
        entry: null,
        review: null,
      });
    },
  );

  const ITEMS = { items: [{ text: "One." }, { text: "Two." }] };
  const news = (title: string, text: string, over: Record<string, unknown> = {}) =>
    header(title, { does: "makes", lines: [{ side: "file", text }], ...over });

  it("tell with docs.create each of several that were made, in their order", async () => {
    render(<PluginAsking />);
    const docs = [news("One", "One."), news("Two", "Two.", { odd: ["name"] })];
    const file = { assistant: "Codex", ...news("Two", "Two.", { at: "~/.codex/two.md" }) };
    shown.mockResolvedValue(looked({ does: "founds", title: null, docs, files: [file] }));
    write.mockResolvedValue({ id: null, left: [], docs: ["rule-8", "rule-9"] });
    const yes = asks("docs.create", ITEMS);
    const dialog = await answer("pluginAgentsFoundsYes");

    expect(dialog.textContent).toContain(fill("pluginAgentsFoundsTitleSeveral", "Acme", "2"));
    for (const word of ["pluginAgentsFoundsSeveral", "pluginAgentsOddName"] as const)
      expect(dialog.textContent).toContain(t(word));
    await expect(yes).resolves.toStrictEqual({
      answer: "done",
      id: "",
      print: "",
      things: [{ doc: "rule-8" }, { doc: "rule-9" }],
      entry: null,
      review: null,
    });
  });

  it("wait until each of several new ones left folded was opened", async () => {
    render(<PluginAsking />);
    const long = Array.from({ length: 1_400 }, (_, n) => ({ side: "file", text: `${n}` }));
    const docs = [news("One", "", { lines: long }), news("Two", "", { lines: long })];
    shown.mockResolvedValue(looked({ does: "foundsHook", title: null, docs, files: [] }));
    const answered = asks("docs.create", ITEMS);
    const dialog = await screen.findByRole("dialog");
    await settle();
    const yes = screen.getByRole<HTMLButtonElement>("button", { name: t("pluginAgentsFoundsYes") });

    expect(dialog.textContent).toContain(t("pluginAgentsFoundsHooks"));
    expect(yes.disabled).toBe(true);
    await userEvent.click(screen.getByRole("button", { name: fill("pluginTogetherShow", "1400") }));
    expect(yes.disabled).toBe(false);
    await answer("pluginWriteNo");
    await expect(answered).resolves.toMatchObject({ answer: "declined", things: [] });
  });

  it("say of a script that it waits for a yes of its own", async () => {
    render(<PluginAsking />);
    shown.mockResolvedValue(looked({ does: "foundsHook", rule: whole, docs: [], files: [] }));
    const answered = asks("docs.create", { text: "x" });
    const dialog = await answer("pluginWriteNo");
    expect(dialog.textContent).toContain(t("pluginAgentsFoundsHook"));
    await expect(answered).resolves.toMatchObject({ answer: "declined" });
  });

  it("say when the change may be the idea of an agent", async () => {
    render(<PluginAsking />);
    for (const talks of [true, false]) {
      forgetNoes();
      shown.mockResolvedValue(looked({ talks }));
      const answered = sets();
      const dialog = await answer("pluginWriteNo");
      expect(dialog.textContent?.includes(t("pluginAgentsTalks"))).toBe(talks);
      await answered;
    }
  });

  it("are refused with no hand of the person", async () => {
    render(<PluginAsking />);
    for (const method of ["docs.move", "docs.create", "docs.append"])
      await expect(asks(method, { ids: [], id: "x" }, () => false)).rejects.toMatchObject({
        message: "denied",
      });
    expect(shown).not.toHaveBeenCalled();
  });
});
