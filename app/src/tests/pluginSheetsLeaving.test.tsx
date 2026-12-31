import { cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Asked, Card, Kept, PausedUpdate, Row } from "../api/pluginKeeping";
import { adopt, fill, t } from "../locales";
import { leavingBy, reachSaid } from "../plugins/kept/keeping";
import { setOpen } from "../plugins/kept/opened";
import PluginWindow from "../plugins/running/PluginWindow";
import PluginInstall from "../ui/PluginInstall";

const ipc = vi.hoisted(() => ({ kept: null as unknown, looked: null as unknown }));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    if (cmd === "plugin_kept") return Promise.resolve(ipc.kept);
    if (cmd === "plugin_look_own") return Promise.resolve(ipc.looked);
    if (cmd === "plugin_places") return Promise.resolve({ lists: [], folders: [] });
    if (cmd === "plugin_linked_approved" || cmd === "plugin_folders_kept")
      return Promise.resolve([]);
    return Promise.resolve(null);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: () => Promise.resolve(() => {}),
  emit: () => Promise.resolve(),
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    isMaximized: () => Promise.resolve(false),
    onResized: () => Promise.resolve(() => {}),
    onCloseRequested: () => Promise.resolve(() => {}),
  }),
}));
vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve(null),
  ask: () => Promise.resolve(true),
}));

const asking = (id: string, over: Partial<Asked> = {}): Asked => {
  const made: Omit<Asked, "key"> = {
    id,
    required: true,
    class: "minimal",
    changesTisty: false,
    reach: "everything",
    chosen: null,
    within: null,
    why: null,
    ...over,
  };
  return { key: `${made.id} ${JSON.stringify(made.reach)}`, ...made };
};

const sheets = (kind = "diary", over: Partial<Asked> = {}) =>
  asking("ui.sheets-others", { class: "risky", reach: { type: kind }, ...over });
const network = (over: Partial<Asked> = {}) =>
  asking("network.fetch", { class: "risky", reach: { hosts: ["api.example.com"] }, ...over });

const open = (over: Partial<Asked> = {}) => asking("ui.open", over);
const write = (over: Partial<Asked> = {}) => asking("docs.write", { class: "medium", ...over });
const read = () => asking("docs.read");
const readPrivate = (over: Partial<Asked> = {}) =>
  asking("docs.private", { class: "risky", reach: { type: "diary" }, ...over });

const leaving = () => screen.queryByText(t("pluginSheetLeaves"));
const linking = () => screen.queryByText(t("pluginLinkLeaves"));
const reading = () => screen.queryByText(t("pluginReadLeaves"));
const openRow = () => document.querySelector<HTMLElement>('[data-permission="ui.open"]');

const SHEET = { said: "pluginSheetLeaves", under: "ui.sheets-others" };
const LINK = { said: "pluginLinkLeaves", under: "ui.open" };
const READ = { said: "pluginReadLeaves", under: "network.fetch" };

beforeEach(() => adopt("en"));
afterEach(() => {
  setOpen(null);
  adopt("en");
});

