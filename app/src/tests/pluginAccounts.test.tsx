import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Asked, Kept } from "../api/pluginKeeping";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../api/pluginAccounts", () => ({
  pluginAccountOpen: vi.fn(),
  pluginAccountLeave: vi.fn(),
  pluginAccounts: vi.fn(),
  pluginAccountForget: vi.fn(),
}));

import {
  type AccountShown,
  pluginAccountLeave,
  pluginAccountOpen,
  pluginAccounts,
} from "../api/pluginAccounts";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import { handOf } from "../plugins/gesture";
import { reachSaid } from "../plugins/keeping";
import { network, SIGN_IN } from "../plugins/next/network";
import type { SignedIn } from "../plugins/next/types";
import { forgetNoes } from "../plugins/noes";
import PluginAccounts from "../ui/PluginAccounts";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const open = vi.mocked(pluginAccountOpen);
const leave = vi.mocked(pluginAccountLeave);
const kept = vi.mocked(pluginAccounts);

const plugin = { id: "acme", name: "Acme", granted: ["network.signIn"], hears: [] };
const shown = (over: Partial<AccountShown> = {}): AccountShown => ({
  sheet: "sheet-1",
  service: "files.com",
  sites: [{ host: "www.example.com", named: null, is: "same" }],
  scopes: ["files.read", "files.write"],
  asks: false,
  ...over,
});
const signed: SignedIn = { answer: "done", account: "files" };
const declined = { answer: "declined", account: null };

const ask = () =>
  network(
    plugin as unknown as OpenPlugin,
    handOf(() => true),
    () => true,
  )[SIGN_IN]?.run({}) as Promise<SignedIn>;

const settle = () => act(() => vi.advanceTimersByTimeAsync(SETTLES_MS + 50));
const button = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
const onScreen = () => screen.getByRole("dialog").textContent ?? "";

let user: ReturnType<typeof userEvent.setup>;

const pressable = (name: string) => waitFor(() => expect(button(name).disabled).toBe(false));

const press = async (name: string) => {
  await pressable(name);
  await user.click(button(name));
  await settle();
};

