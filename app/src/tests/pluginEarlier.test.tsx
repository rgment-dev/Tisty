import { cleanup, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { EarlierSeen, EarlierShown } from "../api/pluginEarlier";

vi.mock("../api/pluginEarlier", () => ({
  pluginEarlier: vi.fn(),
  pluginEarlierLook: vi.fn(),
  pluginEarlierYes: vi.fn(),
}));

import { pluginEarlier, pluginEarlierLook, pluginEarlierYes } from "../api/pluginEarlier";
import { fill, t } from "../locales";
import PluginEarlier from "../ui/PluginEarlier";

const list = vi.mocked(pluginEarlier);
const look = vi.mocked(pluginEarlierLook);
const yes = vi.mocked(pluginEarlierYes);

const seen = (over: Partial<EarlierSeen> = {}): EarlierSeen => ({
  earlier: "check.sh",
  name: "check.sh",
  distro: null,
  programs: ["Editor"],
  state: "ready",
  ...over,
});

const shown = (over: Partial<EarlierShown> = {}): EarlierShown => ({
  name: "check.sh",
  distro: null,
  gone: false,
  programs: ["Editor"],
  files: [{ at: "/home/ana/editor.json", commands: ["tisty run-hook --name check.sh"] }],
  returns: [],
  unread: false,
  ...over,
});

const button = (word: Parameters<typeof t>[0]) => screen.getByRole("button", { name: t(word) });
const takes = () => screen.findAllByRole("button", { name: /check\.sh$/ });
const asked = async (over: Partial<EarlierShown> = {}) => {
  look.mockResolvedValue({ ticket: "ticket-1", script: shown(over) });
  render(<PluginEarlier />);
  await userEvent.click((await takes())[0]);
  return screen.findByRole("dialog");
};

beforeEach(() => {
  list.mockReset().mockResolvedValue([seen()]);
  look.mockReset();
  yes.mockReset().mockResolvedValue([]);
});
afterEach(cleanup);

describe("the scripts nobody kept which plugin asked for", () => {
  it("take no room in Settings while there are none", async () => {
    list.mockResolvedValue([]);
    const { container } = render(<PluginEarlier />);
    await vi.waitFor(() => expect(list).toHaveBeenCalled());
    expect(container.textContent).toBe("");
  });

  it("are listed with what runs them, one of a distribution apart from its namesake", async () => {
    list.mockResolvedValue([
      seen(),
      seen({ earlier: "id/check.sh", distro: "Ubuntu", state: "distro-missing" }),
    ]);
    render(<PluginEarlier />);
    const [first, second] = await screen.findAllByRole("listitem");
    expect(first.textContent).toContain(fill("pluginEarlierRuns", "Editor"));
    expect(second.textContent).toContain(`${t("pluginScriptDistroMissing")} · Ubuntu`);
    look.mockRejectedValue({ code: "earlierChanged" });
    await userEvent.click(within(second).getByRole("button"));
    expect(look).toHaveBeenCalledExactlyOnceWith("id/check.sh");
    expect((await screen.findByRole("alert")).textContent).toBe(t("earlierChanged"));
  });

  it("say all that goes and what comes back, and go with one yes", async () => {
    const dialog = await asked({
      distro: "Ubuntu",
      returns: [{ at: "/home/ana/notes.json", raw: "bash mine.sh" }],
      unread: true,
    });
    for (const said of [
      t("pluginEarlierGoes"),
      fill("pluginEarlierDistro", "Ubuntu"),
      "/home/ana/editor.json",
      "tisty run-hook --name check.sh",
      "bash mine.sh",
      t("pluginEarlierUnread"),
    ])
      expect(dialog.textContent).toContain(said);
    expect(yes).not.toHaveBeenCalled();

    list.mockResolvedValue([]);
    await userEvent.click(button("pluginEarlierYes"));
    expect(yes).toHaveBeenCalledExactlyOnceWith("ticket-1");
    await vi.waitFor(() => expect(screen.queryByText("check.sh")).toBeNull());
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("stay when the person leaves them", async () => {
    await asked();
    await userEvent.click(button("pluginEarlierNo"));
    expect(yes).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("say what still calls one that stayed", async () => {
    yes.mockResolvedValue(["/home/ana/editor.json"]);
    await asked();
    await userEvent.click(button("pluginEarlierYes"));
    const dialog = await screen.findByRole("dialog", { name: t("pluginTogetherLeft") });
    expect(dialog.textContent).toContain(t("pluginEarlierLeft"));
    expect(dialog.textContent).toContain("/home/ana/editor.json");
  });

  it("are looked at again when one changed meanwhile", async () => {
    yes.mockRejectedValue({ code: "earlierChanged" });
    await asked();
    await userEvent.click(button("pluginEarlierYes"));
    expect((await screen.findByRole("alert")).textContent).toBe(t("earlierChanged"));
    expect(screen.queryByRole("button", { name: t("pluginEarlierYes") })).toBeNull();
    await userEvent.click(button("close"));
    expect(list).toHaveBeenCalledTimes(2);
  });
});
