import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Asked, Away, Listed, PausedUpdate, Row } from "../api/pluginKeeping";
import { adopt, fill, t } from "../locales";
import { setOpen } from "../plugins/kept/opened";
import Plugins from "../ui/Plugins";

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  listed: null as unknown,
  listing: null as (() => Promise<unknown>) | null,
  paused: [] as unknown[],
  away: [] as unknown[],
}));

const flags = vi.hoisted(() => ({ community: true }));
vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  PLUGINS: true,
  get COMMUNITY_PLUGINS() {
    return flags.community;
  },
}));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    if (cmd === "plugins_listed") return ipc.listing?.() ?? Promise.resolve(ipc.listed);
    if (cmd === "plugins_paused") return Promise.resolve(ipc.paused);
    if (cmd === "plugins_away") return Promise.resolve(ipc.away);
    if (cmd === "plugin_places") return Promise.resolve({ lists: [], folders: [] });
    if (cmd === "plugin_look_own")
      return Promise.resolve({ kind: "refused", code: "reserved", about: null });
    if (cmd === "plugins_community" || cmd === "plugins_open") return Promise.resolve([]);
    return Promise.resolve(null);
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve(null),
  ask: () => Promise.resolve(true),
}));

const row = (over: Partial<Row> = {}): Row => ({
  id: "acme.tidy",
  name: "Tidy Helper",
  version: "1.2.0",
  provenance: "loose",
  official: false,
  standing: "ready",
  why: null,
  about: null,
  repository: null,
  failed: false,
  stopped: false,
  granted: [],
  off: [],
  ...over,
});

const own = (over: Partial<Row> = {}) =>
  row({
    id: "ideas",
    name: "Ideas",
    official: true,
    provenance: "reviewedToChangeTisty",
    ...over,
  });

const needed: Asked = {
  key: "tasks.write",
  id: "tasks.write",
  required: true,
  class: "minimal",
  changesTisty: false,
  reach: "everything",
  chosen: null,
  within: null,
  why: null,
};

const listing = (plugins: Row[], community = true): Listed => ({
  community,
  safe: null,
  mermaid: null,
  plugins,
});

const called = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);

const mount = async (listed: Listed) => {
  ipc.listed = listed;
  const tell = vi.fn();
  const fail = vi.fn();
  render(<Plugins tell={tell} fail={fail} />);
  await waitFor(() => expect(document.querySelector("[data-item]")).toBeTruthy());
  return { tell, fail };
};

const card = (id: string) => {
  const found = document.querySelector<HTMLElement>(`[data-plugin="${id}"], [data-away="${id}"]`);
  if (!found) throw new Error(`no card for ${id}`);
  return found;
};

const section = (word: "pluginsFromCommunity" | "pluginsOfficial") =>
  screen.getByRole("region", { name: t(word) });

const cardsIn = (word: "pluginsFromCommunity" | "pluginsOfficial") =>
  [...section(word).querySelectorAll<HTMLElement>("[data-item]")].map(
    (one) => one.dataset.plugin ?? one.dataset.away,
  );

const turnOn = (word: "pluginTurnOn" | "pluginTurnOnNow", name = "Ideas") => `${t(word)} ${name}`;

beforeEach(() => {
  adopt("en");
  flags.community = true;
  ipc.calls = [];
  ipc.listing = null;
  ipc.paused = [];
  ipc.away = [];
});

afterEach(() => {
  setOpen(null);
  adopt("en");
});