const asking = async () => {
  render(<PluginAsking />);
  const asked = ask();
  await settle();
  return { asked };
};

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  forgetNoes();
  call.mockReset().mockResolvedValue(shown());
  open.mockReset().mockResolvedValue(signed);
  leave.mockReset().mockResolvedValue(undefined);
  kept.mockReset();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("a plugin that asks to sign in to an account", () => {
  it("shows the service, where the key goes and what is asked of the service", async () => {
    call.mockResolvedValue(
      shown({
        sites: [
          { host: "www.example.com", named: null, is: "same" },
          { host: "xn--bcher-kva.example", named: "bücher.example", is: "same" },
        ],
      }),
    );
    const { asked } = await asking();
    expect(onScreen()).toContain(fill("pluginAccountTitle", "Acme"));
    expect(onScreen()).toContain("files.com");
    const [first, second] = screen.getAllByRole("listitem");
    expect(first?.textContent).toBe("www.example.com");
    expect(second?.textContent).toBe("xn--bcher-kva.example (bücher.example)");
    expect(onScreen()).toContain(t("pluginAccountScopes"));
    expect(onScreen()).toContain("files.read");
    expect(onScreen()).toContain("files.write");
    expect(open).not.toHaveBeenCalled();
    await press(t("pluginTargetsNo"));
    await asked;
  });

  it("warns of any other site and says which the service publishes", async () => {
    call.mockResolvedValue(
      shown({
        sites: [
          { host: "www.example.com", named: null, is: "same" },
          { host: "api.files.com", named: null, is: "published" },
          { host: "cdn.other.net", named: null, is: "other" },
        ],
        scopes: [],
      }),
    );
    const { asked } = await asking();
    const said = screen.getAllByRole("listitem").map((one) => one.textContent);
    expect(said).toEqual([
      "www.example.com",
      `api.files.com${t("pluginAccountPublished")}`,
      `cdn.other.net${t("pluginAccountOther")}`,
    ]);
    await press(t("pluginTargetsNo"));
    await asked;
  });

  it("has no heading for scopes when none are asked", async () => {
    call.mockResolvedValue(shown({ scopes: [] }));
    const { asked } = await asking();
    expect(onScreen()).toContain(t("pluginAccountSites"));
    expect(onScreen()).not.toContain(t("pluginAccountScopes"));
    await press(t("pluginTargetsNo"));
    await asked;
  });

  it("says it will not ask again, unless Tisty asks for each thing the plugin sends", async () => {
    for (const asks of [false, true]) {
      call.mockResolvedValue(shown({ asks }));
      const { asked } = await asking();
      expect(onScreen().includes(t("pluginAccountPowers"))).toBe(!asks);
      expect(onScreen().includes(t("pluginAccountPowersAsked"))).toBe(asks);
      await press(t("pluginTargetsNo"));
      await asked;
      cleanup();
    }
  });

  it("cannot open the browser the instant the question appears", async () => {
    render(<PluginAsking />);
    const asked = ask();
    const go = await screen.findByRole<HTMLButtonElement>("button", {
      name: t("pluginAccountYes"),
    });
    expect(go.disabled).toBe(true);
    await user.click(go);
    expect(open).not.toHaveBeenCalled();
    await press(t("pluginAccountYes"));
    expect(await asked).toEqual(signed);
  });

  it("waits while the browser is open and can be given up", async () => {
    let end: (said: SignedIn) => void = () => undefined;
    open.mockReturnValue(new Promise<SignedIn>((done) => (end = done)));
    const { asked } = await asking();
    await press(t("pluginAccountYes"));
    expect(open).toHaveBeenCalledExactlyOnceWith("acme", "sheet-1");
    expect(within(screen.getByRole("dialog")).getByRole("status").textContent).toBe(
      t("pluginAccountWaiting"),
    );
    expect(screen.queryByRole("button", { name: t("pluginAccountYes") })).toBeNull();
    expect(leave).not.toHaveBeenCalled();
    await press(t("pluginAccountLeave"));
    expect(leave).toHaveBeenCalledExactlyOnceWith("acme", "sheet-1");
    await act(async () => end({ answer: "declined", account: null }));
    expect(await asked).toEqual(declined);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("tells the plugin it was declined and opens nothing when the person says no", async () => {
    const { asked } = await asking();
    await press(t("pluginTargetsNo"));
    expect(await asked).toEqual(declined);
    expect(open).not.toHaveBeenCalled();
  });

  it("gives the plugin the name of the account once signed in", async () => {
    const { asked } = await asking();
    await press(t("pluginAccountYes"));
    expect(await asked).toEqual({ answer: "done", account: "files" });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the question when signing in fails, and it can be tried again", async () => {
    open.mockRejectedValueOnce({ code: "accountFailed" });
    const { asked } = await asking();
    await press(t("pluginAccountYes"));
    expect(screen.getByRole("alert").textContent).toBe(t("accountFailed"));
    await press(t("pluginAccountYes"));
    expect(open).toHaveBeenCalledTimes(2);
    expect(await asked).toEqual(signed);
  });
});

describe("the accounts of a plugin, in Settings", () => {
  const settings = (onTake = vi.fn()) =>
    render(<PluginAccounts id="acme" kept={{} as Kept} working={false} onTake={onTake} />);

  it("lists each one with its sites and signs out of the one pressed", async () => {
    const files = {
      name: "files",
      service: "files.com",
      sites: ["api.files.com", "cdn.files.com"],
    };
    const mail = { name: "mail", service: "mail.example", sites: ["mail.example"] };
    kept.mockResolvedValue([files, mail]);
    const take = vi.fn();
    settings(take);
    const rows = await screen.findAllByRole("listitem");
    expect(rows).toHaveLength(2);
    expect(rows[0]?.textContent).toContain("files.com");
    expect(rows[0]?.textContent).toContain("api.files.com, cdn.files.com");
    expect(rows[1]?.textContent).toContain("mail.example");
    await user.click(button(`${t("pluginAccountsTake")}: mail.example`));
    expect(kept).toHaveBeenCalledExactlyOnceWith("acme");
    expect(take).toHaveBeenCalledExactlyOnceWith(mail);
  });

  it("draws nothing with none", async () => {
    kept.mockResolvedValue([]);
    const { container } = settings();
    await settle();
    expect(kept).toHaveBeenCalled();
    expect(container.innerHTML).toBe("");
  });

  it("says so when they cannot be read", async () => {
    kept.mockRejectedValue(new Error("torn"));
    settings();
    expect((await screen.findByRole("alert")).textContent).toBe(t("pluginAccountsTrouble"));
  });
});

describe("where the key of an account goes, as a permission says it", () => {
  it("names each host once and no path", () => {
    const said = reachSaid({
      id: "network.signIn",
      reach: {
        hosts: [
          "https://www.example.com/authorize https://api.files.com/token api.files.com cdn.files.com",
        ],
      },
    } as unknown as Asked);
    expect(said).toBe(fill("pluginAccountsOf", "www.example.com, api.files.com, cdn.files.com"));
  });
});
