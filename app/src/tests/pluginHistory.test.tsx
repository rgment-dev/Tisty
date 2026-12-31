import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import en from "../../../locales/en/app/plugins.json";
import es from "../../../locales/es/app/plugins.json";
import fr from "../../../locales/fr/app/plugins.json";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  pluginHistoryYes: vi.fn(),
  callToken: () => "token",
}));
vi.mock("../plugins/kept/served", async (real) => ({
  ...(await real<typeof import("../plugins/kept/served")>()),
  DOORS: (await import("../plugins/kept/apiNext")).DOORS,
}));

import { pluginCall, pluginHistoryYes } from "../api/plugins";
import { fill, t } from "../locales";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes } from "../plugins/kept/noes";
import { nextMethods } from "../plugins/next";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const yes = vi.mocked(pluginHistoryYes);

const ARGS = { of: { doc: "doc-1", version: "v1" } };
const DONE = {
  answer: "done" as const,
  things: [{ doc: "doc-1" }],
  print: "after",
  review: null,
};
const DECLINED = { answer: "declined", things: [], print: null, review: null };

const looked = (over: Record<string, unknown> = {}) => ({
  kind: "ask",
  ticket: "print-of-now",
  print: "print-of-change",
  at: "",
  title: "Minutes",
  does: "returns",
  lines: [
    { side: "tisty", text: "words of now" },
    { side: "file", text: "words of then" },
  ],
  onlyEndings: false,
  endings: false,
  cut: false,
  ...over,
});

const plugin = (): OpenPlugin =>
  ({ id: "acme", name: "Acme", granted: ["history.restore"], hears: [] }) as unknown as OpenPlugin;

const methods = (allowed: () => boolean = () => true) =>
  nextMethods(plugin(), handOf(allowed), () => true);

const restore = (allowed?: () => boolean, signal?: AbortSignal) =>
  methods(allowed)["history.restore"].run(ARGS, signal);

const button = (word: Parameters<typeof t>[0]) => screen.getByRole("button", { name: t(word) });

const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));

async function answer(word: Parameters<typeof t>[0]) {
  await screen.findByRole("dialog");
  await settle();
  await userEvent.click(button(word));
}

beforeEach(() => {
  call.mockReset();
  yes.mockReset();
  forgetNoes();
});
afterEach(cleanup);

describe("the calls of the history", () => {
  it("open each by its permission, and comparing by none", () => {
    const all = methods();

    expect(all["history.get"].permission).toBe("history.read");
    expect(all["history.compare"]).toMatchObject({ permission: "", free: true });
    expect(all["history.restore"]).toMatchObject({
      permission: "history.restore",
      patient: true,
    });
  });
});

describe("a plugin takes a document back to an earlier version", () => {
  it("is refused without a click and asks Tisty nothing", async () => {
    render(<PluginAsking />);

    await expect(restore(() => false)).rejects.toMatchObject({ message: "denied" });

    expect(call).not.toHaveBeenCalled();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows the change and writes on the yes, naming what the document said then", async () => {
    render(<PluginAsking />);
    call.mockResolvedValue(looked());
    yes.mockResolvedValue(DONE);
    const answered = restore();

    const dialog = await screen.findByRole("dialog", {
      name: fill("pluginWriteReturnsTitle", "Acme"),
    });
    expect(dialog.textContent).toContain(fill("pluginWriteInto", "Minutes"));
    expect(dialog.textContent).toContain("words of now");
    expect(dialog.textContent).toContain("words of then");
    expect(yes).not.toHaveBeenCalled();
    await answer("pluginWriteYesReturns");

    await expect(answered).resolves.toStrictEqual(DONE);
    expect(call).toHaveBeenCalledExactlyOnceWith("acme", "history.restore", ARGS, "token");
    expect(yes).toHaveBeenCalledExactlyOnceWith("acme", ARGS, "print-of-now");
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows all of a text too long to compare and waits for its end", async () => {
    const watched: ((all: unknown[]) => void)[] = [];
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(tell: (all: unknown[]) => void) {
          watched.push(tell);
        }
        observe() {}
        disconnect() {}
      },
    );
    render(<PluginAsking />);
    call.mockResolvedValue(looked({ lines: [], cut: true, whole: "first line\nlast line" }));
    yes.mockResolvedValue(DONE);
    const answered = restore();

    const dialog = await screen.findByRole("dialog");
    expect(screen.getByRole("region", { name: t("agentChoiceWhole") }).textContent).toContain(
      "last line",
    );
    await settle();
    expect((button("pluginWriteYesReturns") as HTMLButtonElement).disabled).toBe(true);
    expect(dialog.textContent).toContain(t("pluginWriteWholeUnseen"));
    act(() => {
      for (const tell of watched) tell([{ isIntersecting: true, intersectionRatio: 1 }]);
    });
    await userEvent.click(button("pluginWriteYesReturns"));
    await expect(answered).resolves.toStrictEqual(DONE);
    vi.unstubAllGlobals();
  });

  it("answers declined to a no, and does not ask for that same change again", async () => {
    render(<PluginAsking />);
    call.mockResolvedValue(looked());
    const answered = restore();
    await answer("pluginWriteNo");
    await expect(answered).resolves.toStrictEqual(DECLINED);

    await expect(restore()).resolves.toStrictEqual(DECLINED);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(yes).not.toHaveBeenCalled();

    call.mockResolvedValue(looked({ print: "another-change" }));
    const next = restore();
    await answer("pluginWriteNo");
    await expect(next).resolves.toStrictEqual(DECLINED);
  });

  it.each([
    ["changed", "changed"],
    ["gone", "failed"],
  ])("tells a yes that came to %s as %s, and may be asked again", async (code, told) => {
    render(<PluginAsking />);
    call.mockResolvedValue(looked());
    yes.mockRejectedValue({ code });
    const answered = restore();
    const ended = expect(answered).rejects.toMatchObject({ message: told });
    await answer("pluginWriteYesReturns");
    await screen.findByRole("alert");
    await userEvent.click(button("close"));
    await ended;

    const again = restore();
    await answer("pluginWriteNo");
    await expect(again).resolves.toStrictEqual(DECLINED);
  });

  it("asks nothing when the document says that already", async () => {
    render(<PluginAsking />);
    call.mockResolvedValue({ said: DONE });

    await expect(restore()).resolves.toStrictEqual(DONE);

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(yes).not.toHaveBeenCalled();
  });

  it("is let go with its page, and nothing is written", async () => {
    render(<PluginAsking />);
    call.mockResolvedValue(looked());
    const gone = new AbortController();
    const answered = restore(undefined, gone.signal);
    await screen.findByRole("dialog");

    act(() => gone.abort());

    await expect(answered).resolves.toStrictEqual(DECLINED);
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(yes).not.toHaveBeenCalled();
  });
});

describe("the words of going back", () => {
  it.each(Object.entries({ en, es, fr }))("are there in %s", (_, words) => {
    const said = words as Record<string, string>;

    expect(said.pluginWriteReturnsTitle).toContain("{{name}}");
    expect(said.pluginWriteYesReturns).toBeTruthy();
  });
});
