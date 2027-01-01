import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../api/pluginMirrors", () => ({ pluginMirroredYes: vi.fn(), pluginUndoneYes: vi.fn() }));

import { type MirrorUndone, pluginUndoneYes } from "../api/pluginMirrors";
import { pluginCall } from "../api/plugins";
import { fill, perCount, t } from "../locales";
import { MIRROR_DROP, mirror } from "../plugins/calls/mirrors/mirror";
import { handOf } from "../plugins/kept/gesture";
import { forgetNoes } from "../plugins/kept/noes";
import type { Settled } from "../plugins/kept/types";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const yes = vi.mocked(pluginUndoneYes);
const plugin = { id: "acme", name: "Acme", granted: ["mirror.out"], hears: [] };
const DONE: Settled = { answer: "done", things: [], print: null, review: null };

const shown = (over: Partial<MirrorUndone> = {}): MirrorUndone => ({
  sheet: "sheet-1",
  whole: true,
  removes: false,
  halts: false,
  of: [],
  docs: 2,
  places: [{ title: "Notes", at: "C:/away/notes" }],
  goes: 0,
  pieces: 0,
  stays: 0,
  some: [],
  more: 0,
  ...over,
});

const ask = (args: unknown = { mirror: "notes" }, pressed = true) =>
  mirror(
    plugin as unknown as OpenPlugin,
    handOf(() => pressed),
    () => true,
  )[MIRROR_DROP].run(args) as Promise<Settled>;

const settle = () => act(() => vi.advanceTimersByTimeAsync(SETTLES_MS + 50));
const press = (name: string) => user.click(screen.getByRole("button", { name }));

let user: ReturnType<typeof userEvent.setup>;

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  forgetNoes();
  call.mockReset().mockResolvedValue(shown());
  yes.mockReset().mockResolvedValue(DONE);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

it("undoes nothing until the person says yes, and says that nothing is deleted", async () => {
  render(<PluginAsking />);
  const asked = ask();
  await settle();
  screen.getByRole("dialog", { name: fill("pluginUndoTitle", "Acme") });
  screen.getByText(t("pluginUndoStays"));
  expect(yes).not.toHaveBeenCalled();
  await press(t("pluginUndoYes"));
  expect(await asked).toEqual(DONE);
  expect(yes).toHaveBeenCalledWith("acme", "sheet-1");
});

it("names each file that goes, and says why another stays", async () => {
  call.mockResolvedValue(
    shown({
      whole: false,
      removes: true,
      of: [{ title: "Trip" }],
      goes: 1,
      stays: 1,
      some: [
        { title: "Trip", at: "C:/away/notes/Trip.md", part: null, stays: null, taken: "obeyed" },
        {
          title: "Trip",
          at: "C:/away/notes/Old.md",
          part: null,
          stays: "Somebody changed it.",
          taken: null,
        },
      ],
    }),
  );
  render(<PluginAsking />);
  const asked = ask({ mirror: "notes", of: { doc: "a" }, remove: true });
  await settle();
  screen.getByRole("dialog", { name: fill("pluginUndoFilesTitle", "Acme") });
  screen.getByText(perCount("pluginUndoTakes", 1));
  screen.getByText(new RegExp(t("pluginMirrorRemoves")));
  screen.getByText(perCount("pluginUndoLeaves", 1));
  screen.getByText(/Somebody changed it\./);
  screen.getByText(t("pluginMirrorObeyed"));
  screen.getByText(t("pluginUndoPaused"));
  expect(screen.queryByText(t("pluginUndoStays"))).toBeNull();
  await press(t("cancel"));
  expect(await asked).toEqual({ ...DONE, answer: "declined" });
  expect(yes).not.toHaveBeenCalled();
});

