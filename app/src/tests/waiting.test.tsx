import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept, Row } from "../api/pluginKeeping";
import { type Desk, DeskProvider } from "../desk";
import { fill, perCount, t } from "../locales";
import { setOpen } from "../plugins/kept/opened";
import type { Undrawn } from "../plugins/running/missing";
import PausedMark from "../plugins/running/PausedMark";
import PluginsWaiting from "../plugins/running/PluginsWaiting";
import { awaitsPerson, readWaiting, waitOf } from "../plugins/running/waiting";
import { askedFor, keptStopped, sheetsOpen } from "./carriedOpen";

const TOLD = "tisty.pluginsWaitingTold";

const core = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: unknown }[],
  installed: [] as Kept[],
  community: true,
  unreadable: false,
  refused: false,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: { id: string }) => {
    core.calls.push({ cmd, args });
    if (cmd === "plugins_listed")
      return core.unreadable
        ? Promise.reject(new Error("unreadable"))
        : Promise.resolve({
            plugins: core.installed.map((one) => one.row),
            community: core.community,
            mermaid: null,
          });
    if (cmd === "plugins_paused")
      return Promise.resolve(core.installed.flatMap((one) => one.paused ?? []));
    if (cmd === "plugin_kept")
      return Promise.resolve(core.installed.find((one) => one.row.id === args?.id) ?? null);
    if (cmd === "plugin_configure" && core.refused) return Promise.reject(new Error("no window"));
    return Promise.resolve(null);
  },
}));

const paused = (id: string, version = "2.0.0", row: Partial<Row> = {}): Kept => ({
  ...keptStopped(id, { stopped: false, ...row }),
  paused: { id, version },
});

const sent = (cmd: string) => core.calls.filter((one) => one.cmd === cmd);
const note = () => screen.queryByTestId("plugins-waiting");
const shown = () => screen.findByTestId("plugins-waiting");
const settled = () => act(async () => void (await new Promise((later) => setTimeout(later, 20))));
const setChosen = vi.fn();

const show = () =>
  render(
    <DeskProvider value={{ setChosen } as unknown as Desk}>
      <PluginsWaiting />
    </DeskProvider>,
  );

const close = () => userEvent.click(screen.getByTestId("plugins-waiting-later"));
const go = () => userEvent.click(screen.getByTestId("plugins-waiting-open"));

beforeEach(async () => {
  core.installed = [];
  core.community = true;
  core.unreadable = false;
  core.refused = false;
  setOpen([]);
  await readWaiting();
  core.calls = [];
  localStorage.clear();
  setChosen.mockClear();
});

afterEach(() => setOpen(null));

