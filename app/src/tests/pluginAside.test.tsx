import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import type { AsideKept, AsideLooked, AsideShown } from "../api/pluginAside";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import {
  aside,
  FILES_FORGET_ASIDE,
  FILES_PUT_BACK,
  FILES_SET_ASIDE,
} from "../plugins/calls/files/aside";
import { changedSaid } from "../plugins/calls/files/filesSaid";
import { callFinished } from "../plugins/door/methods";
import { handOf, oneGesture } from "../plugins/kept/gesture";
import { troubleOf } from "../plugins/kept/keeping";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import { asksSure } from "../sure";
import PluginAsides from "../ui/PluginAsides";
import PluginAsking from "../ui/PluginAsking";
import { type Said, useRemoving } from "../ui/PluginRemoving";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const ipc = vi.mocked(invoke);
const plugin = { id: "acme", name: "Acme", granted: ["mirror.obeyed"], hears: [] };
const TAKEN = { answer: "done", aside: "01A" };
const DECLINED = { answer: "declined", aside: null };
const LEFT = { answer: "declined", things: [], print: null, review: null };
const ARGS = { of: { place: "notes", file: "a.md" }, part: { kind: "line", at: "export" } };

const looked = (over: Partial<AsideLooked> = {}): AsideLooked => ({
  print: "print-1",
  at: "C:/away/notes/a.md",
  title: null,
  does: "asides",
  lines: [
    { side: "tisty", text: "export A=1" },
    { side: "same", text: "tail" },
  ],
  onlyEndings: false,
  endings: false,
  cut: false,
  ...over,
});
const shown = (over: Partial<AsideLooked> = {}): AsideShown => ({
  sheet: "sheet-1",
  looked: looked(over),
  done: null,
});

const ask = (
  name:
    | typeof FILES_SET_ASIDE
    | typeof FILES_PUT_BACK
    | typeof FILES_FORGET_ASIDE = FILES_SET_ASIDE,
  pressed = true,
  signal?: AbortSignal,
  hand = handOf(() => pressed),
) =>
  aside(plugin as unknown as OpenPlugin, hand, () => true)[name].run(
    name === FILES_SET_ASIDE ? ARGS : { aside: "01A" },
    signal,
  );

const settle = () => act(() => vi.advanceTimersByTimeAsync(SETTLES_MS + 50));
const press = (name: string) => user.click(screen.getByRole("button", { name }));

let user: ReturnType<typeof userEvent.setup>;

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  forgetNoes();
  call.mockReset().mockResolvedValue(shown());
  ipc.mockReset().mockResolvedValue(TAKEN);
});

afterEach(() => {
  cleanup();
  asksSure(null);
  vi.useRealTimers();
});

