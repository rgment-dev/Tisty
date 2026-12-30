import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

const { core, pick } = vi.hoisted(() => ({ core: vi.fn(), pick: vi.fn() }));
vi.mock("@tauri-apps/api/core", async (real) => ({
  ...(await real<typeof import("@tauri-apps/api/core")>()),
  invoke: core,
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: pick }));

import type { TalkChoice, TalkLooked } from "../api/talkOpening";
import { fill, t } from "../locales";
import { handOf } from "../plugins/gesture";
import { talks } from "../plugins/next/talks";
import type { TalkOpened } from "../plugins/next/types";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/noes";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const plugin = { id: "acme", name: "Acme", granted: ["talks.open"], hears: [] };
const agent = (name: string, over: Partial<TalkChoice> = {}): TalkChoice => ({
  agent: name,
  name: `The ${name}`,
  program: `/opt/${name}`,
  args: ["--quiet"],
  works: "apart",
  asks: true,
  ...over,
});
const looked = (over: Partial<TalkLooked> = {}): TalkLooked => ({
  ticket: "ticket",
  agents: [agent("one")],
  about: null,
  again: false,
  ...over,
});
const done: TalkOpened = { answer: "done", talk: "talk" };

let user: ReturnType<typeof userEvent.setup>;
let shown: TalkLooked;
let opens: () => Promise<TalkOpened>;
const yeses = () =>
  core.mock.calls.filter(([cmd]) => cmd === "plugin_talk_yes").map(([, args]) => args);

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  forgetNoes();
  shown = looked();
  opens = async () => done;
  core.mockReset();
  core.mockImplementation(async (cmd: string) => {
    if (cmd === "plugin_talk_look") return shown;
    if (cmd === "plugin_talk_yes") return opens();
    return undefined;
  });
  pick.mockReset();
  render(<PluginAsking />);
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

const ask = (pressed = true) => {
  const method = talks(
    plugin as unknown as OpenPlugin,
    handOf(() => pressed),
    () => true,
  )["talks.open"];
  if (!method) throw new Error("not there");
  return method.run({}, new AbortController().signal) as Promise<TalkOpened>;
};
const settled = async () => {
  const answer = ask();
  answer.catch(() => undefined);
  await screen.findByRole("dialog");
  await act(() => vi.advanceTimersByTimeAsync(SETTLES_MS));
  return { answer };
};
const press = (name: string) => user.click(screen.getByRole("button", { name }));
const said = () => screen.getByRole("dialog").textContent;
const closed = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name }).disabled;

it("looks at no agent unless the person pressed something", async () => {
  await expect(ask(false)).rejects.toMatchObject({ message: "denied" });
  expect(core).not.toHaveBeenCalled();
});

it("shows the very program, where it works and what it is about, and opens with a yes", async () => {
  shown = looked({ about: { kind: "task", title: "Pay the rent" } });
  const { answer } = await settled();

  expect(said()).toContain("/opt/one");
  expect(said()).toContain("--quiet");
  expect(said()).toContain(t("talkOpenApart"));
  expect(said()).toContain(fill("talkOpenTask", "Pay the rent"));
  expect(said()).toContain(fill("talkOpenHears", "Acme"));
  await press(t("talkOpenYes"));

  await expect(answer).resolves.toEqual(done);
  expect(yeses()).toEqual([{ id: "acme", ticket: "ticket", agent: "one", folder: null }]);
});

it("opens the one the person picked, and only once they say where it works", async () => {
  shown = looked({ agents: [agent("one"), agent("two", { works: "asks", asks: false })] });
  const { answer } = await settled();

  expect(said()).toContain(t("talkOpenAsks"));
  await user.click(screen.getByRole("radio", { name: /The two/ }));
  expect(said()).toContain(t("talkAgentAsksNot"));
  expect(closed(t("talkOpenYes"))).toBe(true);

  pick.mockResolvedValueOnce(null);
  await press(t("talkAgentChoose"));
  expect(closed(t("talkOpenYes"))).toBe(true);
  pick.mockResolvedValueOnce("/home/me/shop");
  await press(t("talkAgentChoose"));
  await press(t("talkOpenYes"));

  await expect(answer).resolves.toEqual(done);
  expect(yeses()).toEqual([
    { id: "acme", ticket: "ticket", agent: "two", folder: "/home/me/shop" },
  ]);
});

it("sends no folder for one that does not ask for it, though another was given one", async () => {
  shown = looked({ agents: [agent("one", { works: "asks" }), agent("two")] });
  const { answer } = await settled();
  pick.mockResolvedValueOnce("/home/me/shop");
  await press(t("talkAgentChoose"));
  await user.click(screen.getByRole("radio", { name: /The two/ }));
  await press(t("talkOpenYes"));
  await answer;
  expect(yeses()).toEqual([{ id: "acme", ticket: "ticket", agent: "two", folder: null }]);
});

it("says that the plugin hears what was already said when it goes on with one", async () => {
  shown = looked({ again: true, agents: [agent("one", { works: { in: "/home/me/shop" } })] });
  const { answer } = await settled();
  expect(said()).toContain(fill("talkOpenHearsAll", "Acme"));
  expect(said()).toContain("/home/me/shop");
  expect(closed(t("talkOpenGoOn"))).toBe(false);
  await press(t("pluginTargetsNo"));
  await expect(answer).resolves.toEqual({ answer: "declined", talk: null });
});

it("says why it was not opened, takes no second yes, and tells the plugin the same", async () => {
  opens = () => Promise.reject({ code: -32000, message: "changed" });
  const { answer } = await settled();
  await press(t("talkOpenYes"));
  expect((await screen.findByRole("alert")).textContent).toBe(t("talkOpenChanged"));
  expect(screen.queryByRole("button", { name: t("talkOpenYes") })).toBeNull();
  await press(t("close"));
  await expect(answer).rejects.toMatchObject({ message: "changed" });
  expect(yeses()).toHaveLength(1);
});

it("is silent after three noes in a row, and looks at nothing more", async () => {
  for (let nth = 0; nth < NOES_IN_A_ROW; nth += 1) {
    const { answer } = await settled();
    await press(t("pluginTargetsNo"));
    await expect(answer).resolves.toEqual({ answer: "declined", talk: null });
  }
  core.mockClear();
  await expect(ask()).resolves.toEqual({ answer: "declined", talk: null });
  expect(core).not.toHaveBeenCalled();
});