it("asks once for several things, and says how many, which and every file that goes", async () => {
  const file = (title: string) => ({
    title,
    at: `C:/away/notes/${title}.md`,
    part: null,
    stays: null,
    taken: null,
  });
  call.mockResolvedValue(
    shown({
      whole: false,
      removes: true,
      of: [{ title: "Trip" }, { title: "Plan" }],
      goes: 2,
      some: [file("Trip"), file("Plan")],
    }),
  );
  render(<PluginAsking />);
  const asked = ask({ mirror: "notes", of: [{ doc: "a" }, { doc: "b" }], remove: true });
  await settle();
  screen.getByText(`${perCount("pluginUndoSeveral", 2)} Trip, Plan`);
  screen.getByText(perCount("pluginUndoTakes", 2));
  expect(screen.getAllByText(new RegExp(t("pluginMirrorRemoves")))).toHaveLength(2);
  await press(t("pluginUndoFilesYes"));
  expect(await asked).toEqual(DONE);
  expect(yes).toHaveBeenCalledTimes(1);
});

it("says that a document that leaves a mirror keeps its file, and how it comes back", async () => {
  call.mockResolvedValue(shown({ whole: false, of: [{ title: "Trip" }] }));
  render(<PluginAsking />);
  const asked = ask({ mirror: "notes", of: { doc: "a" } });
  await settle();
  screen.getByRole("dialog", { name: fill("pluginUndoTitle", "Acme") });
  screen.getByText(t("pluginUndoStops"));
  screen.getByText(t("pluginUndoStays"));
  screen.getByText(fill("pluginUndoOne", "Trip"));
  screen.getByText(fill("pluginUndoLetBack", t("pluginMirrorsGoOn")));
  expect(screen.queryByText(t("pluginUndoNone"))).toBeNull();
  await press(t("pluginUndoYes"));
  expect(await asked).toEqual(DONE);
});

it("has no yes when one of several cannot go", async () => {
  const at = "C:/away/notes/Plan.md";
  const one = { title: "Plan", at, part: null, stays: "Somebody changed it.", taken: null };
  const of = [{ title: "Trip" }, { title: "Plan" }];
  call.mockResolvedValue(
    shown({ whole: false, removes: true, halts: true, of, stays: 1, some: [one] }),
  );
  render(<PluginAsking />);
  const asked = ask({ mirror: "notes", of: [{ doc: "a" }, { doc: "b" }], remove: true });
  await settle();
  screen.getByText(t("pluginUndoHalts"));
  screen.getByText(/Somebody changed it\./);
  expect(screen.queryByRole("button", { name: t("pluginUndoFilesYes") })).toBeNull();
  await press(t("close"));
  expect(await asked).toEqual({ ...DONE, answer: "declined" });
});

it("is refused with no press, and looks at nothing", async () => {
  await expect(ask({ mirror: "notes" }, false)).rejects.toMatchObject({ message: "denied" });
  expect(call).not.toHaveBeenCalled();
});

it.each(["undoneChanged", "stopped"] as const)(
  "tells the plugin that something changed while the person looked: %s",
  async (code) => {
    yes.mockRejectedValue({ code });
    render(<PluginAsking />);
    const asked = ask();
    const refused = expect(asked).rejects.toMatchObject({ code: "changed" });
    await settle();
    await press(t("pluginUndoYes"));
    expect((await screen.findByRole("alert")).textContent).toBe(t(code));
    await press(t("close"));
    await refused;
  },
);

it("says that only a piece of a file goes, and what comes of the file", async () => {
  const at = "C:/away/notes/settings.json";
  const one = { title: "Trip", at, part: "theme.dark", stays: null, taken: null };
  call.mockResolvedValue(shown({ removes: true, pieces: 1, some: [one] }));
  render(<PluginAsking />);
  const asked = ask({ mirror: "notes", remove: true });
  await settle();
  screen.getByText(perCount("pluginUndoPieces", 1));
  screen.getByText(new RegExp(fill("pluginUndoPiece", "theme.dark")));
  expect(screen.queryByText(t("pluginUndoNone"))).toBeNull();
  await press(t("cancel"));
  await asked;
});
