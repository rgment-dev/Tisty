import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept } from "../api/pluginKeeping";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../api/pluginPlaces", () => ({
  pluginPlacedPick: vi.fn(),
  pluginPlacedYes: vi.fn(),
  pluginPlaced: vi.fn(),
  pluginPlacedPageGone: vi.fn(async () => undefined),
}));

import {
  type PlacesShown,
  pluginPlaced,
  pluginPlacedPageGone,
  pluginPlacedPick,
  pluginPlacedYes,
} from "../api/pluginPlaces";
import { pluginCall } from "../api/plugins";
import { fill, t } from "../locales";
import { fileDrawn } from "../plugins/calls/blocks/pictured";
import { files, PLACES_ASK } from "../plugins/calls/files/files";
import { handOf, oneGesture } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import { pageGone } from "../plugins/kept/placesOnce";
import type { PlaceCard, PlaceState, PlacesChosen, PlaceUse } from "../plugins/kept/types";
import PluginAsking from "../ui/PluginAsking";
import PluginPlaced from "../ui/PluginPlaced";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const pick = vi.mocked(pluginPlacedPick);
const yes = vi.mocked(pluginPlacedYes);

const plugin = { id: "acme", name: "Acme", granted: ["files.read"], hears: [] };
const offer = (name: string, over = {}) => ({
  ticket: `ticket-${name}`,
  title: name,
  at: `C:/Users/me/${name}`,
  leads: null,
  there: true,
  distro: null,
  ...over,
});
const card = (place: string): PlaceCard => ({
  place,
  title: place,
  kind: "folder",
  uses: ["read"],
  once: false,
  state: "ready",
  suggested: place,
  distro: null,
});
const shown = (over: Partial<PlacesShown> = {}): PlacesShown => ({
  sheet: "sheet-1",
  kind: "folder",
  uses: ["read"],
  endings: [],
  once: false,
  again: null,
  alone: false,
  offers: [offer("notes"), offer("later", { there: false })],
  stopped: [],
  held: false,
  whole: false,
  had: [],
  ...over,
});

const ask = (signal?: AbortSignal, pressed = true, hand = handOf(() => pressed)) =>
  files(fileDrawn)(plugin as unknown as OpenPlugin, hand, () => true)[PLACES_ASK].run(
    {},
    signal,
  ) as Promise<PlacesChosen>;

const settle = () => act(() => vi.advanceTimersByTimeAsync(SETTLES_MS + 50));
const box = (name: string) =>
  screen.getByRole<HTMLInputElement>("checkbox", { name: new RegExp(name) });
const found = (name: string) =>
  screen.findByRole<HTMLInputElement>("checkbox", { name: new RegExp(name) });
const allow = (n: number) =>
  screen.getByRole<HTMLButtonElement>("button", { name: fill("pluginTargetsYes", String(n)) });

