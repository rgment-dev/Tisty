import en from "@locales/en/app/plugins.json";
import es from "@locales/es/app/plugins.json";
import fr from "@locales/fr/app/plugins.json";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept, Row } from "../api/pluginKeeping";
import type { VersionsKept, VersionsOf } from "../api/plugins";
import { weigh } from "../format";
import { adopt, fill, perCount, t } from "../locales";
import PluginWindow from "../plugins/running/PluginWindow";
import { asksSure } from "../sure";

const flags = vi.hoisted(() => ({ next: true }));

vi.mock("../featureFlags", async (real) => ({
  ...(await real<typeof import("../featureFlags")>()),
  get PLUGIN_API_NEXT() {
    return flags.next;
  },
}));

const ipc = vi.hoisted(() => ({
  calls: [] as { cmd: string; args: Record<string, unknown> }[],
  kept: null as unknown,
  versions: null as unknown,
  refuse: false,
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    ipc.calls.push({ cmd, args: args ?? {} });
    if (cmd === "plugin_kept") return Promise.resolve(structuredClone(ipc.kept));
    if (cmd === "plugin_places") return Promise.resolve({ lists: [], folders: [] });
    if (cmd === "plugin_history_kept") return Promise.resolve(structuredClone(ipc.versions));
    if (cmd === "plugin_history_let_go") {
      if (ipc.refuse) return Promise.reject(new Error("no way back"));
      const now = ipc.versions as VersionsKept;
      const docs = args?.doc === null ? [] : now.docs.filter((one) => one.id !== args?.doc);
      ipc.versions = { ...now, docs };
    }
    if (cmd === "plugin_folders_kept" || cmd === "plugin_linked_approved")
      return Promise.resolve([]);
    return Promise.resolve(null);
  },
}));

vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    isMaximized: () => Promise.resolve(false),
    onResized: () => Promise.resolve(() => {}),
    onCloseRequested: () => Promise.resolve(() => {}),
  }),
}));

const row = (): Row => ({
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
});

const doc = (id: string, over: Partial<VersionsOf> = {}): VersionsOf => ({
  id,
  title: `Doc ${id}`,
  versions: 2,
  named: 1,
  bytes: 2048,
  each: false,
  ...over,
});

const holding = (...docs: VersionsOf[]): VersionsKept => ({
  bytes: 4096,
  most: 67_108_864,
  days: 5,
  docs,
});

const called = (cmd: string) => ipc.calls.filter((one) => one.cmd === cmd);

const mount = async () => {
  ipc.kept = { row: row(), paused: null, package: null } satisfies Kept;
  render(<PluginWindow id="acme.tidy" />);
  await waitFor(() => expect(document.querySelector("[data-plugin]")).not.toBeNull());
  await waitFor(() => expect(called("plugin_linked_approved").length).toBeGreaterThan(0));
};

const section = () => document.querySelector<HTMLElement>("[data-versions]");
const items = () => Array.from(document.querySelectorAll<HTMLElement>("[data-versions] li"));
const button = (name: string) => screen.getByRole("button", { name });
const takeOut = (title: string) => button(`${t("pluginVersionsLetGo")}: ${title}`);

let asked: string[] = [];
let yes = true;

beforeEach(() => {
  adopt("en");
  flags.next = true;
  ipc.calls = [];
  ipc.versions = holding();
  ipc.refuse = false;
  asked = [];
  yes = true;
  asksSure((said) => {
    asked.push(said);
    return Promise.resolve(yes);
  });
});

afterEach(() => {
  asksSure(null);
  adopt("en");
});