describe("leavingBy", () => {
  it("says the sheet sentence for a plugin that asks to open the diary or Ideas and to reach the network", () => {
    expect(leavingBy([sheets(), network()])).toEqual([SHEET]);
    expect(leavingBy([network(), sheets("ideas")])).toEqual([SHEET]);
  });

  it("says nothing for either alone, and for the sheets of its own kind, which are not the person's own", () => {
    expect(leavingBy([sheets()])).toEqual([]);
    expect(leavingBy([network()])).toEqual([]);
    expect(leavingBy([asking("ui.sheets", { reach: { type: "a/b" } }), network()])).toEqual([]);
    expect(leavingBy([])).toEqual([]);
  });

  it("says the link sentence under ui.open with docs.write and either docs.read or docs.private", () => {
    expect(leavingBy([read(), write(), open()])).toEqual([LINK]);
    expect(leavingBy([open(), write(), readPrivate()])).toEqual([LINK]);
  });

  it("says nothing when docs.write, ui.open or both kinds of reading are missing", () => {
    expect(leavingBy([read(), open()])).toEqual([]);
    expect(leavingBy([readPrivate(), open()])).toEqual([]);
    expect(leavingBy([read(), write()])).toEqual([]);
    expect(leavingBy([readPrivate(), write()])).toEqual([]);
    expect(leavingBy([write(), open()])).toEqual([]);
  });

  it("says it with no writing for one that opens the links of its own texts and reads tasks or documents", () => {
    const own = open({ ownLinks: true });
    expect(leavingBy([own, read()])).toEqual([LINK]);
    expect(leavingBy([own, readPrivate()])).toEqual([LINK]);
    expect(leavingBy([own, asking("tasks.read")])).toEqual([LINK]);
    expect(leavingBy([own])).toEqual([]);
    expect(leavingBy([open(), asking("tasks.read")])).toEqual([]);
  });

  it("says the reading sentence under the network once the plugin reads documents and reaches one", () => {
    expect(leavingBy([read(), network()])).toEqual([READ]);
    expect(leavingBy([network(), readPrivate()])).toEqual([READ]);
    for (const under of ["network.site", "network.local", "network.signIn"])
      expect(leavingBy([read(), asking(under)])).toEqual([{ ...READ, under }]);
    expect(leavingBy([asking("network.site"), read(), network()])).toEqual([READ]);
  });

  it("says nothing of reading for either alone, nor for what is not a document", () => {
    expect(leavingBy([read()])).toEqual([]);
    expect(leavingBy([readPrivate()])).toEqual([]);
    expect(leavingBy([asking("tasks.read"), network()])).toEqual([]);
  });

  it("keeps the link sentence with network.fetch beside them", () => {
    expect(leavingBy([read(), write(), open(), network()])).toEqual([LINK, READ]);
    expect(leavingBy([write(), open(), network()])).toEqual([]);
  });

  it("says all three, the sheet one first, when all of them are held", () => {
    expect(leavingBy([read(), write(), open(), sheets(), network()])).toEqual([SHEET, LINK, READ]);
  });
});

describe("how a kind of sheet is said", () => {
  it("names the diary and the ideas as the person knows them and any other as it is written", () => {
    expect(reachSaid(sheets("diary"))).toBe(fill("pluginReachType", t("diary")));
    expect(reachSaid(sheets("ideas"))).toBe(fill("pluginReachType", t("brainstorm")));
    expect(reachSaid(asking("ui.sheets", { reach: { type: "notebook/page" } }))).toBe(
      fill("pluginReachType", "notebook/page"),
    );
  });
});

const card = (over: Partial<Card> = {}): Card => ({
  kind: "card",
  print: "abc123",
  id: "acme.diary",
  name: "Acme Diary",
  version: "1.0.0",
  description: "A diary.",
  author: "Ana Rojas",
  provenance: "listed",
  official: false,
  required: [sheets()],
  optional: [],
  withheld: [],
  warnedRequired: null,
  linked: [],
  documents: [],
  ...over,
});

describe("the install dialog and what a sheet may send out", () => {
  const mount = (one: Card) =>
    render(<PluginInstall card={one} places={null} onClose={() => {}} onInstalled={() => {}} />);

  it("warns when it asks for both, as required", () => {
    mount(card({ required: [sheets(), network()] }));

    expect(leaving()).toBeTruthy();
  });

  it("does not warn when it asks only for the diary", () => {
    mount(card());

    expect(leaving()).toBeNull();
  });

  it("does not warn when it asks only for the network", () => {
    mount(card({ required: [network()] }));

    expect(leaving()).toBeNull();
  });

  it("warns only while the network is marked, when that is optional", async () => {
    mount(card({ optional: [network({ required: false })] }));
    expect(leaving()).toBeNull();

    const net = screen.getByRole("checkbox", { name: "Connect to the internet" });
    await userEvent.click(net);
    expect(leaving()).toBeTruthy();

    await userEvent.click(net);
    expect(leaving()).toBeNull();
  });
});