describe("the note of the plugins that wait for the person", () => {
  it("names the only one, says why and opens its own window", async () => {
    core.installed = [paused("acme")];
    show();

    const said = await shown();
    expect(said.textContent).toContain(fill("pluginWaits", "acme"));
    expect(said.textContent).toContain(fill("pluginPausedWhy", "2.0.0"));
    expect(screen.getByTestId("plugins-waiting-open").textContent).toBe(t("pluginPausedLook"));

    await go();

    await waitFor(() => expect(note()).toBeNull());
    expect(sent("plugin_configure")).toEqual([
      { cmd: "plugin_configure", args: { id: "acme", permission: undefined } },
    ]);
    expect(setChosen).not.toHaveBeenCalled();
    expect(localStorage.getItem(TOLD)).toBe(JSON.stringify(["acme 2.0.0 asks"]));
  });

  it("says one note for several, and its button opens the plugins of the settings", async () => {
    core.installed = [paused("acme"), paused("other", "3.0.0")];
    show();

    const said = await shown();
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(said.textContent).toContain(perCount("pluginsWait", 2));
    expect(said.textContent).toContain("acme · other");
    expect(said.textContent).toContain(t("pluginsWaitWhy"));
    expect(screen.getByTestId("plugins-waiting-open").textContent).toBe(t("pluginsWaitLook"));

    await go();

    expect(note()).toBeNull();
    expect(setChosen).toHaveBeenCalledWith(
      expect.objectContaining({ named: "keeping", tab: "plugins" }),
    );
    expect(sent("plugin_configure")).toHaveLength(0);
    expect(JSON.parse(localStorage.getItem(TOLD) ?? "[]")).toEqual([
      "acme 2.0.0 asks",
      "other 3.0.0 asks",
    ]);
  });

  it("stays, unanswered, when the window of the only one cannot be opened", async () => {
    core.installed = [paused("acme")];
    core.refused = true;
    show();
    await shown();

    await go();
    await settled();

    expect(sent("plugin_configure")).toHaveLength(1);
    expect(note()?.querySelector(".text-urgent")?.textContent).toBeTruthy();
    expect(localStorage.getItem(TOLD)).toBeNull();
  });

  it.each([
    ["the person turned off", paused("acme", "2.0.0", { turnedOff: true })],
    [
      "short of a permission the person took back",
      paused("acme", "2.0.0", { standing: "short", off: [askedFor("docs.read")] }),
    ],
    ["stopped after failing", keptStopped("acme", { failed: true })],
    [
      "only short of a permission, with no new version",
      keptStopped("acme", { stopped: false, standing: "short", off: [askedFor("docs.read")] }),
    ],
  ])("says nothing of one %s", async (_, quiet) => {
    core.installed = [quiet, paused("control", "2.0.0", { official: true })];
    show();

    expect((await shown()).textContent).toContain(fill("pluginWaits", "control"));
    expect(note()?.textContent).not.toContain("acme");
    expect(awaitsPerson(quiet)).toBe(false);
  });

  it("says nothing of a community one while community plugins are off", async () => {
    core.community = false;
    core.installed = [paused("acme"), paused("control", "2.0.0", { official: true })];
    show();

    expect((await shown()).textContent).toContain(fill("pluginWaits", "control"));
    expect(note()?.textContent).not.toContain("acme");
  });

  it("says nothing of one that is open", async () => {
    setOpen([sheetsOpen("acme", "diary")]);
    core.installed = [paused("acme"), paused("control")];
    show();

    expect((await shown()).textContent).toContain(fill("pluginWaits", "control"));
    expect(note()?.textContent).not.toContain("acme");
  });

  it.each([
    ["no longer fits", { standing: "disabled" as const, why: "unbacked" }],
    ["was withdrawn", { withdrawn: { reason: "security" as const, why: "It leaked." } }],
  ])("tells of one that %s", async (_, over) => {
    core.installed = [keptStopped("acme", { stopped: false, ...over })];
    show();

    expect((await shown()).textContent).toContain(fill("pluginWaits", "acme"));
  });

  it("does not come back once closed, and does when the version it waits for changes", async () => {
    core.installed = [paused("acme")];
    const first = show();
    await shown();

    await close();
    expect(note()).toBeNull();
    first.unmount();

    const second = show();
    await settled();
    expect(note()).toBeNull();
    second.unmount();

    core.installed = [paused("acme", "2.1.0")];
    show();

    expect((await shown()).textContent).toContain(fill("pluginPausedWhy", "2.1.0"));
  });

  it("goes when the plugin opens", async () => {
    core.installed = [paused("acme")];
    show();
    await shown();

    act(() => setOpen([sheetsOpen("acme", "diary")]));

    await waitFor(() => expect(note()).toBeNull());
  });

  it("asks for nothing until it is known what is open", async () => {
    setOpen(null);
    core.installed = [paused("acme")];
    show();
    await settled();

    expect(sent("plugins_listed")).toHaveLength(0);
    expect(note()).toBeNull();

    act(() => setOpen([]));

    expect(await shown()).toBeTruthy();
  });

  it("says nothing, and throws nothing, when the list cannot be read", async () => {
    core.unreadable = true;
    core.installed = [paused("acme")];
    show();
    await settled();

    expect(sent("plugins_listed")).toHaveLength(1);
    expect(note()).toBeNull();
    await expect(readWaiting()).resolves.toEqual([]);
  });

  it("keeps what it knew when a later read is lost", async () => {
    core.installed = [paused("acme")];
    show();
    await shown();

    core.unreadable = true;
    await act(() => readWaiting());

    expect(note()).not.toBeNull();
  });

  it.each(["{not json", "{}", "null", '"acme 2.0.0 asks"', "[1,null]"])(
    "is said over a memory holding %s",
    async (rubbish) => {
      localStorage.setItem(TOLD, rubbish);
      core.installed = [paused("acme")];
      show();

      expect(await shown()).toBeTruthy();
      await close();
      expect(localStorage.getItem(TOLD)).toBe(JSON.stringify([waitOf(paused("acme"))]));
    },
  );

  it("asks once what is paused, and each one only when it waits", async () => {
    core.installed = [paused("acme"), paused("tidy"), keptStopped("broken")];
    show();
    await shown();

    expect(sent("plugins_paused")).toHaveLength(1);
    expect(sent("plugin_kept").map(({ args }) => args)).toEqual([{ id: "acme" }, { id: "tidy" }]);
  });

  it("still heeds what it can read among the rubbish", async () => {
    localStorage.setItem(TOLD, JSON.stringify([1, null, "acme 2.0.0 asks"]));
    core.installed = [paused("acme")];
    show();
    await settled();

    expect(sent("plugin_kept")).toHaveLength(1);
    expect(note()).toBeNull();
  });
});

describe("the mark on the row of what a paused plugin drew", () => {
  const drawing: Kept = {
    ...paused("acme"),
    package: {
      ...sheetsOpen("acme", "diary"),
      contributes: {
        ...sheetsOpen("acme", "diary").contributes,
        trees: [{ id: "agents", root: "agents" }],
      },
    },
  };
  const marked = (undrawn: Undrawn) => {
    const view = render(<PausedMark undrawn={undrawn} />);
    const found = view.container.querySelector("[data-paused]");
    view.unmount();
    return found;
  };

  it("stands only on what that plugin drew, and says it is paused", async () => {
    core.installed = [drawing];
    await act(() => readWaiting());

    expect(marked({ kind: "diary" })?.getAttribute("title")).toBe(t("pluginPaused"));
    expect(marked({ kind: "diary" })?.getAttribute("aria-hidden")).toBe("true");
    expect(marked({ folder: "agents" })).not.toBeNull();
    expect(marked({ kind: "ideas" })).toBeNull();
    expect(marked("diagrams")).toBeNull();
  });

  it("comes and goes with what waits, without being mounted again", async () => {
    const view = render(<PausedMark undrawn={{ kind: "diary" }} />);
    const mark = () => within(view.container).queryByTitle(t("pluginPaused"));
    expect(mark()).toBeNull();

    core.installed = [drawing];
    await act(() => readWaiting());
    expect(mark()).not.toBeNull();

    core.installed = [];
    await act(() => readWaiting());
    expect(mark()).toBeNull();
  });
});