describe("a plugin that asks to take a piece out of a file", () => {
  it("shows the path, the change and where it goes, and writes nothing before the yes", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const dialog = screen.getByRole("dialog", { name: fill("pluginWriteAsidesTitle", "Acme") });
    expect(dialog.textContent).toContain("C:/away/notes/a.md");
    expect(dialog.textContent).toContain("export A=1");
    screen.getByText(t("pluginWriteAsidesWhy"));
    expect(ipc).not.toHaveBeenCalled();
    await press(t("pluginWriteYesAsides"));
    expect(await asked).toEqual(TAKEN);
    expect(ipc).toHaveBeenCalledWith("plugin_aside_yes", { id: "acme", sheet: "sheet-1" });
  });

  it.each([FILES_SET_ASIDE, FILES_PUT_BACK, FILES_FORGET_ASIDE] as const)(
    "is refused for %s before anything is looked at when the person pressed nothing",
    async (name) => {
      await expect(ask(name, false)).rejects.toMatchObject({ message: "denied" });
      expect(call).not.toHaveBeenCalled();
      expect(ipc).not.toHaveBeenCalled();
    },
  );

  it.each([
    [FILES_SET_ASIDE, DECLINED],
    [FILES_PUT_BACK, LEFT],
    [FILES_FORGET_ASIDE, LEFT],
  ] as const)(
    "answers %s as declined on a no, and stops asking after so many",
    async (name, no) => {
      render(<PluginAsking />);
      for (let n = 0; n < NOES_IN_A_ROW; n++) {
        call.mockResolvedValue(shown({ print: `print-${n}` }));
        const asked = ask(name);
        await settle();
        await press(t("pluginWriteNo"));
        expect(await asked).toEqual(no);
      }
      call.mockClear();
      expect(await ask(name)).toEqual(no);
      expect(call).not.toHaveBeenCalled();
      expect(ipc).not.toHaveBeenCalled();
    },
  );

  it("takes the click for one look, even when the file says it already", async () => {
    const gesture = oneGesture();
    gesture.made();
    call.mockResolvedValue({ sheet: "", looked: null, done: { ...LEFT, answer: "done" } });
    const back = () => ask(FILES_PUT_BACK, true, undefined, gesture);
    await expect(back()).resolves.toMatchObject({ answer: "done" });
    await expect(back()).rejects.toMatchObject({ message: "denied" });
    expect(call).toHaveBeenCalledOnce();
  });

  it("does not ask again for the very change the person said no to, and does for another", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await press(t("pluginWriteNo"));
    expect(await asked).toEqual(DECLINED);
    expect(await ask()).toEqual(DECLINED);
    expect(screen.queryByRole("dialog")).toBeNull();
    call.mockResolvedValue(shown({ print: "print-2" }));
    const other = ask();
    await settle();
    await press(t("pluginWriteYesAsides"));
    expect(await other).toEqual(TAKEN);
  });

  it.each([FILES_SET_ASIDE, FILES_PUT_BACK] as const)(
    "asks nothing for %s when there is nothing to ask",
    async (name) => {
      const done = { answer: "done", things: [], print: null, review: null };
      call.mockResolvedValue({ sheet: "", looked: null, done });
      render(<PluginAsking />);
      expect(await ask(name)).toEqual(done);
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(ipc).not.toHaveBeenCalled();
    },
  );

  it.each([
    ["gives", null],
    ["givesElsewhere", "pluginWriteGivesElsewhere"],
  ] as const)("asks to put it back as %s", async (does, note) => {
    call.mockResolvedValue(shown({ does }));
    render(<PluginAsking />);
    const asked = ask(FILES_PUT_BACK);
    await settle();
    screen.getByRole("dialog", { name: fill("pluginWriteGivesTitle", "Acme") });
    expect(screen.queryByText(t("pluginWriteGivesElsewhere")) !== null).toBe(note !== null);
    expect(screen.queryByText(t("pluginWriteAsidesWhy"))).toBeNull();
    await press(t("pluginWriteYesGives"));
    await asked;
    expect(ipc).toHaveBeenCalledWith("plugin_aside_yes", { id: "acme", sheet: "sheet-1" });
  });

  it("asks to keep a piece no more with its words alone, and promises no copy of it", async () => {
    const lines = [{ side: "tisty", text: "export A=1" }] as const;
    call.mockResolvedValue(shown({ does: "forgets", lines }));
    render(<PluginAsking />);
    const asked = ask(FILES_FORGET_ASIDE);
    await settle();
    const dialog = screen.getByRole("dialog", { name: fill("pluginWriteForgetsTitle", "Acme") });
    expect(dialog.textContent).toContain("export A=1");
    screen.getByText(t("pluginWriteForgetsWhy"));
    expect(screen.queryByText(t("pluginWriteKept"))).toBeNull();
    expect(dialog.textContent).not.toContain(t("pluginWriteAfter"));
    await press(t("pluginWriteYesForgets"));
    await asked;
    expect(ipc).toHaveBeenCalledWith("plugin_aside_yes", { id: "acme", sheet: "sheet-1" });
  });

  it.each([
    ["pieceChanged", "changed"],
    ["pieceFull", "full"],
    ["pieceAway", "missing"],
    ["pieceUnfit", "unfit"],
    ["pieceUnwritten", "failed"],
    ["stopped", "changed"],
  ] as const)("tells the person %s and the plugin %s", async (code, refusal) => {
    ipc.mockRejectedValue({ code });
    render(<PluginAsking />);
    const asked = ask();
    const refused = expect(asked).rejects.toMatchObject({ code: refusal });
    await settle();
    await press(t("pluginWriteYesAsides"));
    expect((await screen.findByRole("alert")).textContent).toBe(troubleOf({ code }));
    expect(screen.queryByRole("button", { name: t("pluginWriteYesAsides") })).toBeNull();
    await press(t("close"));
    await refused;
  });

  it("says declined when one could not be let go because the plugin changed", async () => {
    call.mockResolvedValue(shown({ does: "forgets" }));
    ipc.mockRejectedValue({ code: "stopped" });
    render(<PluginAsking />);
    const asked = ask(FILES_FORGET_ASIDE);
    await settle();
    await press(t("pluginWriteYesForgets"));
    await screen.findByRole("alert");
    await press(t("close"));
    expect(await asked).toMatchObject({ answer: "declined", things: [] });
  });

  it("says the date of each piece in the person's language", async () => {
    const one = { aside: "01A", asideAt: "2026-06-09T08:30:00Z", asideSaid: "" };
    call.mockResolvedValue({ items: [one], next: "01A" });
    expect(await callFinished("acme", "files.listAside", {})).toEqual({
      items: [{ ...one, asideSaid: changedSaid(one.asideAt) }],
      next: "01A",
    });
    expect(changedSaid(one.asideAt)).not.toBe("");
  });
});

