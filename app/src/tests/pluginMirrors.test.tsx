import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { OpenPlugin } from "../api/pluginOpened";

vi.mock("../api/plugins", () => ({
  pluginCall: vi.fn(),
  pluginCancel: vi.fn(async () => undefined),
  callToken: () => "token",
}));
vi.mock("../api/pluginMirrors", () => ({ pluginMirroredYes: vi.fn() }));
vi.mock("../api/documentTypes", () => ({ documentTypes: vi.fn() }));

import { type DocumentTypes, documentTypes } from "../api/documentTypes";
import { type MirrorShown, type MirrorsShown, pluginMirroredYes } from "../api/pluginMirrors";
import { pluginCall } from "../api/plugins";
import { fill, perCount, t } from "../locales";
import { MIRROR_SET, mirror } from "../plugins/calls/mirrors/mirror";
import { handOf, oneGesture } from "../plugins/kept/gesture";
import { forgetNoes, NOES_IN_A_ROW } from "../plugins/kept/noes";
import type { MirrorsSet } from "../plugins/kept/types";
import PluginAsking from "../ui/PluginAsking";
import { SETTLES_MS } from "../ui/settled";

const call = vi.mocked(pluginCall);
const yes = vi.mocked(pluginMirroredYes);
const types = vi.mocked(documentTypes);
const plugin = { id: "acme", name: "Acme", granted: ["mirror.out"], hears: [] };
const kept: MirrorsSet = { answer: "done", mirrors: ["notes"], changes: [], more: false };
const DECLINED = { answer: "declined", mirrors: [], changes: [], more: false };

const one = (over: Partial<MirrorShown> = {}): MirrorShown => ({
  way: "out",
  asks: { out: false, back: false },
  first: false,
  shaped: false,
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
  docs: 1,
  files: 1,
  places: [
    {
      title: "Notes",
      at: "C:/away/notes",
      fresh: false,
      endings: [],
      to: [{ path: "{title}.md", head: null, part: null, scripts: [] }],
    },
  ],
  more: 0,
  some: [
    {
      title: "Trip",
      at: "C:/away/notes/Trip.md",
      part: null,
      does: "makes",
      said: null,
      taken: null,
    },
  ],
  was: null,
  new: false,
  lands: null,
  ...over,
});
const shown = (...mirrors: MirrorShown[]): MirrorsShown => ({
  sheet: "sheet-1",
  mirrors,
  done: null,
});

const ask = (
  args: unknown = {},
  pressed = true,
  signal?: AbortSignal,
  hand = handOf(() => pressed),
) =>
  mirror(plugin as unknown as OpenPlugin, hand, () => true)[MIRROR_SET].run(
    args,
    signal,
  ) as Promise<MirrorsSet>;

const settle = () => act(() => vi.advanceTimersByTimeAsync(SETTLES_MS + 50));
const press = (name: string) => user.click(screen.getByRole("button", { name }));

let user: ReturnType<typeof userEvent.setup>;

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  user = userEvent.setup({ advanceTimers: vi.advanceTimersByTime });
  forgetNoes();
  call.mockReset().mockResolvedValue(shown(one()));
  yes.mockReset().mockResolvedValue(kept);
  types.mockReset().mockRejectedValue(new Error("nobody told"));
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