describe("a plugin's own window, the versions it keeps", () => {
  it("shows no section when nothing is kept", async () => {
    await mount();
    await waitFor(() => expect(called("plugin_history_kept")).toHaveLength(1));

    expect(called("plugin_history_kept")[0]?.args).toEqual({ id: "acme.tidy" });
    expect(screen.queryByText(t("pluginVersions"))).toBeNull();
    expect(section()).toBeNull();
  });

  it("says the room, the days, the counts and what is kept on each change", async () => {
    ipc.versions = holding(
      doc("a"),
      doc("b", { title: null, versions: 1, named: 0, bytes: 10, each: true }),
      doc("c", { versions: 0, named: 0, bytes: 0, each: true }),
    );
    await mount();
    await screen.findByText(t("pluginVersions"));

    expect(section()?.textContent).toContain(
      `${fill("pluginVersionsRoom", weigh(4096), weigh(67_108_864))} ${perCount("pluginVersionsWhy", 5)}`,
    );
    const [first, second, third] = items().map((one) => one.textContent);
    expect(first).toContain(
      `Doc a${perCount("pluginVersionsMany", 2)} · ${perCount("pluginVersionsNamed", 1)} · ${weigh(2048)}`,
    );
    expect(first).not.toContain(t("pluginVersionsEach"));
    expect(second).toContain(
      `${t("untitledDoc")}${perCount("pluginVersionsMany", 1)} · ${weigh(10)} · ${t("pluginVersionsEach")}`,
    );
    expect(third).toBe(`Doc c${t("pluginVersionsEach")}`);
  });

  it("deletes one only after a yes, and looks again", async () => {
    ipc.versions = holding(doc("a"), doc("b"));
    await mount();
    await screen.findByText(t("pluginVersions"));
    const before = called("plugin_history_kept").length;

    yes = false;
    await userEvent.click(takeOut("Doc a"));
    expect(asked).toEqual([fill("pluginVersionsSure", "Doc a")]);
    expect(called("plugin_history_let_go")).toHaveLength(0);
    expect(items()).toHaveLength(2);

    yes = true;
    await userEvent.click(takeOut("Doc a"));

    await waitFor(() => expect(items()).toHaveLength(1));
    expect(called("plugin_history_let_go").map((one) => one.args)).toEqual([
      { id: "acme.tidy", doc: "a" },
    ]);
    expect(called("plugin_history_kept").length).toBeGreaterThan(before);
    expect(screen.getByText(t("pluginVersionsGone"))).toBeTruthy();
  });

  it("deletes all only after a yes, with no document", async () => {
    ipc.versions = holding(doc("a"), doc("b"));
    await mount();
    await screen.findByText(t("pluginVersions"));

    yes = false;
    await userEvent.click(button(t("pluginVersionsLetGoAll")));
    expect(asked).toEqual([t("pluginVersionsSureAll")]);
    expect(called("plugin_history_let_go")).toHaveLength(0);

    yes = true;
    await userEvent.click(button(t("pluginVersionsLetGoAll")));

    await waitFor(() => expect(section()).toBeNull());
    expect(called("plugin_history_let_go").map((one) => one.args)).toEqual([
      { id: "acme.tidy", doc: null },
    ]);
  });

  it("offers no delete where there is no version, nor delete all for one document", async () => {
    ipc.versions = holding(doc("a"), doc("c", { versions: 0, named: 0, bytes: 0, each: true }));
    await mount();
    await screen.findByText(t("pluginVersions"));

    expect(takeOut("Doc a")).toBeTruthy();
    expect(screen.queryByRole("button", { name: `${t("pluginVersionsLetGo")}: Doc c` })).toBeNull();
    expect(screen.queryByRole("button", { name: t("pluginVersionsLetGoAll") })).toBeNull();
  });

  it("tells a failure to delete and keeps the rows", async () => {
    ipc.versions = holding(doc("a"));
    ipc.refuse = true;
    await mount();
    await screen.findByText(t("pluginVersions"));

    await userEvent.click(takeOut("Doc a"));

    expect(await screen.findByRole("alert")).toBeTruthy();
    expect(screen.queryByText(t("pluginVersionsGone"))).toBeNull();
    expect(items()).toHaveLength(1);
  });

  it.each([
    [6, 0],
    [7, 1],
    [9, 3],
  ])("folds %i documents, leaving %i to show", async (all, more) => {
    ipc.versions = holding(...Array.from({ length: all }, (_, at) => doc(String(at))));
    await mount();
    await screen.findByText(t("pluginVersions"));
    expect(items()).toHaveLength(Math.min(all, 6));
    if (more === 0) {
      expect(screen.queryByRole("button", { name: perCount("pluginVersionsMore", 1) })).toBeNull();
      return;
    }

    await userEvent.click(button(perCount("pluginVersionsMore", more)));

    expect(items()).toHaveLength(all);
    expect(screen.queryByRole("button", { name: perCount("pluginVersionsMore", more) })).toBeNull();
  });

  it("has its texts in every language, with one and many", () => {
    const plain = [
      "pluginVersions",
      "pluginVersionsRoom",
      "pluginVersionsEach",
      "pluginVersionsLetGo",
      "pluginVersionsLetGoAll",
      "pluginVersionsSure",
      "pluginVersionsSureAll",
      "pluginVersionsGone",
    ];
    const counted = ["Why", "Many", "Named", "More"].flatMap((one) => [
      `pluginVersions${one}_one`,
      `pluginVersions${one}_other`,
    ]);

    for (const words of [es, en, fr] as Record<string, string>[])
      for (const key of [...plain, ...counted]) expect(words[key], key).toBeTruthy();
    for (const spoken of ["es", "en", "fr"] as const) {
      adopt(spoken);
      for (const key of [
        "pluginVersionsWhy",
        "pluginVersionsMany",
        "pluginVersionsNamed",
        "pluginVersionsMore",
      ] as const) {
        expect(perCount(key, 1)).toContain("1");
        expect(perCount(key, 3)).toContain("3");
        expect(perCount(key, 1)).not.toContain("{{");
      }
    }
  });

  it("asks for nothing with the flag off", async () => {
    flags.next = false;
    ipc.versions = holding(doc("a"));
    await mount();

    expect(called("plugin_history_kept")).toHaveLength(0);
    expect(section()).toBeNull();
  });
});
