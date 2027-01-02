import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept } from "../api/pluginKeeping";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../api/pluginGivenSites", () => ({
  pluginSiteLook: vi.fn(),
  pluginSiteYes: vi.fn(),
  pluginGivenSites: vi.fn(),
  pluginGivenSiteForget: vi.fn(),
}));

import {
  pluginGivenSites,
  pluginSiteLook,
  pluginSiteYes,
  type SiteLooked,
  type SiteShown,
} from "../api/pluginGivenSites";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import { ASK_SITE, network } from "../plugins/calls/network/network";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import type { SiteGiven } from "../plugins/kept/types";
import PluginAsking from "../ui/PluginAsking";
import PluginGivenSites from "../ui/PluginGivenSites";
import { markSaid } from "../ui/SiteAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const look = vi.mocked(pluginSiteLook);
const yes = vi.mocked(pluginSiteYes);
const kept = vi.mocked(pluginGivenSites);

const plugin = { id: "acme", name: "Acme", granted: ["network.local"], hears: [] };
const shown = (over: Partial<SiteShown> = {}): SiteShown => ({
  sheet: "sheet-1",
  address: "http://casa:8123/",
  why: "To read the house",
  had: null,
  asks: false,
  ...over,
});
const looked = (over: Partial<SiteLooked> = {}): SiteLooked => ({
  ticket: "ticket-1",
  address: "http://casa:8123/",
  site: "http://casa:8123",
  local: true,
  leads: [],
  certificate: null,
  silent: false,
  uncovered: false,
  ...over,
});
const given: SiteGiven = { answer: "done", address: "http://casa:8123/", local: true };
const declined = { answer: "declined", address: null, local: false };

const ask = (pressed = true) =>
  network(
    plugin as unknown as OpenPlugin,
    handOf(() => pressed),
    () => true,
  )[ASK_SITE]?.run({ why: "To read the house" }) as Promise<SiteGiven>;

const settle = () => act(() => vi.advanceTimersByTimeAsync(SETTLES_MS + 50));
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const field = () =>
  screen.getByRole<HTMLTextAreaElement>("textbox", { name: t("pluginSiteAddress") });
const onScreen = () => screen.getByRole("dialog").textContent ?? "";

let user: ReturnType<typeof userEvent.setup>;

const pressable = (name: string) => waitFor(() => expect(button(name).disabled).toBe(false));

