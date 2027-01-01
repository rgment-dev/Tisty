import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  pluginEntryYes: vi.fn(),
  callToken: () => "token",
}));

import { pluginCall, pluginEntryYes } from "../api/plugins";
import { fill, t } from "../locales";
import { deletesEntries } from "../plugins/asking/entryDeleting";
import { oneGesture } from "../plugins/kept/gesture";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const yes = vi.mocked(pluginEntryYes);
const ENTRY = "docs.deleteEntry";
const ARGS = { id: "month", print: "before", entry: "0.1" };
const SHEET = { kind: "diary", doc: "month" };
const plugin = { id: "acme", name: "Acme", granted: ["docs.write"], hears: [] };

const pressed = () => {
  const gesture = oneGesture();
  gesture.made();
  return gesture;
};
const deleting = (gesture = pressed()) =>
  deletesEntries(plugin as unknown as OpenPlugin, SHEET, gesture)[ENTRY].run(ARGS);

const answer = async (word: Parameters<typeof t>[0]) => {
  await screen.findByRole("dialog");
  await act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
  await userEvent.click(screen.getByRole("button", { name: t(word) }));
};

beforeEach(() => {
  yes.mockReset().mockResolvedValue({ id: "month", print: "after", entry: null });
  call.mockReset().mockResolvedValue({
    kind: "ask",
    ticket: "",
    print: "of the question",
    at: "",
    title: "December",
    does: "strikes",
    lines: [{ side: "tisty", text: "> Buy stamps" }],
    onlyEndings: false,
    endings: false,
  });
});
afterEach(cleanup);

describe("a page asks to take an entry out", () => {
  it("shows the person what goes, in which document, and takes it on their yes", async () => {
    render(<PluginAsking />);
    const answered = deleting();

    const dialog = await screen.findByRole("dialog", {
      name: fill("pluginWriteStrikesTitle", "Acme"),
    });
    expect(dialog.textContent).toContain("> Buy stamps");
    expect(dialog.textContent).toContain(fill("pluginWriteInto", "December"));
    expect(dialog.textContent).toContain(t("pluginWriteKeptDoc"));
    expect(yes).not.toHaveBeenCalled();
    await answer("pluginWriteYesStrikes");

    await expect(answered).resolves.toStrictEqual({ answer: "done", print: "after" });
    expect(call).toHaveBeenCalledExactlyOnceWith("acme", ENTRY, ARGS, "token", SHEET);
    expect(yes).toHaveBeenCalledExactlyOnceWith("acme", ARGS, SHEET);
  });

  it("asks again after a no, once the person presses again", async () => {
    render(<PluginAsking />);
    for (const _ of [1, 2, 3, 4]) {
      const answered = deleting();
      await answer("pluginWriteNo");
      await expect(answered).resolves.toStrictEqual({ answer: "declined", print: "before" });
    }
    expect(yes).not.toHaveBeenCalled();
  });

  it("tells it failed once the person leaves what could not be done", async () => {
    yes.mockRejectedValue({ code: "changed" });
    render(<PluginAsking />);
    const answered = deleting();
    await answer("pluginWriteYesStrikes");
    await userEvent.click(await screen.findByRole("button", { name: t("close") }));
    await expect(answered).resolves.toStrictEqual({ answer: "failed", print: "before" });
  });

  it("asks nothing with no hand behind it", async () => {
    render(<PluginAsking />);
    await expect(deleting(oneGesture())).rejects.toMatchObject({
      code: "denied",
      data: { lacks: { permission: "gesture" } },
    });
    expect(call).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