let user: ReturnType<typeof userEvent.setup>;

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  forgetNoes();
  call.mockReset().mockResolvedValue(shown());
  pick.mockReset();
  yes.mockReset().mockResolvedValue([card("notes")]);
  vi.mocked(pluginPlacedPageGone).mockClear();
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("a plugin that asks for a place", () => {
  it("says which files come from a folder, and nothing of it when all do", async () => {
    render(<PluginAsking />);
    call.mockResolvedValue(shown({ uses: ["read", "in"], endings: ["md", "txt"] }));
    const asked = ask();
    const brings = await screen.findByText(new RegExp(t("pluginPlacesInFolder")));
    expect(brings.textContent).toContain(fill("pluginPlacesEndings", ".md, .txt"));
    expect(screen.getByText(t("pluginPlacesReadFolder")).textContent).not.toContain(".md");
    await settle();
    await user.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
    await asked;
  });

  it("gets only what the person marked, and never where it is", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    expect(box("notes").checked).toBe(false);
    expect(allow(0).disabled).toBe(true);
    screen.getByText(t("pluginPlacesReadFolder"));
    screen.getByText(t("pluginPlacesLater"));
    await user.click(box("notes"));
    await user.click(allow(1));
    const said = await asked;
    expect(yes).toHaveBeenCalledWith("acme", "sheet-1", ["ticket-notes"]);
    expect(said).toEqual({ answer: "done", items: [card("notes")] });
    expect(JSON.stringify(said)).not.toContain("Users");
  });

  it("is told that it changed under a yes, and the person can only close", async () => {
    yes.mockRejectedValueOnce({ code: "stopped" });
    render(<PluginAsking />);
    const refused = expect(ask()).rejects.toMatchObject({ code: "changed" });
    await settle();
    await user.click(box("notes"));
    await user.click(allow(1));
    expect((await screen.findByRole("alert")).textContent).toBe(t("stopped"));
    expect(screen.queryByRole("button", { name: fill("pluginTargetsYes", "1") })).toBeNull();
    expect(box("notes").disabled).toBe(true);
    await user.click(screen.getByRole("button", { name: t("close") }));
    await refused;
  });

  it("says why a yes failed, and not what went wrong with a look before it", async () => {
    pick.mockRejectedValueOnce({ code: "placeShut" });
    yes.mockRejectedValueOnce({ code: "stopped" });
    render(<PluginAsking />);
    const refused = expect(ask()).rejects.toMatchObject({ code: "changed" });
    await settle();
    await user.click(screen.getByRole("button", { name: t("pluginPlacesLookFolder") }));
    expect((await screen.findByRole("alert")).textContent).toBe(t("placeShut"));
    await user.click(box("notes"));
    await user.click(allow(1));
    expect((await screen.findByRole("alert")).textContent).toBe(t("stopped"));
    await user.click(screen.getByRole("button", { name: t("close") }));
    await refused;
  });

  it("asks nothing when it has all it asks for", async () => {
    call.mockResolvedValue(shown({ offers: [], whole: true, had: [card("notes")] }));
    render(<PluginAsking />);
    expect(await ask()).toEqual({ answer: "done", items: [card("notes")] });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the click for the next question when it had nothing to ask", async () => {
    const gesture = oneGesture();
    gesture.made();
    call.mockResolvedValueOnce(shown({ offers: [], whole: true, had: [card("notes")] }));
    render(<PluginAsking />);
    expect(await ask(undefined, true, gesture)).toMatchObject({ answer: "done" });

    const asked = ask(undefined, true, gesture);
    await settle();
    await user.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
    expect(await asked).toMatchObject({ answer: "declined" });
    await expect(ask(undefined, true, gesture)).rejects.toMatchObject({ message: "denied" });
  });

  it("is refused before anything is looked at when the person pressed nothing", async () => {
    await expect(ask(undefined, false)).rejects.toMatchObject({ message: "denied" });
    expect(call).not.toHaveBeenCalled();
  });

  it("asks though nothing was found, so that nobody learns it from the silence", async () => {
    call.mockResolvedValue(shown({ offers: [], had: [card("notes")] }));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await user.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
    expect(await asked).toEqual({ answer: "declined", items: [] });
  });

  it("marks what the person looked for, and says why one cannot be", async () => {
    call.mockResolvedValue(shown({ offers: [], stopped: ["Debian"] }));
    pick.mockRejectedValueOnce({ code: "placeShut" }).mockResolvedValueOnce([offer("mine")]);
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    screen.getByText(fill("pluginPlacesStopped", "Debian"));
    const look = screen.getByRole("button", { name: t("pluginPlacesLookFolder") });
    await user.click(look);
    expect((await screen.findByRole("alert")).textContent).toBe(t("placeShut"));
    await user.click(look);
    expect((await found("mine")).checked).toBe(true);
    expect(screen.queryByRole("alert")).toBeNull();
    await user.click(allow(1));
    await asked;
    expect(yes).toHaveBeenCalledWith("acme", "sheet-1", ["ticket-mine"]);
  });

  it("puts one place where the person says, and only one", async () => {
    call.mockResolvedValue(
      shown({ alone: true, again: { title: "Claude", at: "C:/Users/me/.claude" } }),
    );
    pick.mockResolvedValue([offer("mine")]);
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const sheet = screen.getByRole("dialog");
    expect(sheet.textContent).toContain(fill("pluginPlacesAgain", "Acme", "Claude"));
    expect(sheet.textContent).toContain("C:/Users/me/.claude");
    await user.click(box("notes"));
    await user.click(screen.getByRole("button", { name: t("pluginPlacesLookFolder") }));
    expect((await found("mine")).checked).toBe(true);
    expect(box("notes").checked).toBe(false);
    await user.click(allow(1));
    await asked;
    expect(yes).toHaveBeenCalledWith("acme", "sheet-1", ["ticket-mine"]);
  });

  it("puts in one folder a place this computer has yet to know", async () => {
    call.mockResolvedValue(shown({ alone: true, offers: [] }));
    pick.mockResolvedValueOnce([offer("first")]).mockResolvedValueOnce([offer("second")]);
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const look = screen.getByRole("button", { name: t("pluginPlacesLookFolder") });
    await user.click(look);
    await found("first");
    await user.click(look);
    expect((await found("second")).checked).toBe(true);
    expect(box("first").checked).toBe(false);
    await user.click(allow(1));
    await asked;
    expect(yes).toHaveBeenCalledWith("acme", "sheet-1", ["ticket-second"]);
  });

  it("says what a plugin calls a place always with where it is", async () => {
    const claude = offer("claude", { title: "Claude\u202e", at: "C:/Users/me/.claude" });
    call.mockResolvedValue(shown({ offers: [offer("notes"), claude] }));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const named = screen.getByText(/^Claude/);
    expect(named.textContent).not.toContain("\u202e");
    expect(named.closest("li")?.textContent).toContain("C:/Users/me/.claude");
    await user.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
    await asked;
  });

  it("says where the place it asks anew about is once, though it is offered below too", async () => {
    const at = "C:/Users/me/.claude";
    const claude = offer("claude", { title: "Claude", at });
    call.mockResolvedValue(
      shown({ alone: true, again: { title: "Claude", at }, offers: [claude] }),
    );
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    expect(screen.getByRole("dialog").textContent?.split(at)).toHaveLength(2);
    await user.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
    await asked;
  });

  it.each([
    ["another path", "C:/Users/me/notes"],
    ["lines of its own", "Notes\n\n\nC:/Users/me/notes"],
    ["text turned around", "Notes\u202e\u2066setoN"],
    ["a name without end", "Notes ".repeat(400)],
  ])("leaves the path whole and apart under a name that is %s", async (_, title) => {
    const at = "C:/Users/me/.ssh2";
    const odd = offer("odd", { title, at });
    call.mockResolvedValue(shown({ alone: true, again: { title, at }, offers: [odd] }));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const row = screen.getByRole("checkbox").closest("li");
    const paths = [...(row?.querySelectorAll(".font-mono") ?? [])];
    expect(paths.map((one) => one.textContent)).toEqual([at]);
    expect(paths[0]?.previousElementSibling?.className).toContain("block");
    expect(screen.getByRole("dialog").textContent).not.toMatch(/[\n\u202e\u2066]/);
    await user.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
    await asked;
  });

  it("stops asking after some noes in a row", async () => {
    render(<PluginAsking />);
    for (let n = 0; n < NOES_IN_A_ROW; n += 1) {
      const asked = ask();
      await settle();
      await user.click(screen.getByRole("button", { name: t("pluginTargetsNo") }));
      expect(await asked).toEqual({ answer: "declined", items: [] });
    }
    expect(await ask()).toEqual({ answer: "declined", items: [] });
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the question when what they said could not be kept", async () => {
    yes.mockRejectedValueOnce({ code: "placesFull" });
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    await user.click(box("notes"));
    await user.click(allow(1));
    expect((await screen.findByRole("alert")).textContent).toBe(t("placesFull"));
    await user.click(allow(1));
    expect((await asked).answer).toBe("done");
  });

  it("lets go of what was for once when its page goes, and only then", async () => {
    render(<PluginAsking />);
    pageGone("acme");
    expect(pluginPlacedPageGone).not.toHaveBeenCalled();
    call.mockResolvedValue(shown({ once: true }));
    const asked = ask();
    await settle();
    screen.getByText(t("pluginPlacesOnce"));
    await user.click(box("notes"));
    await user.click(allow(1));
    await asked;
    pageGone("acme");
    pageGone("acme");
    expect(pluginPlacedPageGone).toHaveBeenCalledTimes(1);
  });

  it("says that the page goes though the yes is still being kept", async () => {
    call.mockResolvedValue(shown({ once: true }));
    const page = new AbortController();
    yes.mockImplementation(async () => {
      page.abort();
      pageGone("acme");
      return [card("notes")];
    });
    render(<PluginAsking />);
    const asked = ask(page.signal);
    await settle();
    await user.click(box("notes"));
    await user.click(allow(1));
    await asked;
    expect(pluginPlacedPageGone).toHaveBeenCalledTimes(1);
  });
});