describe("Settings > Plugins, in two sections", () => {
  const states: [string, Partial<Row>, PausedUpdate[]][] = [
    ["on", {}, []],
    ["off", { turnedOff: true }, []],
    ["stopped", { stopped: true }, []],
    ["failed", { failed: true }, []],
    ["withdrawn", { withdrawn: { reason: "security", why: "A hole." } }, []],
    ["short", { standing: "short", off: [needed] }, []],
    ["safe", { standing: "safe" }, []],
    ["disabled", { standing: "disabled", why: "tistyOther", about: ">=9.0.0" }, []],
    ["paused", {}, [{ id: "ideas", version: "1.3.0" }]],
  ];

  it.each(states)("gives an official that is %s no switch", async (_state, over, paused) => {
    ipc.paused = paused;
    await mount(listing([own(over), row()]));
    await waitFor(() => expect(called("plugins_paused").length).toBeGreaterThan(0));

    expect(within(card("ideas")).queryByRole("switch")).toBeNull();
    expect(within(card("acme.tidy")).getByRole("switch", { name: "Tidy Helper" })).toBeTruthy();
  });

  it("keeps each in its own section, whatever its name or state", async () => {
    ipc.away = [{ id: "diary", name: "Diary", asks: false }] satisfies Away[];
    await mount(
      listing([
        own({ turnedOff: true }),
        row({ turnedOff: true }),
        row({ id: "acme.board", name: "Board", provenance: "listed" }),
      ]),
    );
    await waitFor(() => expect(card("diary")).toBeTruthy());

    expect(cardsIn("pluginsFromCommunity")).toEqual(["acme.board", "acme.tidy"]);
    expect(cardsIn("pluginsOfficial")).toEqual(["diary", "ideas"]);
    expect(within(section("pluginsOfficial")).queryByRole("switch")).toBeNull();
  });

  it.each([
    ["turned off", { turnedOff: true }, "pluginTurnOnNow"],
    ["stopped", { stopped: true }, "pluginTurnOn"],
    ["withdrawn", { withdrawn: { reason: "terms", why: "Not any more." } }, "pluginTurnOn"],
  ] as const)("turns on an official that is %s from its button", async (_state, over, word) => {
    const { tell } = await mount(listing([own(over)]));

    await userEvent.click(screen.getByRole("button", { name: turnOn(word) }));

    await waitFor(() => expect(called("plugin_turn_on")).toHaveLength(1));
    expect(called("plugin_turn_on")[0].args).toEqual({ id: "ideas" });
    await waitFor(() =>
      expect(tell).toHaveBeenCalledWith({ card: "plugins", text: t("settingsKept") }),
    );
  });

  it("loads again an official that failed", async () => {
    await mount(listing([own({ failed: true })]));

    await userEvent.click(screen.getByRole("button", { name: turnOn("pluginTurnOn") }));

    await waitFor(() => expect(called("plugins_resume")).toHaveLength(1));
    expect(called("plugin_turn_on")).toEqual([]);
  });

  it("has no button to turn on an official that is on", async () => {
    await mount(listing([own()]));

    for (const word of ["pluginTurnOn", "pluginTurnOnNow"] as const)
      expect(screen.queryByRole("button", { name: turnOn(word) })).toBeNull();
  });

  it("asks for the permission an official lacks", async () => {
    await mount(listing([own({ standing: "short", off: [needed] })]));

    await userEvent.click(screen.getByRole("button", { name: `${t("pluginLacksAsk")} Ideas` }));

    expect(called("plugin_configure")[0].args).toEqual({ id: "ideas", permission: "tasks.write" });
  });

  it("looks at the new version of an official that is paused", async () => {
    ipc.paused = [{ id: "ideas", version: "1.3.0" }];
    await mount(listing([own()]));

    const look = await screen.findByRole("button", {
      name: fill("pluginUpdateLookNamed", "Ideas"),
    });
    expect(look.textContent).toBe(t("pluginPausedLook"));
    await userEvent.click(look);

    expect(called("plugin_look_own")[0].args).toEqual({ id: "ideas" });
  });

  it("says that an official waits after a start that left plugins out", async () => {
    await mount(listing([own({ standing: "safe" })]));

    expect(within(card("ideas")).getByRole("status").textContent).toBe(t("pluginStandingSafe"));
  });

  it("keeps a removed official in its alphabetical place and installs it from there", async () => {
    ipc.away = [{ id: "diary", name: "Diary", asks: false }] satisfies Away[];
    await mount(
      listing([own({ id: "brainsty", name: "Cerebro" }), own({ id: "ideas", name: "Ideas" })]),
    );
    await waitFor(() => expect(card("diary")).toBeTruthy());

    expect(cardsIn("pluginsOfficial")).toEqual(["brainsty", "diary", "ideas"]);
    expect(within(card("diary")).queryByRole("switch")).toBeNull();
    await userEvent.click(
      screen.getByRole("button", { name: fill("pluginInstallTitle", "Diary") }),
    );

    expect(called("plugin_look_own")[0].args).toEqual({ id: "diary" });
  });

  it("says none came from the community only while the community is on", async () => {
    await mount(listing([own()]));
    expect(within(section("pluginsFromCommunity")).getByText(t("pluginsNone"))).toBeTruthy();

    ipc.listed = listing([own()], false);
    await userEvent.click(screen.getByRole("switch", { name: t("pluginsCommunity") }));

    await waitFor(() => expect(screen.queryByText(t("pluginsNone"))).toBeNull());
  });

  it("puts one that claims to be an official and nothing backs among them, without the mark", async () => {
    await mount(
      listing([
        row({
          id: "agents",
          name: "Agents",
          provenance: "reviewedToChangeTisty",
          standing: "disabled",
          why: "unbacked",
        }),
      ]),
    );

    expect(cardsIn("pluginsOfficial")).toEqual(["agents"]);
    expect(cardsIn("pluginsFromCommunity")).toEqual([]);
    expect(card("agents").querySelector("[data-mark]")).toBeNull();
    expect(within(card("agents")).queryByRole("switch")).toBeNull();
  });

  it("still shows one installed from the community where the build takes none, to remove it", async () => {
    flags.community = false;
    await mount(listing([row()], false));

    expect(cardsIn("pluginsFromCommunity")).toEqual(["acme.tidy"]);
    expect(screen.queryByRole("switch", { name: t("pluginsCommunity") })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: fill("pluginMore", "Tidy Helper") }));

    expect(screen.getByRole("menuitem", { name: t("pluginRemove") })).toBeTruthy();
  });

  it("draws no community section where the build takes none and none is installed", async () => {
    flags.community = false;
    await mount(listing([own()], false));

    expect(screen.queryByRole("region", { name: t("pluginsFromCommunity") })).toBeNull();
  });
});

describe("Settings > Plugins, the keyboard after an official is turned on", () => {
  const press = () =>
    userEvent.click(screen.getByRole("button", { name: turnOn("pluginTurnOnNow") }));
  const gone = () =>
    waitFor(() =>
      expect(screen.queryByRole("button", { name: turnOn("pluginTurnOnNow") })).toBeNull(),
    );

  it("goes on from the first button of its card", async () => {
    await mount(listing([own({ turnedOff: true })]));
    ipc.listed = listing([own()]);

    await press();
    await gone();

    const first = within(card("ideas")).getAllByRole("button")[0];
    await waitFor(() => expect(document.activeElement).toBe(first));
  });

  it("stays where the person has put it meanwhile", async () => {
    await mount(listing([own({ turnedOff: true })]));
    let answer: (listed: Listed) => void = () => {};
    ipc.listing = () => new Promise<Listed>((done) => (answer = done));

    await press();
    const elsewhere = screen.getByRole("button", { name: t("pluginsExplore") });
    await waitFor(() => expect(elsewhere.hasAttribute("disabled")).toBe(false));
    act(() => elsewhere.focus());
    await act(async () => answer(listing([own()])));
    await gone();

    expect(document.activeElement).toBe(elsewhere);
  });
});