describe("the install dialog and a plugin that reads documents and reaches the network", () => {
  const mount = (one: Card) =>
    render(<PluginInstall card={one} places={null} onClose={() => {}} onInstalled={() => {}} />);
  const networkRow = () =>
    document.querySelector('[data-permission="network.fetch"]') as HTMLElement;

  it("says it in the row of the network, on an official card too", () => {
    for (const official of [false, true]) {
      mount(card({ official, required: [read(), network()] }));
      expect(within(networkRow()).getByText(t("pluginReadLeaves"))).toBeTruthy();
      cleanup();
    }
  });

  it("says it only while an optional network is marked", async () => {
    mount(card({ required: [read()], optional: [network({ required: false })] }));
    expect(reading()).toBeNull();

    const net = screen.getByRole("checkbox", { name: t("pluginCanNetworkFetch") });
    await userEvent.click(net);
    expect(reading()).toBeTruthy();

    await userEvent.click(net);
    expect(reading()).toBeNull();
  });

  it("does not say it for either alone", () => {
    for (const one of [read(), network()]) {
      mount(card({ required: [one] }));
      expect(reading()).toBeNull();
      cleanup();
    }
  });
});

describe("the install dialog and the sentence under ui.open", () => {
  const mount = (one: Card) =>
    render(<PluginInstall card={one} places={null} onClose={() => {}} onInstalled={() => {}} />);

  const minimal = [asking("links.read"), asking("ui.views"), read(), open()];

  const saidInTheRow = () => {
    const row = openRow() as HTMLElement;
    expect(within(row).getByText(t("pluginLinkLeaves"))).toBeTruthy();
    expect(row.closest("[data-folded]")).toBeNull();
  };

  it("says it under ui.open, outside the basics", () => {
    mount(card({ required: [...minimal, write()] }));

    saidInTheRow();
  });

  it("says it under ui.open with docs.private", () => {
    mount(card({ required: [readPrivate(), write(), open()] }));

    saidInTheRow();
  });

  it("says it under ui.open on an official card", () => {
    mount(card({ official: true, required: [...minimal, write()] }));

    saidInTheRow();
  });

  it("does not say it without docs.write, and folds ui.open among the basics", () => {
    mount(card({ required: minimal }));

    expect(linking()).toBeNull();
    expect(openRow()?.closest("[data-folded]")).toBeTruthy();
  });

  it("says it only while an optional ui.open is marked", async () => {
    mount(card({ required: [read(), write()], optional: [open({ required: false })] }));
    expect(linking()).toBeNull();

    const box = screen.getByRole("checkbox", { name: t("pluginCanUiOpen") });
    await userEvent.click(box);
    saidInTheRow();

    await userEvent.click(box);
    expect(linking()).toBeNull();
  });
});