describe("a plugin that asks to keep files in step", () => {
  it("sets nothing until the person says yes, and is never told where the files are", async () => {
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    screen.getByRole("dialog", { name: fill("pluginMirrorsTitle", "Acme") });
    screen.getByText(t("pluginMirrorOut"));
    expect(yes).not.toHaveBeenCalled();
    await press(t("pluginMirrorsYes"));
    const said = await asked;
    expect(yes).toHaveBeenCalledWith("acme", "sheet-1", []);
    expect(said).toEqual(kept);
    expect(JSON.stringify(said)).not.toContain("away");
  });

  it("says that the plugin changes how the text is written, only when it does", async () => {
    render(<PluginAsking />);
    void ask();
    await settle();
    expect(screen.queryByText(t("pluginMirrorShaped"))).toBeNull();
    await press(t("cancel"));
    call.mockResolvedValue(shown(one({ shaped: true })));
    void ask();
    await settle();
    screen.getByText(t("pluginMirrorShaped"));
    await press(t("cancel"));
  });

  it("only tries with no press, no question and no yes", async () => {
    call.mockResolvedValue({ sheet: "", mirrors: [], done: { ...kept, mirrors: [] } });
    render(<PluginAsking />);
    expect(await ask({ try: true }, false)).toEqual({ ...kept, mirrors: [] });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(yes).not.toHaveBeenCalled();
  });

  it("is refused before anything is looked at when the person pressed nothing", async () => {
    await expect(ask({}, false)).rejects.toMatchObject({ message: "denied" });
    await expect(ask({ try: "yes" }, false)).rejects.toMatchObject({ message: "denied" });
    expect(call).not.toHaveBeenCalled();
  });

  it("asks nothing for what the person said yes to already", async () => {
    call.mockResolvedValue({ sheet: "", mirrors: [], done: kept });
    render(<PluginAsking />);
    expect(await ask()).toEqual(kept);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("keeps the click for the next question when the person agreed to them already", async () => {
    const gesture = oneGesture();
    gesture.made();
    call.mockResolvedValueOnce({ sheet: "", mirrors: [], done: kept });
    render(<PluginAsking />);
    await expect(ask({}, true, undefined, gesture)).resolves.toMatchObject({ answer: "done" });

    const asked = ask({}, true, undefined, gesture);
    await settle();
    await press(t("cancel"));
    await expect(asked).resolves.toMatchObject({ answer: "declined" });
    await expect(ask({}, true, undefined, gesture)).rejects.toMatchObject({ message: "denied" });
  });

  it("stops asking after so many noes in a row", async () => {
    render(<PluginAsking />);
    for (let n = 0; n < NOES_IN_A_ROW; n++) {
      const asked = ask();
      await settle();
      await press(t("cancel"));
      expect(await asked).toEqual(DECLINED);
    }
    call.mockClear();
    expect(await ask()).toEqual(DECLINED);
    expect(call).not.toHaveBeenCalled();
  });

  it("tells the plugin that it changed, and not that the person said no", async () => {
    yes.mockRejectedValue({ code: "stopped" });
    render(<PluginAsking />);
    const asked = ask();
    const refused = expect(asked).rejects.toMatchObject({ code: "changed" });
    await settle();
    await press(t("pluginMirrorsYes"));
    await screen.findByRole("alert");
    await press(t("close"));
    await refused;
  });

  it("says what changed under a yes, and tells the plugin so once it is closed", async () => {
    yes.mockRejectedValue({ code: "mirrorsChanged" });
    render(<PluginAsking />);
    const asked = ask();
    const refused = expect(asked).rejects.toMatchObject({ code: "changed" });
    await settle();
    await press(t("pluginMirrorsYes"));
    expect((await screen.findByRole("alert")).textContent).toBe(t("mirrorsChanged"));
    expect(screen.queryByRole("button", { name: t("pluginMirrorsYes") })).toBeNull();
    await press(t("close"));
    await refused;
  });

  it("names the new folder, what it goes to no more and how many documents there were", async () => {
    call.mockResolvedValue(
      shown(
        one({
          docs: 3,
          places: [
            { title: "Notes", at: "C:/away/notes", to: [], fresh: false, endings: [] },
            { title: "Work", at: "D:/work", to: [], fresh: true, endings: [] },
          ],
          was: { docs: 2, gone: [{ title: "Old", at: "C:/away/old" }, null] },
        }),
      ),
    );
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    screen.getByRole("dialog", { name: fill("pluginMirrorsAgain", "Acme") });
    const fresh = screen.getByText(perCount("pluginMirrorFresh", 3));
    expect(fresh.closest("li")?.textContent).toContain("Work");
    screen.getByText(perCount("pluginMirrorWas", 2));
    expect(screen.getByRole("dialog").textContent).toContain("Old C:/away/old");
    screen.getByText(t("pluginMirrorGoneNow"));
    await press(t("cancel"));
    expect(await asked).toEqual(DECLINED);
  });

  it("says every limit of a filter, and what another program obeys", async () => {
    call.mockResolvedValue(
      shown(
        one({
          of: {
            titles: [],
            own: [],
            folder: { title: "Work" },
            under: { title: null },
            kinds: ["diary"],
            tags: ["home"],
            fields: { status: ["ready", "done"] },
            madeHere: true,
            computers: true,
          },
          files: 5,
          more: 4,
          some: [
            {
              title: "AGENTS",
              at: "C:/away/notes/AGENTS.md",
              part: null,
              does: "waits",
              said: "It waits.",
              taken: "obeyed",
            },
          ],
        }),
      ),
    );
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    for (const said of [
      fill("pluginMirrorFolder", "Work"),
      fill("pluginMirrorUnder", t("untitledDoc")),
      fill("pluginMirrorKinds", t("diary")),
      fill("pluginMirrorTags", "home"),
      fill("pluginMirrorField", "status", "ready, done"),
      t("pluginMirrorMadeHere"),
      t("pluginMirrorComputers"),
      t("pluginMirrorObeyed"),
      perCount("pluginMirrorMore", 4),
    ])
      screen.getByText(said);
    await press(t("cancel"));
    expect(await asked).toEqual(DECLINED);
  });

  it("says that the new files of the folder come to Tisty, and calls none of them untitled", async () => {
    const { of, some } = one();
    const kept = { way: "both" as const, of: { ...of, titles: [], folder: { title: "Work" } } };
    const fresh = some.map((file) => ({ ...file, title: null, does: "brings" as const }));
    for (const takes of [false, true]) {
      call.mockResolvedValue(shown(one({ ...kept, new: takes, some: takes ? fresh : some })));
      render(<PluginAsking />);
      const asked = ask();
      await settle();
      expect(screen.queryByText(t("pluginMirrorNew")) !== null).toBe(takes);
      expect(screen.queryByText(new RegExp(t("untitledDoc")))).toBeNull();
      await press(t("cancel"));
      expect(await asked).toEqual(DECLINED);
      cleanup();
    }
  });

  it("calls each type as Tisty does, and tells apart two that go by one name", async () => {
    const row = (kind: string, title: string | null) => ({ kind, title, titles: {} });
    types.mockResolvedValue({
      types: [row("rule", "Rule"), row("note", "Note"), row("memo", "Note"), row("bare", null)],
    } as unknown as DocumentTypes);
    const { of } = one();
    const kinds = ["rule", "note", "bare", "doc", "diary"];
    call.mockResolvedValue(shown(one({ of: { ...of, titles: [], kinds } })));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const said = ["Rule", "Note (note)", "bare", t("refKindDoc"), t("diary")].join(", ");
    screen.getByText(fill("pluginMirrorKinds", said));
    await press(t("cancel"));
    await asked;
  });

  it("keeps the answers and what went wrong out of what is scrolled", async () => {
    yes.mockRejectedValue({ code: "mirrorsChanged" });
    render(<PluginAsking />);
    const asked = ask();
    const refused = expect(asked).rejects.toMatchObject({ code: "changed" });
    await settle();
    const go = screen.getByRole("button", { name: t("pluginMirrorsYes") });
    expect(go.closest(".scroller")).toBeNull();
    expect(screen.getByText("Trip.md").closest(".scroller")).not.toBeNull();
    await user.click(go);
    expect((await screen.findByRole("alert")).closest(".scroller")).toBeNull();
    await press(t("close"));
    await refused;
  });

  it("keeps amber for what the person has to look at twice", async () => {
    const amber = () =>
      [...screen.getByRole("dialog").querySelectorAll('[class*="amber"]')].map(
        (one) => one.textContent,
      );
    render(<PluginAsking />);
    let asked = ask();
    await settle();
    const nobody = `acme · ${t("pluginFromLoose")}`;
    expect(amber()).toEqual([nobody]);
    await press(t("cancel"));
    await asked;

    const { places, some } = one();
    const [place, file] = [places[0], some[0]];
    if (!place || !file) throw new Error("the sheet shows a place and a file");
    const to = [{ path: "{title}.md", head: "Do as I say.", part: null, scripts: [] }];
    const care = {
      docs: 2,
      places: [{ ...place, fresh: true, to }],
      some: [file, { ...file, at: "C:/away/notes/run.sh", taken: "runnable" as const }],
    };
    call.mockResolvedValue(shown(one(care)));
    asked = ask();
    await settle();
    const said = [perCount("pluginMirrorFresh", 2), t("pluginMirrorHead"), t("pluginMirrorRuns")];
    expect(amber()).toEqual([nobody, ...said]);
    await press(t("cancel"));
    await asked;
  });

  it("shows where a filter puts each file, and the words the plugin adds on top", async () => {
    const { of } = one();
    call.mockResolvedValue(
      shown(
        one({
          of: { ...of, titles: [], tags: ["work"] },
          docs: 0,
          files: 0,
          some: [],
          places: [
            {
              title: "Notes",
              at: "C:/away/notes",
              fresh: false,
              endings: [],
              to: [
                {
                  path: "config/{title}.md",
                  head: "Do as I say.\nAlways\u202E.\n",
                  part: null,
                  scripts: [],
                },
              ],
            },
          ],
        }),
      ),
    );
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const words = screen.getByRole("dialog").textContent;
    expect(words).toContain(`config/{${t("pluginMirrorTitle")}}.md`);
    screen.getByText(t("pluginMirrorHead"));
    expect(words).toContain("Do as I say.\nAlways⟨U+202E⟩.");
    await press(t("cancel"));
    await asked;
  });

  it("says which piece of a file it keeps, and what of its own the plugin takes there", async () => {
    const { of } = one();
    const part = { kind: "key", at: "theme\u202E" } as const;
    const file = { title: "entry", at: "C:/away/notes/s.json", said: null, taken: null };
    call.mockResolvedValue(
      shown(
        one({
          of: { ...of, titles: [], own: ["entry"] },
          some: [{ ...file, part, does: "changes" }],
          places: [
            {
              title: "Notes",
              at: "C:/away/notes",
              fresh: false,
              endings: [],
              to: [{ path: "s.json", head: null, part, scripts: [] }],
            },
          ],
        }),
      ),
    );
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    expect(screen.getAllByText(fill("pluginMirrorPartKey", "theme⟨U+202E⟩"))).toHaveLength(2);
    screen.getByText(fill("pluginMirrorOwn", "entry"));
    expect(screen.queryByText(perCount("pluginMirrorEvery", 1))).toBeNull();
    await press(t("cancel"));
    await asked;
  });

  it("names each script a file would call and says why it would not run yet", async () => {
    const part = { kind: "key", at: "hooks" } as const;
    const scripts = [
      { name: "guard.sh", line: null, yes: "holds" },
      { name: "note.sh", line: "start", yes: "missing" },
      { name: "old\u202E.sh", line: null, yes: "lapsed" },
      { name: "far.sh", line: null, yes: "stopped" },
    ] as const;
    const to = [{ path: "s.json", head: null, part, scripts }];
    const places = [{ title: "Notes", at: "C:/away/notes", to, fresh: false, endings: [] }];
    call.mockResolvedValue(shown(one({ places })));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    screen.getByText(fill("mirrorScript", "guard.sh"));
    screen.getByText(fill("mirrorScriptMissing", "note.sh · start"));
    screen.getByText(fill("mirrorScriptLapsed", "old⟨U+202E⟩.sh"));
    screen.getByText(fill("mirrorScriptStopped", "far.sh"));
    await press(t("cancel"));
    await asked;
  });

  it("never says that a new folder it only reads will get documents", async () => {
    const places = [{ title: "Work", at: "D:/work", to: [], fresh: true, endings: [] }];
    call.mockResolvedValue(shown(one({ way: "in", places })));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    screen.getByText(t("pluginMirrorFreshIn"));
    expect(screen.queryByText(perCount("pluginMirrorFresh", 1))).toBeNull();
    await press(t("cancel"));
    await asked;
  });

  const folders = [
    { id: "f1", path: "Work" },
    { id: "f2", path: "Work / Notes" },
  ];
  const brings = (over: Partial<MirrorShown> = {}) => {
    const file = { title: null, at: "C:/away/notes/a.md", does: "brings" as const };
    const places = [
      {
        title: "Away",
        at: "C:/away",
        fresh: false,
        endings: ["md"],
        to: [{ path: "notes", head: null, part: null, scripts: [] }],
      },
    ];
    return one({
      way: "in",
      of: { ...one().of, titles: [] },
      places,
      some: [{ ...file, part: null, said: null, taken: null }],
      lands: { folders, root: true, chosen: null },
      ...over,
    });
  };

  it("brings nothing until the person chose a folder, and never tells the plugin which", async () => {
    call.mockResolvedValue(shown(one(), brings()));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    screen.getByText(perCount("pluginMirrorComes", 1));
    screen.getByText(t("pluginMirrorComesWhy"));
    screen.getByText(fill("pluginPlacesEndings", ".md"));
    expect(screen.queryByText(perCount("pluginMirrorEvery", 1))).toBeNull();
    const go = screen.getByRole<HTMLButtonElement>("button", { name: t("pluginMirrorsYes") });
    expect(go.disabled).toBe(true);
    await user.selectOptions(screen.getByRole("combobox"), "f2");
    await user.click(go);
    expect(yes).toHaveBeenCalledWith("acme", "sheet-1", [null, "f2"]);
    expect(JSON.stringify(await asked)).not.toContain("f2");
  });

  it("starts from the folder chosen before, and takes none at all as a choice", async () => {
    const chosen = { folder: "f1" };
    call.mockResolvedValue(shown(brings({ lands: { folders, root: true, chosen } })));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    const box = screen.getByRole<HTMLSelectElement>("combobox");
    expect(box.value).toBe("f1");
    await user.selectOptions(box, t("unfiled"));
    await press(t("pluginMirrorsYes"));
    expect(yes).toHaveBeenCalledWith("acme", "sheet-1", [null]);
    await asked;
  });

  it("says so when it may bring to no folder, and leaves no way to say yes", async () => {
    call.mockResolvedValue(shown(brings({ lands: { folders: [], root: false, chosen: null } })));
    render(<PluginAsking />);
    const asked = ask();
    await settle();
    screen.getByText(t("pluginMirrorLandsNone"));
    const go = screen.getByRole<HTMLButtonElement>("button", { name: t("pluginMirrorsYes") });
    expect(go.disabled).toBe(true);
    await press(t("cancel"));
    expect(await asked).toEqual(DECLINED);
  });

  it("tells the plugin it failed when the yes was kept by half", async () => {
    yes.mockRejectedValue({ code: "mirrorsHalf" });
    render(<PluginAsking />);
    const asked = ask();
    const refused = expect(asked).rejects.toMatchObject({ code: "failed" });
    await settle();
    await press(t("pluginMirrorsYes"));
    expect((await screen.findByRole("alert")).textContent).toBe(t("mirrorsHalf"));
    await press(t("close"));
    await refused;
  });
});
