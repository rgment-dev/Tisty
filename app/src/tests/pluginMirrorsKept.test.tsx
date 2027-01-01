import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept } from "../api/pluginKeeping";
import type { KeptMirror, MirrorKeeps } from "../api/pluginMirrors";
import { adopt, fill, perCount, t } from "../locales";
import type { PlaceState } from "../plugins/kept/types";
import PluginMirrorsKept from "../ui/PluginMirrorsKept";
import { SETTLES_MS } from "../ui/settled";
import { shownClash, shownYes } from "./clashShown";

const ipc = vi.hoisted(() => ({
  all: [] as unknown,
  stuck: null as { readonly why: string } | null,
  fails: false,
  heard: new Map<string, Set<() => void>>(),
  shown: {} as Record<string, unknown>,
  let: [] as string[],
  keys: [] as string[],
  says: true,
  placing: [] as unknown[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: { review?: string } = {}) => {
    const { review = "" } = args;
    if (cmd === "clash_shown")
      return ipc.shown[review]
        ? Promise.resolve(ipc.shown[review])
        : Promise.reject({ code: "clashGone" });
    if (cmd === "mirror_keys_ask") {
      ipc.keys.push(review);
      return Promise.resolve(ipc.says);
    }
    if (cmd === "waiting_let") {
      ipc.let.push(review);
      return Promise.resolve();
    }
    if (/^plugin_(mirror_place|mirror_not_here|placed_yes)$/.test(cmd)) {
      ipc.placing.push([cmd, args]);
      return Promise.resolve(cmd === "plugin_mirror_place" ? ipc.shown.places : null);
    }
    if (cmd === "plugin_mirrors_stuck") return Promise.resolve(ipc.stuck);
    return ipc.fails ? Promise.reject({ code: "unwritable" }) : Promise.resolve(ipc.all);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({
  listen: (name: string, then: () => void) => {
    const all = ipc.heard.get(name) ?? new Set();
    ipc.heard.set(name, all.add(then));
    return Promise.resolve(() => all.delete(then));
  },
}));

const keeps = (over: Partial<MirrorKeeps> = {}): MirrorKeeps => ({
  way: "both",
  of: {
    titles: ["Trip"],
    own: [],
    folder: null,
    under: null,
    kinds: [],
    tags: [],
    fields: {},
    madeHere: false,
    computers: false,
  },
  comes: false,
  new: false,
  docs: 1,
  places: [
    {
      place: "notes",
      chosen: {
        title: "Notes",
        at: "D:\\work\\out",
        state: "ready" as const,
        brings: true,
        endings: [],
      },
      notHere: false,
    },
  ],
  ...over,
});

const mirror = (over: Partial<KeptMirror> = {}): KeptMirror => ({
  mirror: "one",
  what: keeps(),
  said: "Both sides say the same.",
  waits: false,
  like: 1,
  files: 1,
  reviews: [],
  decides: false,
  letGo: 0,
  covered: 0,
  covers: [],
  paused: [],
  parts: [],
  leeway: null,
  ...over,
});

const user = userEvent.setup();
const paused = vi.fn();
const placed = vi.fn();
let row: Kept["row"];
const ready = { name: "Acme", standing: "ready" } as Kept["row"];
const shown = async (...all: KeptMirror[]) => {
  ipc.all = all;
  const acts = { working: false, onPause: paused, onPlaced: placed, onRemoved: () => {} };
  const kept: Kept = { row, paused: null, package: null };
  render(<PluginMirrorsKept id="acme" kept={kept} {...acts} />);
  await act(async () => {});
};
const words = () => document.body.textContent ?? "";
const press = (name: string) => user.click(screen.getByRole("button", { name }));

beforeEach(() => {
  adopt("es");
  ipc.all = [];
  ipc.stuck = null;
  ipc.fails = false;
  ipc.heard.clear();
  ipc.shown = {};
  ipc.let = [];
  ipc.placing = [];
  row = ready;
  placed.mockClear();
  paused.mockClear();
});
afterEach(cleanup);

describe("the folders a plugin keeps up to date, in its settings", () => {
  it("shows nothing of one that keeps none", async () => {
    await shown();
    expect(words()).toBe("");
  });

  it("says the folder, the way, the documents and how it stands", async () => {
    await shown(mirror());
    expect(words()).toContain("Notes");
    expect(words()).toContain("D:\\work\\out");
    expect(words()).toContain(t("pluginMirrorBoth"));
    expect(words()).toContain(`${perCount("pluginMirrorThese", 1)} Trip`);
    const stands = document.querySelector("[data-stands]");
    expect(stands?.textContent).toBe("Both sides say the same.");
    expect(stands?.className).not.toContain("amber");
  });

  const nowhere = (notHere: boolean) =>
    mirror({ what: keeps({ places: [{ place: "notes", chosen: null, notHere }] }) });

  it("asks where one goes on this computer, and takes a no for an answer", async () => {
    await shown(nowhere(false));
    expect(words()).toContain(t("pluginMirrorsWhere"));
    await press(`${t("pluginMirrorsLeaveOut")} notes`);
    const asked = { id: "acme", mirror: "one", place: "notes" };
    expect(ipc.placing).toEqual([["plugin_mirror_not_here", asked]]);
    expect(placed).toHaveBeenCalledTimes(1);
  });

  it("says what to do instead where the folder cannot be chosen from here", async () => {
    const places = [{ place: "notes", chosen: null, notHere: false }];
    await shown(mirror({ what: keeps({ way: "in", comes: true, places }) }));
    expect(words()).toContain(fill("pluginMirrorsChooseIts", "Acme"));
    expect(screen.queryByRole("button", { name: `${t("pluginMirrorsChoose")} notes` })).toBeNull();
    cleanup();

    row = { ...ready, turnedOff: true };
    await shown(nowhere(false));
    expect(words()).toContain(fill("pluginMirrorsChooseOn", "Acme"));
    expect(screen.queryByRole("button", { name: `${t("pluginMirrorsChoose")} notes` })).toBeNull();
    expect(
      screen.getByRole("button", { name: `${t("pluginMirrorsLeaveOut")} notes` }),
    ).toBeTruthy();
  });

  const offers = (over = {}) => {
    const offer = { ticket: "t1", title: "Notes", at: "D:\\notes", leads: null, there: true };
    ipc.shown.places = {
      sheet: "s1",
      kind: "folder",
      uses: ["out"],
      endings: [],
      once: false,
      again: null,
      alone: true,
      offers: [{ ...offer, distro: null }],
      stopped: [],
      held: false,
      whole: false,
      had: [],
      ...over,
    };
  };

  it("lets the person choose the folder of one they left out", async () => {
    offers();
    await shown(nowhere(true));
    expect(words()).toContain(t("pluginMirrorsNotHere"));
    expect(
      screen.queryByRole("button", { name: `${t("pluginMirrorsLeaveOut")} notes` }),
    ).toBeNull();
    await press(`${t("pluginMirrorsChoose")} notes`);
    await user.click(await screen.findByRole("checkbox"));
    const yes = screen.getByRole("button", { name: fill("pluginTargetsYes", "1") });
    await waitFor(() => expect(yes).toHaveProperty("disabled", false), {
      timeout: SETTLES_MS + 1000,
    });
    await user.click(yes);
    await waitFor(() => expect(placed).toHaveBeenCalledTimes(1));
    const said = { id: "acme", sheet: "s1", tickets: ["t1"] };
    expect(ipc.placing[1]).toEqual(["plugin_placed_yes", said]);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  const astray = (state: PlaceState, brings = true, comes = false) => {
    const chosen = { title: "Notes", at: "D:\\work\\out", state, brings, endings: [] };
    return mirror({ what: keeps({ comes, places: [{ place: "notes", chosen, notHere: false }] }) });
  };
  const again = () => `${t("pluginMirrorsChoose")} D:\\work\\out`;

  it("lets the person choose again a folder that is not where they said, and not one in a Linux that is off", async () => {
    offers({ again: { title: "Notes", at: "D:\\work\\out" } });
    await shown(astray("moved"));
    expect(words()).toContain("D:\\work\\out");
    expect(words()).toContain(t("pluginPlacedMoved"));
    expect(words()).not.toContain(t("pluginMirrorsWhere"));
    expect(words()).not.toContain(t("pluginMirrorsLeaveOut"));
    await press(again());
    expect(await screen.findByRole("dialog")).toBeTruthy();
    cleanup();

    await shown(astray("stopped"));
    expect(screen.queryByRole("button", { name: again() })).toBeNull();
  });

  it("sends to the plugin only when no files were let in from the lost folder", async () => {
    await shown(astray("missing", false, true));
    expect(words()).toContain(fill("pluginMirrorsChooseIts", "Acme"));
    expect(screen.queryByRole("button", { name: again() })).toBeNull();
    cleanup();

    await shown(astray("missing", true, true));
    expect(screen.getByRole("button", { name: again() })).toBeTruthy();
  });

  it("asks nothing when the folder came back meanwhile", async () => {
    offers({ whole: true });
    await shown(astray("missing"));
    await press(again());
    await waitFor(() => expect(placed).toHaveBeenCalledTimes(1));
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("tells two that nobody chose apart by what the plugin calls them, and never by a name Tisty made up", async () => {
    const made = "01jgh2v0q4m3n5p6r7s8t9vwxy";
    const places = ["drafts", made].map((place) => ({ place, chosen: null, notHere: false }));
    await shown(mirror({ what: keeps({ places }) }));
    expect(words()).toContain("drafts");
    expect(words()).not.toContain(made);
    const unchosen = t("pluginMirrorsUnchosen");
    const both = `drafts · ${unchosen}, ${unchosen}`;
    const pause = `${t("pluginMirrorsPause")}: ${both}`;
    expect(screen.getByRole("button", { name: pause })).toBeTruthy();
    expect(screen.getByRole("button", { name: `${t("pluginMirrorsChoose")} drafts` })).toBeTruthy();
  });

  it("names a few documents and counts the rest, and says every limit of a filter", async () => {
    const titles = ["a", "b", "c", "d", "e", null, "g"];
    const { of } = keeps();
    await shown(
      mirror({ what: keeps({ of: { ...of, titles } }) }),
      mirror({
        mirror: "two",
        what: keeps({ of: { ...of, titles: [], kinds: ["note"], madeHere: true }, docs: 12 }),
      }),
    );
    expect(words()).toContain("a, b, c, d, e y 2 más");
    expect(words()).toContain(perCount("pluginMirrorEvery", 12));
    expect(words()).toContain(
      `${fill("pluginMirrorKinds", "note")} · ${t("pluginMirrorMadeHere")}`,
    );
  });

  it("says that new files come in, and how many do not come back, only when it is so", async () => {
    const { of } = keeps();
    const folder = { ...of, titles: [], folder: { title: "Work" } };
    await shown(mirror({ what: keeps({ of: folder }) }));
    expect(words()).not.toContain(t("pluginMirrorNew"));
    expect(words()).not.toContain(perCount("pluginMirrorsLetGo", 0));
    cleanup();
    await shown(mirror({ what: keeps({ of: folder, new: true }), letGo: 2 }));
    screen.getByText(t("pluginMirrorNew"));
    screen.getByText(perCount("pluginMirrorsLetGo", 2));
  });

  it("gives no number of documents while they are not looked for", async () => {
    const { of } = keeps();
    await shown(mirror({ what: keeps({ of: { ...of, titles: [], tags: ["work"] }, docs: null }) }));
    expect(words()).toContain(`${t("pluginMirrorsEvery")} ${fill("pluginMirrorTags", "work")}`);
    expect(words()).not.toMatch(/Hoy hay/);
  });

  it("says that every file of its folder comes in, for one that brings them", async () => {
    const { of } = keeps();
    const what = { way: "in" as const, of: { ...of, titles: [] }, comes: true };
    await shown(mirror({ what: keeps({ ...what, docs: 3 }) }));
    screen.getByText(perCount("pluginMirrorComes", 3));
    expect(screen.queryByText(perCount("pluginMirrorEvery", 3))).toBeNull();
  });

  it("says which files of its folder come in when not all do", async () => {
    const chosen = {
      title: "Notes",
      at: "D:\\work\\out",
      state: "ready" as const,
      brings: true,
      endings: ["md", "txt"],
    };
    const places = [{ place: "notes", chosen, notHere: false }];
    await shown(mirror({ what: keeps({ way: "in", comes: true, docs: 3, places }) }));
    screen.getByText(fill("pluginPlacesEndings", ".md, .txt"));
  });

  it("tells how many files stand so when not all do", async () => {
    await shown(mirror({ waits: true, like: 3, files: 12, said: "El archivo ya no está." }));
    const stands = document.querySelector("[data-stands]");
    expect(stands?.textContent).toBe("3 de 12 archivos: El archivo ya no está.");
    expect(stands?.className).toContain("amber");
  });

  it("pauses one that goes, and lets go on one that is paused by whoever", async () => {
    await shown(mirror());
    await press("Pausar: Notes");
    expect(paused).toHaveBeenLastCalledWith({ mirror: "one" }, true);
    for (const by of ["person", "plugin"] as const) {
      cleanup();
      await shown(mirror({ paused: [by] }));
      expect(screen.queryByRole("button", { name: "Pausar: Notes" })).toBeNull();
      await press("Seguir: Notes");
      expect(paused).toHaveBeenLastCalledWith({ mirror: "one" }, false);
    }
  });

  it("tells what stands still apart, who said so, and lets each go on", async () => {
    const doc = { doc: "file-1", title: "Trip" };
    const parts = [
      { doc, place: null, by: ["person"] },
      { doc: null, place: "notes", by: ["plugin"] },
    ] as const;
    await shown(mirror({ parts }));
    expect(words()).toContain("Lo pausaste tú: Trip");
    expect(words()).toContain("Lo pausó el complemento: Notes");
    await press("Seguir: Trip");
    expect(paused).toHaveBeenLastCalledWith({ mirror: "one", doc: "file-1", place: null }, false);
    await press("Seguir: Notes");
    expect(paused).toHaveBeenLastCalledWith({ mirror: "one", doc: null, place: "notes" }, false);
    cleanup();
    await shown(mirror({ paused: ["person"], parts: [{ ...parts[0], by: ["person", "plugin"] }] }));
    expect(words()).toContain("En pausa por ti y por el complemento: Trip");
    expect(screen.queryByRole("button", { name: "Seguir: Trip" })).toBeNull();
    expect(screen.getByRole("button", { name: "Seguir: Notes" })).toBeTruthy();
  });

  it("offers nothing over one it does not understand", async () => {
    await shown(mirror({ what: null }));
    expect(words()).toContain(t("pluginMirrorsNewerOne"));
    expect(screen.queryByRole("button")).toBeNull();
  });

  it("says why none moves in the same place, and that they could not be read", async () => {
    ipc.stuck = { why: "unread" };
    ipc.fails = true;
    await shown();
    const told = await screen.findByRole("status");
    expect(within(told).getByText(t("pluginMirrorsUnread"))).toBeTruthy();
    expect(screen.getByRole("alert").textContent).toBe(t("pluginMirrorsKeptTrouble"));
  });

  it("looks again when the mirrors move", async () => {
    await shown(mirror());
    ipc.all = [mirror({ said: "Cambió aquí y en el archivo." })];
    act(() => {
      for (const then of ipc.heard.get("pluginMirrors") ?? []) then();
    });
    await waitFor(() => expect(words()).toContain("Cambió aquí y en el archivo."));
  });

  describe("what waits for the person", () => {
    const said = "Espera tu sí.";
    const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
    const waiting = (...reviews: string[]) =>
      mirror({ said, waits: true, decides: true, files: 3, like: reviews.length, reviews });
    const files = (count: number) => `${count} de 3 archivos: ${said} Notes`;
    const asked = () => screen.getByRole("dialog").textContent;

    it("is only words with nothing waiting", async () => {
      await shown(mirror({ waits: true }));
      expect(document.querySelector("[data-stands]")?.tagName).toBe("SPAN");
    });

    it("opens one after another with the keyboard, and passes over what one yes let go too", async () => {
      ipc.shown = {
        "o-1": shownYes({ review: "o-1", asks: "in", title: "Lisbon" }),
        "o-3": shownClash({ review: "o-3", title: "Oslo" }),
      };
      await shown(waiting("o-1", "o-2", "o-3"));
      const button = screen.getByRole("button", { name: `${said} Notes` });
      expect(button).toBe(document.querySelector("[data-stands]"));
      button.focus();
      await user.keyboard("{Enter}");
      expect(asked()).toContain("Lisbon");
      await settle();
      await press(t("yesBring"));
      expect(ipc.let).toEqual(["o-1"]);
      ipc.all = [waiting("o-3")];
      act(() => {
        for (const then of ipc.heard.get("pluginMirrors") ?? []) then();
      });
      await waitFor(() => expect(asked()).toContain("Oslo"));
    });

    it("goes on after the passwords the person decides on, and stops at the ones they close", async () => {
      ipc.shown = {
        "o-1": { review: "o-1", asks: "keys" },
        "o-3": shownYes({ review: "o-3", title: "Oslo" }),
      };
      await shown(waiting("o-1", "o-2", "o-3"));
      ipc.says = false;
      await press(files(3).replace("3 de 3 archivos: ", ""));
      expect(ipc.keys).toEqual(["o-1"]);
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(screen.queryByRole("alert")).toBeNull();
      cleanup();
      ipc.says = true;
      await shown(waiting("o-1", "o-2", "o-3"));
      await press(files(3).replace("3 de 3 archivos: ", ""));
      await waitFor(() => expect(asked()).toContain("Oslo"));
      cleanup();
      await shown(waiting("o-1", "o-2"));
      await press(files(2));
      expect(screen.queryByRole("alert")).toBeNull();
    });

    it("tells how many passwords came in covered, and lets the person say something else", async () => {
      ipc.shown = { "o-1": { review: "o-1", asks: "keys" } };
      ipc.keys = [];
      const words = perCount("pluginMirrorsCovered", 2);
      await shown(mirror({ covered: 2, covers: ["o-1"] }));
      await press(`${words} Notes`);
      expect(ipc.keys).toEqual(["o-1"]);
      cleanup();
      await shown(mirror({ covered: 2 }));
      expect(screen.getByText(words).tagName).toBe("SPAN");
    });

    it("begins the next time with the one not seen yet", async () => {
      ipc.shown = {
        "o-1": shownYes({ review: "o-1", title: "Lisbon" }),
        "o-2": shownYes({ review: "o-2", title: "Oslo" }),
      };
      await shown(waiting("o-1", "o-2"));
      await press(files(2));
      await press(t("agentHookNotNow"));
      expect(screen.queryByRole("dialog")).toBeNull();
      await press(files(2));
      expect(asked()).toContain("Oslo");
    });

    it("takes the one answered away while the next is read, and one read late opens nothing", async () => {
      ipc.shown = {
        "o-1": shownYes({ review: "o-1", asks: "in", title: "Lisbon" }),
        "o-3": shownYes({ review: "o-3", title: "Oslo" }),
      };
      await shown(waiting("o-1", "o-2", "o-3"));
      await press(`${said} Notes`);
      let late = (_: unknown) => {};
      ipc.shown["o-2"] = new Promise((then) => {
        late = then;
      });
      await settle();
      await press(t("yesBring"));
      expect(screen.queryByRole("dialog")).toBeNull();
      ipc.shown["o-2"] = shownYes({ review: "o-2", title: "Porto" });
      await press(`${said} Notes`);
      expect(asked()).toContain("Porto");
      await press(t("agentHookNotNow"));
      await act(async () => late(shownYes({ review: "o-2", title: "Porto" })));
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("leaves the window open when the mirrors can not be read again", async () => {
      ipc.shown = { "o-1": shownYes({ review: "o-1", title: "Lisbon" }) };
      await shown(waiting("o-1"));
      await press(files(1));
      ipc.fails = true;
      await act(async () => {
        for (const then of ipc.heard.get("pluginMirrors") ?? []) then();
      });
      expect(words()).toContain(t("pluginMirrorsKeptTrouble"));
      expect(asked()).toContain("Lisbon");
    });

    it("says why when none can be shown any more", async () => {
      await shown(waiting("o-1"));
      await press(files(1));
      expect(screen.getByRole("alert").textContent).toBe(t("clashGone"));
      expect(screen.queryByRole("dialog")).toBeNull();
    });

    it("is within reach when something else stands worse", async () => {
      ipc.shown = { "o-1": shownYes({ review: "o-1", title: "Lisbon" }) };
      await shown(mirror({ said: "Falta la carpeta.", waits: true, reviews: ["o-1"] }));
      expect(document.querySelector("[data-stands]")?.textContent).toBe("Falta la carpeta.");
      await press(`${perCount("pluginMirrorsDecide", 1)} Notes`);
      expect(asked()).toContain("Lisbon");
    });
  });
});

it("comes into sight, once, when a notice was about it", async () => {
  const seen = vi.spyOn(Element.prototype, "scrollIntoView").mockImplementation(() => {});
  ipc.all = [mirror(), mirror({ mirror: "two" })];
  const acts = { working: false, onPause: paused, onPlaced: placed, onRemoved: () => {} };
  const kept: Kept = { row, paused: null, package: null };
  const at = { mirror: "two" };
  const { rerender } = render(<PluginMirrorsKept id="acme" kept={kept} at={at} {...acts} />);
  await waitFor(() => expect(document.activeElement?.getAttribute("data-mirror")).toBe("two"));
  rerender(<PluginMirrorsKept id="acme" kept={{ ...kept }} at={at} {...acts} />);
  await act(async () => {});
  expect(seen).toHaveBeenCalledTimes(1);
  seen.mockRestore();
});