const kept = (over: Partial<AsideKept> = {}): AsideKept => ({
  aside: "01A",
  plugin: "acme",
  at: "C:/away/notes/a.md",
  says: "export A=1",
  asideAt: "2026-06-09T08:30:00Z",
  ...over,
});

const answers = (by: Record<string, () => unknown>) =>
  ipc.mockImplementation(async (command: string) => by[command]?.());

describe("what was taken out, in Settings", () => {
  it("shows nothing when nothing is out", async () => {
    answers({ plugin_asides: () => [] });
    const { container } = render(<PluginAsides id="acme" />);
    await waitFor(() => expect(ipc).toHaveBeenCalledWith("plugin_asides", { id: "acme" }));
    await act(async () => {});
    expect(container.textContent).toBe("");
  });

  it.each([
    ["acme", "asides"],
    [null, "asidesGone"],
  ] as const)("lists those of %s under its own heading", async (id, heading) => {
    answers({ plugin_asides: () => [kept(), kept({ aside: "01B", says: null })] });
    const { container } = render(<PluginAsides id={id} />);
    await screen.findByText(t(heading));
    expect(ipc).toHaveBeenCalledWith("plugin_asides", { id });
    expect(container.querySelectorAll("li")).toHaveLength(2);
    expect(container.textContent).toContain("export A=1");
    expect(container.textContent).toContain(fill("asidesWhen", changedSaid(kept().asideAt) ?? ""));
  });

  it("says so when the list cannot be read", async () => {
    ipc.mockRejectedValue({ code: "pieceUnwritten" });
    render(<PluginAsides id="acme" />);
    expect((await screen.findByRole("alert")).textContent).toBe(t("asidesTrouble"));
  });

  it("gives one back over the change shown, and lists again", async () => {
    let out = [kept()];
    answers({
      plugin_asides: () => out,
      plugin_aside_look: () => looked({ does: "givesElsewhere" }),
      plugin_aside_back: () => {
        out = [];
      },
    });
    const { container } = render(<PluginAsides id="acme" />);
    await user.click(await screen.findByRole("button", { name: /a\.md/ }));
    screen.getByRole("dialog", { name: t("asidesBackTitle") });
    screen.getByText(t("pluginWriteGivesElsewhere"));
    expect(ipc).not.toHaveBeenCalledWith("plugin_aside_back", expect.anything());
    await press(t("pluginWriteYesGives"));
    await waitFor(() => expect(container.textContent).toBe(""));
    expect(ipc).toHaveBeenCalledWith("plugin_aside_look", { aside: "01A" });
    expect(ipc).toHaveBeenCalledWith("plugin_aside_back", { aside: "01A", print: "print-1" });
  });

  it("writes nothing when the person cancels", async () => {
    answers({ plugin_asides: () => [kept()], plugin_aside_look: () => looked({ does: "gives" }) });
    render(<PluginAsides id="acme" />);
    await user.click(await screen.findByRole("button", { name: /a\.md/ }));
    await press(t("cancel"));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(ipc).not.toHaveBeenCalledWith("plugin_aside_back", expect.anything());
  });

  it("says why it could not go back, and offers no second try on that change", async () => {
    answers({
      plugin_asides: () => [kept()],
      plugin_aside_look: () => looked({ does: "gives" }),
      plugin_aside_back: () => Promise.reject({ code: "pieceChanged" }),
    });
    render(<PluginAsides id="acme" />);
    await user.click(await screen.findByRole("button", { name: /a\.md/ }));
    await press(t("pluginWriteYesGives"));
    expect((await screen.findByRole("alert")).textContent).toBe(t("pieceChanged"));
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: t("pluginWriteYesGives") }).disabled,
    ).toBe(true);
  });

  it("lists again with no question when the file says it already", async () => {
    let out = [kept()];
    answers({
      plugin_asides: () => out,
      plugin_aside_look: () => {
        out = [];
        return null;
      },
    });
    const { container } = render(<PluginAsides id="acme" />);
    await user.click(await screen.findByRole("button", { name: /a\.md/ }));
    await waitFor(() => expect(container.textContent).toBe(""));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("says why a piece could not be looked at", async () => {
    answers({
      plugin_asides: () => [kept()],
      plugin_aside_look: () => Promise.reject({ code: "pieceAway" }),
    });
    render(<PluginAsides id="acme" />);
    await user.click(await screen.findByRole("button", { name: /a\.md/ }));
    expect((await screen.findByRole("alert")).textContent).toBe(t("pieceAway"));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

function Asker({ onSaid }: { onSaid: (said: Said | null) => void }) {
  const { ask: remove, dialog } = useRemoving();
  return (
    <>
      <button type="button" onClick={() => void remove(WHOM).then(onSaid)}>
        go
      </button>
      {dialog}
    </>
  );
}

const WHOM = { id: "acme", name: "Acme", back: false };
const data = (synced: number) => ({
  here: { keys: 0, bytes: 0 },
  synced: { keys: synced > 0 ? 1 : 0, bytes: synced },
  byHand: { keys: 0, bytes: 0 },
  taken: 0,
  most: 1024,
});

describe("removing a plugin that left something out", () => {
  it("says nothing of it with nothing out", async () => {
    const sure: string[] = [];
    asksSure(async (said) => {
      sure.push(said);
      return false;
    });
    answers({ plugin_data: () => data(0), plugin_asides: () => [] });
    render(<Asker onSaid={() => {}} />);
    await press("go");
    await waitFor(() => expect(sure).toHaveLength(1));
    expect(sure[0]).not.toContain(t("pluginRemoveAsides"));
  });

  it.each([0, 10])("says so in its own dialog, with %i bytes saved elsewhere", async (bytes) => {
    answers({ plugin_data: () => data(bytes), plugin_asides: () => [kept()] });
    render(<Asker onSaid={() => {}} />);
    await press("go");
    const dialog = await screen.findByRole("dialog", { name: fill("pluginRemoveTitle", "Acme") });
    expect(dialog.textContent).toContain(t("pluginRemoveAsides"));
  });
});
