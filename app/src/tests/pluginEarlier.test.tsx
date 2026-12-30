import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { EarlierSheet, EarlierShown } from "../api/pluginEarlier";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../api/pluginEarlier", () => ({ pluginEarlierYes: vi.fn() }));

import { pluginEarlierYes } from "../api/pluginEarlier";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import { handOf } from "../plugins/gesture";
import { EARLIER_DROP, earlier } from "../plugins/next/earlier";
import { forgetNoes } from "../plugins/noes";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const yes = vi.mocked(pluginEarlierYes);
const DONE = [{ earlier: "check.sh", dropped: true }];

const shown = (over: Partial<EarlierShown> = {}): EarlierShown => ({
  earlier: "check.sh",
  name: "check.sh",
  distro: null,
  gone: false,
  programs: ["Editor"],
  files: [{ at: "/home/ana/editor.json", commands: ["tisty run-hook --name check.sh"] }],
  returns: [],
  unread: false,
  ...over,
});

const sheet = (over: Partial<EarlierSheet> = {}): EarlierSheet => ({
  ticket: "ticket-1",
  print: "print-1",
  replaced: false,
  scripts: [shown()],
  ...over,
});

const plugin = {
  id: "acme",
  name: "Acme",
  granted: ["processes.keep"],
  hears: [],
} as unknown as OpenPlugin;

const drop = (allowed = true) => {
  const hand = handOf(() => allowed);
  const args = { scripts: ["check.sh"] };
  return earlier(plugin, hand, () => true)[EARLIER_DROP].run(args, undefined);
};

const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
const button = (word: Parameters<typeof t>[0]) => screen.getByRole("button", { name: t(word) });
const shows = () => document.body.textContent ?? "";

beforeEach(() => {
  forgetNoes();
  call.mockReset();
  yes.mockReset();
  yes.mockResolvedValue({ items: DONE, left: [] });
});

afterEach(cleanup);

describe("scripts approved before that a plugin wants to take back", () => {
  it("are told with their programs, their files and what comes back, and go with one yes", async () => {
    const other = shown({
      earlier: "id/check.sh",
      distro: "Ubuntu",
      programs: ["Editor", "Notes"],
      files: [],
      returns: [{ at: "/home/ana/notes.json", raw: "bash mine.sh" }],
      unread: true,
    });
    const lost = shown({ earlier: "old/check.sh", distro: "Debian", gone: true, files: [] });
    call.mockResolvedValue(sheet({ scripts: [shown(), other, lost] }));
    render(<PluginAsking />);
    const asked = drop();
    await settle();

    for (const said of [
      fill("pluginEarlierTitle", "Acme", "3"),
      t("pluginEarlierGoes"),
      t("pluginEarlierWhose"),
      fill("pluginEarlierRuns", "Editor"),
      fill("pluginEarlierRuns", "Editor, Notes"),
      fill("pluginEarlierDistro", "Ubuntu"),
      fill("pluginEarlierDistroGone", "Debian"),
      t("pluginEarlierFiles"),
      "/home/ana/editor.json",
      "tisty run-hook --name check.sh",
      t("pluginEarlierReturns"),
      "bash mine.sh",
      t("pluginEarlierUnread"),
    ])
      expect(shows()).toContain(said);

    await userEvent.click(button("pluginEarlierYes"));
    expect(yes).toHaveBeenCalledExactlyOnceWith("acme", "ticket-1");
    expect(await asked).toEqual({ answer: "done", items: DONE });
  });

  it("say that no file changes when something else is in their place", async () => {
    call.mockResolvedValue(sheet({ replaced: true }));
    render(<PluginAsking />);
    const asked = drop();
    await settle();
    expect(shows()).toContain(t("pluginEarlierReplaced"));
    expect(shows()).not.toContain(t("pluginEarlierFiles"));

    await userEvent.click(button("pluginEarlierNo"));
    expect(await asked).toEqual({ answer: "declined", items: [] });
    expect(yes).not.toHaveBeenCalled();
    expect(await drop()).toEqual({ answer: "declined", items: [] });
  });

  it("tell the person which stayed, and the plugin too", async () => {
    const items = [{ earlier: "check.sh", dropped: false }];
    yes.mockResolvedValue({ items, left: ["/home/ana/editor.json"] });
    call.mockResolvedValue(sheet());
    render(<PluginAsking />);
    const asked = drop();
    await settle();
    await userEvent.click(button("pluginEarlierYes"));
    expect(shows()).toContain(t("pluginEarlierLeft"));
    expect(shows()).toContain("/home/ana/editor.json");
    await userEvent.click(button("pluginTogetherClose"));
    expect(await asked).toEqual({ answer: "done", items });
  });

  it("are asked for again when one changed meanwhile", async () => {
    yes.mockRejectedValue({ code: "earlierChanged" });
    call.mockResolvedValue(sheet());
    render(<PluginAsking />);
    const asked = drop();
    const refused = expect(asked).rejects.toMatchObject({ code: "changed" });
    await settle();
    await userEvent.click(button("pluginEarlierYes"));
    expect(screen.getByRole("alert").textContent).toBe(t("earlierChanged"));
    expect(screen.queryByRole("button", { name: t("pluginEarlierYes") })).toBeNull();
    await userEvent.click(button("close"));
    await refused;

    yes.mockResolvedValue({ items: DONE, left: [] });
    const again = drop();
    await settle();
    await userEvent.click(button("pluginEarlierYes"));
    expect(await again).toEqual({ answer: "done", items: DONE });
  });

  it("are not asked without a click", async () => {
    await expect(drop(false)).rejects.toMatchObject({ code: "denied" });
    expect(call).not.toHaveBeenCalled();
  });
});
