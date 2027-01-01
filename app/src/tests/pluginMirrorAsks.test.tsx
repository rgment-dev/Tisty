import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { MirrorLeeway } from "../api/pluginMirrors";
import { adopt, fill, t } from "../locales";
import PluginMirrorAsks from "../ui/PluginMirrorAsks";

const ipc = vi.hoisted(() => ({ said: [] as unknown[], fails: false }));
vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args: object) => {
    ipc.said.push([cmd, args]);
    if (ipc.fails) throw { code: "unwritable" };
  },
}));

const user = userEvent.setup();
const both: MirrorLeeway = {
  asking: "each",
  offers: ["each", "first", "free"],
  lets: [
    { what: "sheet", on: true },
    { what: "plugin", on: false },
  ],
  elsewhere: false,
};
const shown = (leeway: MirrorLeeway) =>
  render(<PluginMirrorAsks id="acme" plugin="Acme" mirror="one" names="Notes" leeway={leeway} />);
const words = () => document.body.textContent ?? "";
const pick = (role: "radio" | "checkbox", name: string) =>
  user.click(screen.getByRole(role, { name, hidden: true }));

beforeEach(() => {
  adopt("es");
  ipc.said = [];
  ipc.fails = false;
});
afterEach(cleanup);

describe("how much a mirror asks, in the settings of its plugin", () => {
  it("says how much it asks now, and tells what the person chooses instead", async () => {
    shown(both);
    expect(document.querySelector("summary")?.textContent).toBe(t("pluginMirrorsAskEach"));
    await pick("radio", t("pluginMirrorsAskFree"));
    await pick("checkbox", fill("pluginMirrorsLetSheet", "Acme"));
    await pick("checkbox", fill("pluginMirrorsLetPlugin", "Acme"));
    expect(ipc.said).toEqual([
      ["plugin_mirror_asks", { id: "acme", mirror: "one", asking: "free" }],
      ["plugin_mirror_lets", { id: "acme", mirror: "one", what: "sheet", on: false }],
      ["plugin_mirror_lets", { id: "acme", mirror: "one", what: "plugin", on: true }],
    ]);
    expect(words()).toContain(t("pluginMirrorsAskAlways"));
  });

  it("chooses none for one that asks in one of its ways alone", () => {
    shown({ ...both, asking: null, elsewhere: true });
    expect(words()).toContain(t("pluginMirrorsAskElsewhere"));
    expect(document.querySelector("summary")?.textContent).toBe(t("pluginMirrorsAskSome"));
    const all = screen.getAllByRole<HTMLInputElement>("radio", { hidden: true });
    expect(all.map((one) => one.checked)).toEqual([false, false, false]);
  });

  it("offers nothing where there is nothing to choose", () => {
    shown({ asking: "free", offers: [], lets: [], elsewhere: false });
    expect(words()).toBe("");
  });

  it("stays as it was and says so when it could not be kept", async () => {
    ipc.fails = true;
    shown(both);
    await pick("radio", t("pluginMirrorsAskFree"));
    await act(async () => {});
    expect(screen.getByRole("alert", { hidden: true }).textContent).toBe(t("unwritable"));
    const kept = screen.getByRole<HTMLInputElement>("radio", {
      name: t("pluginMirrorsAskEach"),
      hidden: true,
    });
    expect(kept.checked).toBe(true);
  });
});