describe("the dialog of a paused update and what a sheet may send out", () => {
  const row = (granted: Asked[]): Row => ({
    id: "cerebro",
    name: "Cerebro",
    version: "1.0.0",
    provenance: "reviewedToChangeTisty",
    official: true,
    standing: "ready",
    why: null,
    about: null,
    repository: null,
    failed: false,
    stopped: false,
    granted,
    off: [],
  });

  const look = async (granted: Asked[], asks: Asked[], over: Partial<Card> = {}) => {
    const paused: PausedUpdate = { id: "cerebro", version: "1.1.0" };
    ipc.looked = card({
      id: "cerebro",
      official: true,
      replaces: "1.0.0",
      required: asks,
      ...over,
    });
    ipc.kept = { row: row(granted), paused, package: null } satisfies Kept;
    render(<PluginWindow id="cerebro" />);
    await userEvent.click(await screen.findByRole("button", { name: t("pluginPausedLook") }));
    await screen.findByRole("dialog");
  };

  it("warns when the update asks for both", async () => {
    await look([], [sheets(), network()]);

    expect(leaving()).toBeTruthy();
  });

  it("says the link sentence when what comes opens links of its own with what the plugin already held", async () => {
    await look([open(), asking("tasks.read")], [], { ownLinks: true });

    expect(linking()).toBeTruthy();
  });

  it("says nothing of an update that asks for nothing and changes nothing of it", async () => {
    await look([open({ ownLinks: true }), asking("tasks.read")], [], { ownLinks: true });

    expect(linking()).toBeNull();
  });

  it("warns when the update asks for the network and the plugin already held the sheet", async () => {
    await look([sheets()], [network()]);

    expect(leaving()).toBeTruthy();
  });

  it("warns when the update asks for the sheet and the plugin already reached the network", async () => {
    await look([network()], [sheets("ideas")]);

    expect(leaving()).toBeTruthy();
  });

  it("says the reading sentence when the update asks for either and the plugin already held the other", async () => {
    await look([read()], [network()]);
    expect(reading()).toBeTruthy();
    cleanup();

    await look([network()], [read()]);
    expect(reading()).toBeTruthy();
  });

  it("does not warn when the plugin holds the network and the update asks for something else", async () => {
    await look([network()], [asking("links.read")]);

    await waitFor(() => expect(screen.getByRole("dialog")).toBeTruthy());
    expect(leaving()).toBeNull();
  });

  it("says both when the update asks for the links and the sheet of a plugin on the network", async () => {
    await look([network()], [sheets(), read(), write(), open()]);

    expect(leaving()).toBeTruthy();
    expect(linking()).toBeTruthy();
  });

  it("says the link sentence when the update asks ui.open and the plugin already held the others", async () => {
    await look([read(), write()], [open()]);

    expect(linking()).toBeTruthy();
  });
});

describe("the dialog that allows a permission left off and what a sheet may send out", () => {
  const acme = (granted: Asked[], off: Asked[]): Row => ({
    id: "acme.tidy",
    name: "Tidy Helper",
    version: "1.0.0",
    provenance: "listed",
    official: false,
    standing: "ready",
    why: null,
    about: null,
    repository: null,
    failed: false,
    stopped: false,
    granted,
    off,
  });

  const turnOn = async (granted: Asked[], off: Asked[], id: string) => {
    ipc.kept = { row: acme(granted, off), paused: null, package: null } satisfies Kept;
    render(<PluginWindow id="acme.tidy" />);
    const row = await waitFor(() => {
      const found = document.querySelector<HTMLElement>('[data-plugin="acme.tidy"]');
      if (!found) throw new Error("no row");
      return found;
    });
    const place = row.querySelector<HTMLElement>(`[data-permission="${id}"]`);
    await userEvent.click(place?.querySelector('[role="switch"]') as HTMLElement);
    await screen.findByRole("dialog");
  };

  it("warns when the sheet being allowed meets a network the plugin already holds", async () => {
    await turnOn([network()], [sheets("diary", { required: false })], "ui.sheets-others");

    expect(leaving()).toBeTruthy();
  });

  it("warns when the network being allowed meets a sheet the plugin already holds", async () => {
    await turnOn([sheets("ideas")], [network({ required: false })], "network.fetch");

    expect(leaving()).toBeTruthy();
  });

  it("does not warn when the plugin holds neither of the other", async () => {
    await turnOn([], [sheets("diary", { required: false })], "ui.sheets-others");

    expect(leaving()).toBeNull();
  });

  it("asks first when ui.open is turned on beside reading and writing, and says the link sentence", async () => {
    await turnOn([read(), write()], [open({ required: false })], "ui.open");

    expect(linking()).toBeTruthy();
  });

  it("says the link sentence when docs.private is turned on beside docs.write and ui.open", async () => {
    await turnOn([write(), open()], [readPrivate({ required: false })], "docs.private");

    expect(linking()).toBeTruthy();
  });

  it("asks first when docs.read is turned on beside the network, and says the reading sentence", async () => {
    await turnOn([network()], [read()], "docs.read");

    expect(reading()).toBeTruthy();
  });

  it("does not say the link sentence when docs.private is turned on without docs.write", async () => {
    await turnOn([open()], [readPrivate({ required: false })], "docs.private");

    expect(linking()).toBeNull();
  });
});