const press = async (name: string) => {
  await pressable(name);
  await user.click(button(name));
  await settle();
};

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  forgetNoes();
  call.mockReset().mockResolvedValue(shown());
  look.mockReset().mockResolvedValue(looked());
  yes.mockReset().mockResolvedValue(given);
  kept.mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("a plugin that asks to connect to an address", () => {
  it("shows what it says it is for and the address it proposes, and looks at nothing yet", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    expect(onScreen()).toContain(fill("pluginSiteWhy", "To read the house"));
    expect(field().value).toBe("http://casa:8123/");
    expect(look).not.toHaveBeenCalled();
    expect(screen.queryByRole("button", { name: t("pluginSiteYes") })).toBeNull();
    await press(t("pluginTargetsNo"));
    await asked;
  });

  it("shows where the address leads and gives the plugin the answer once allowed", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginSiteLook"));
    expect(look).toHaveBeenCalledExactlyOnceWith("acme", "sheet-1", "http://casa:8123/");
    expect(onScreen()).toContain("http://casa:8123");
    expect(onScreen()).toContain(t("pluginSiteAtHome"));
    expect(onScreen()).not.toContain(t("pluginSiteOutside"));
    expect(onScreen()).not.toContain(t("pluginSiteSilent"));
    expect(onScreen()).not.toContain(t("pluginSiteLeads"));
    expect(onScreen()).not.toContain(t("pluginSiteCertificate"));
    expect(yes).not.toHaveBeenCalled();
    await press(t("pluginSiteYes"));
    expect(yes).toHaveBeenCalledExactlyOnceWith("acme", "sheet-1", "ticket-1");
    expect(await asked).toEqual(given);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows the addresses at home that a name leads to", async () => {
    look.mockResolvedValue(looked({ leads: ["192.168.1.5", "fd00::5"] }));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginSiteLook"));
    expect(onScreen()).toContain(t("pluginSiteLeads"));
    expect(onScreen()).toContain("192.168.1.5");
    expect(onScreen()).toContain("fd00::5");
    await press(t("pluginTargetsNo"));
    await asked;
  });

  it("cannot be allowed the instant the site it found appears", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await user.click(button(t("pluginSiteLook")));
    const allow = await screen.findByRole<HTMLButtonElement>("button", {
      name: t("pluginSiteYes"),
    });
    expect(allow.disabled).toBe(true);
    await user.click(allow);
    expect(yes).not.toHaveBeenCalled();
    await pressable(t("pluginSiteYes"));
    await user.click(allow);
    expect(await asked).toEqual(given);
  });

  const onceFound = async (over: Partial<SiteLooked>) => {
    look.mockResolvedValue(looked(over));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginSiteLook"));
    const said = onScreen();
    await press(t("pluginTargetsNo"));
    await asked;
    return said;
  };

  it("says when it is out on the internet", async () => {
    const said = await onceFound({ local: false });
    expect(said).toContain(t("pluginSiteOutside"));
    expect(said).not.toContain(t("pluginSiteAtHome"));
  });

  it("shows the mark of a certificate of its own, in pairs", async () => {
    const said = await onceFound({ certificate: "ab01cd" });
    expect(said).toContain(t("pluginSiteCertificate"));
    expect(said).toContain("AB:01:CD");
    expect(markSaid("ab01cd")).toBe("AB:01:CD");
  });

  it("says when it does not answer now", async () => {
    const said = await onceFound({ silent: true });
    expect(said).toContain(t("pluginSiteSilent"));
    expect(said).not.toContain(t("pluginSiteCertificate"));
  });

  it("says it will not ask again, unless Tisty asks for each thing the plugin sends", async () => {
    const unasked = await onceFound({});
    expect(unasked).toContain(t("pluginSitePowers"));
    expect(unasked).not.toContain(t("pluginSitePowersAsked"));
    cleanup();
    call.mockResolvedValue(shown({ asks: true }));
    const asked = await onceFound({});
    expect(asked).toContain(t("pluginSitePowersAsked"));
    expect(asked).not.toContain(t("pluginSitePowers"));
  });

  it("tells who is asked each time that looking the name up already shows it", async () => {
    for (const asks of [false, true]) {
      call.mockResolvedValue(shown({ asks }));
      render(<PluginAsking />);
      const asked = ask();
      await settle();
      expect(onScreen().includes(t("pluginSiteLookSeen"))).toBe(asks);
      expect(look).not.toHaveBeenCalled();
      await press(t("pluginTargetsNo"));
      await asked;
      cleanup();
    }
  });

  it("warns only when others could read what goes there", async () => {
    expect(await onceFound({})).not.toContain(t("pluginSiteUncovered"));
    cleanup();
    expect(await onceFound({ uncovered: true })).toContain(t("pluginSiteUncovered"));
  });

  it("tells the plugin it was declined when the person says not now", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginSiteLook"));
    await press(t("pluginTargetsNo"));
    expect(await asked).toEqual(declined);
    expect(yes).not.toHaveBeenCalled();
  });

  it("is refused and nothing is called when the person pressed nothing", async () => {
    render(<PluginAsking />);
    await expect(ask(false)).rejects.toMatchObject({ message: "denied" });
    expect(call).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("stops asking after some noes in a row", async () => {
    render(<PluginAsking />);
    for (let n = 0; n < NOES_IN_A_ROW; n += 1) {
      const asked = ask();
      await settle();
      await press(t("pluginTargetsNo"));
      expect(await asked).toEqual(declined);
    }
    expect(await ask()).toEqual(declined);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(call).toHaveBeenCalledTimes(NOES_IN_A_ROW);
  });

  it("asks nothing when the person gave that site before", async () => {
    call.mockResolvedValue(shown({ had: given }));
    render(<PluginAsking />);
    expect(await ask()).toEqual(given);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("says why an address cannot be used and lets the person correct it", async () => {
    look.mockRejectedValueOnce({ code: "siteNotSecure" });
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginSiteLook"));
    expect(screen.getByRole("alert").textContent).toBe(t("siteNotSecure"));
    await user.clear(field());
    await user.type(field(), "https://example.com");
    await settle();
    await press(t("pluginSiteLook"));
    expect(look).toHaveBeenLastCalledWith("acme", "sheet-1", "https://example.com");
    expect(screen.queryByRole("alert")).toBeNull();
    await press(t("pluginSiteYes"));
    expect((await asked).answer).toBe("done");
  });

  it("goes back to change the address, and a yes names the last one looked at", async () => {
    look.mockResolvedValueOnce(looked()).mockResolvedValueOnce(looked({ ticket: "ticket-2" }));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginSiteLook"));
    await press(t("pluginSiteChange"));
    expect(field().value).toBe("http://casa:8123/");
    expect(screen.queryByRole("button", { name: t("pluginSiteYes") })).toBeNull();
    await press(t("pluginSiteLook"));
    await press(t("pluginSiteYes"));
    expect(yes).toHaveBeenCalledExactlyOnceWith("acme", "sheet-1", "ticket-2");
    await asked;
  });

  it("tells the plugin that it changed under a yes, and leaves only to close", async () => {
    yes.mockRejectedValueOnce({ code: "stopped" });
    render(<PluginAsking />);
    const refused = expect(ask()).rejects.toMatchObject({ code: "changed" });
    await settle();
    await press(t("pluginSiteLook"));
    await press(t("pluginSiteYes"));
    expect(screen.getByRole("alert").textContent).toBe(t("stopped"));
    for (const name of ["pluginSiteYes", "pluginSiteChange"] as const)
      expect(screen.queryByRole("button", { name: t(name) })).toBeNull();
    await press(t("close"));
    await refused;
  });

  it("keeps the question when what they said could not be kept", async () => {
    yes.mockRejectedValueOnce({ code: "sitesFull" });
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginSiteLook"));
    await press(t("pluginSiteYes"));
    expect(screen.getByRole("alert").textContent).toBe(t("sitesFull"));
    await press(t("pluginSiteYes"));
    expect(await asked).toEqual(given);
  });
});

describe("the sites a plugin was given, in Settings", () => {
  const settings = (onTake = vi.fn()) =>
    render(<PluginGivenSites id="acme" kept={{} as Kept} working={false} onTake={onTake} />);

  it("lists each one and takes back the one pressed", async () => {
    kept.mockResolvedValue([
      { site: "http://casa:8123", local: true, certificate: null },
      { site: "https://example.com", local: false, certificate: null },
    ]);
    const take = vi.fn();
    settings(take);
    expect(await screen.findAllByRole("listitem")).toHaveLength(2);
    expect(screen.getAllByText(t("pluginGivenSitesAtHome"))).toHaveLength(1);
    await user.click(button(`${t("pluginApprovedTake")}: https://example.com`));
    expect(kept).toHaveBeenCalledExactlyOnceWith("acme");
    expect(take).toHaveBeenCalledExactlyOnceWith("https://example.com");
  });

  it("says nothing with none", async () => {
    kept.mockResolvedValue([]);
    const { container } = settings();
    await settle();
    expect(container.textContent).toBe("");
  });

  it("says so when they cannot be read, and not that there are none", async () => {
    kept.mockRejectedValue(new Error("torn"));
    settings();
    expect((await screen.findByRole("alert")).textContent).toBe(t("pluginGivenSitesTrouble"));
  });
});