describe("the places of a plugin in Settings", () => {
  const stands = (state: PlaceState) => ({
    uses: ["read"] as PlaceUse[],
    endings: [],
    state,
    distro: null,
  });

  it("says so when they cannot be read, and not that there are none", async () => {
    vi.mocked(pluginPlaced).mockRejectedValue(new Error("torn"));
    render(<PluginPlaced id="acme" kept={{} as Kept} working={false} onTake={vi.fn()} />);
    expect((await screen.findByRole("alert")).textContent).toBe(t("pluginPlacedTrouble"));
  });

  it("says how each stands and gives it back", async () => {
    vi.mocked(pluginPlaced).mockResolvedValue([
      { place: "notes", title: "notes", at: "C:/Users/me/notes", ...stands("ready") },
      { place: "gone", title: "Archive", at: "D:/gone", ...stands("missing") },
    ]);
    const take = vi.fn();
    render(<PluginPlaced id="acme" kept={{} as Kept} working={false} onTake={take} />);
    expect(await screen.findAllByRole("listitem")).toHaveLength(2);
    expect(screen.queryByText("notes", { selector: "span" })).toBeNull();
    const named = screen.getByText("Archive").closest("li");
    expect(named?.textContent).toContain("D:/gone");
    screen.getByText(t("pluginPlacedMissing"));
    expect(screen.getAllByText(t("pluginPlacedRead"))).toHaveLength(2);
    await user.click(
      screen.getByRole("button", { name: `${t("pluginApprovedTake")}: C:/Users/me/notes` }),
    );
    expect(take).toHaveBeenCalledWith("notes");
  });
});
