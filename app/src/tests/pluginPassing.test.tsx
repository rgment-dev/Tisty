import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { PluginPassing as Passing, PassingReader } from "../api/pluginPassing";

vi.mock("../api/plugins", () => ({ pluginSend: vi.fn(), pluginSendAnswer: vi.fn() }));
vi.mock("../api/pluginPassing", () => ({
  pluginPassing: vi.fn(),
  pluginPassingAnswer: vi.fn(),
  pluginPassingKept: vi.fn(),
}));
const heard = vi.hoisted(() => new Map<string, Set<() => void>>());
vi.mock("../api/events", () => ({
  onTold: async (word: string, then: () => void) => {
    const all = heard.get(word) ?? new Set<() => void>();
    heard.set(word, all.add(then));
    return () => void all.delete(then);
  },
}));

import type { Kept } from "../api/pluginKeeping";
import { pluginPassing, pluginPassingAnswer, pluginPassingKept } from "../api/pluginPassing";
import { type PluginSend, pluginSend } from "../api/plugins";
import { adopt, fill, perCount, t } from "../locales";
import PluginPassing from "../ui/PluginPassing";
import PluginPassingKept from "../ui/PluginPassingKept";
import { SETTLES_MS } from "../ui/settled";

const read = vi.mocked(pluginPassing);
const answered = vi.mocked(pluginPassingAnswer);
const sends = vi.mocked(pluginSend);
const kept = vi.mocked(pluginPassingKept);

const reader = (over: Partial<PassingReader> = {}): PassingReader => ({
  name: "Acme",
  ways: [],
  sites: [],
  ...over,
});
const asking = (over: Partial<Passing> = {}): Passing => ({
  ticket: "one",
  plugin: { id: "acme", name: "Acme", provenance: "reviewed" },
  things: [{ title: "deploy/notes.md", keys: [{ named: "API_KEY", line: 812 }], more: 2 }],
  more: 0,
  toward: "read",
  words: ["covered", "leftOut", "asIs"],
  from: "folder",
  fromTitle: "Notes",
  readers: { own: reader(), others: {}, agents: false, travels: false },
  lasts: true,
  ...over,
});

let user: ReturnType<typeof userEvent.setup>;
const wait = (ms: number) => act(() => new Promise((done) => setTimeout(done, ms)));
const settle = () => wait(SETTLES_MS + 50);
const shown = async (one: Passing) => {
  read.mockResolvedValue(one);
  render(<PluginPassing />);
  await act(async () => undefined);
  await settle();
};
const words = () => screen.getByRole("dialog").textContent ?? "";
const choose = (label: string) => user.click(screen.getByRole("radio", { name: label }));
const go = (name: string) => screen.getByRole<HTMLButtonElement>("button", { name });
let reached: ((all: { isIntersecting: boolean; intersectionRatio: number }[]) => void)[] = [];
let inSight = true;
const REACHED = [{ isIntersecting: true, intersectionRatio: 1 }];
class Watching {
  constructor(private readonly then: (all: typeof REACHED) => void) {}
  observe() {
    reached.push(this.then);
    if (inSight) this.then(REACHED);
  }
  disconnect() {}
}
const press = (name: string) => user.click(screen.getByRole("button", { name }));
const lasting = () => screen.getByRole<HTMLInputElement>("checkbox");

beforeEach(() => {
  vi.spyOn(document, "hasFocus").mockReturnValue(true);
  user = userEvent.setup();
  vi.stubGlobal("IntersectionObserver", Watching);
  reached = [];
  inSight = true;
  read.mockReset().mockResolvedValue(null);
  sends.mockReset().mockResolvedValue(null);
  answered.mockReset().mockResolvedValue(undefined);
  kept.mockReset();
});

afterEach(() => {
  cleanup();
  heard.clear();
  vi.unstubAllGlobals();
  adopt("en");
  vi.restoreAllMocks();
});

describe("a plugin that reads something with a password in it", () => {
  it("is told by its name and its line, and covered is what goes unless the person says another", async () => {
    await shown(asking());
    expect(words()).toContain(perCount("pluginPassingTitle", 3, { name: "Acme" }));
    expect(words()).toContain(fill("pluginPassingFolder", "Notes"));
    expect(words()).toContain("deploy/notes.md");
    expect(words()).toContain(fill("pluginPassingKey", "API_KEY", "812"));
    expect(words()).toContain(t("pluginSendKeysWhy"));
    await press(t("pluginPassingGoCovered"));
    expect(answered).toHaveBeenCalledExactlyOnceWith("one", "covered", false);
  });

  it("closed with a key says nothing, whatever was chosen", async () => {
    await shown(asking());
    await choose(t("pluginPassingAsIs"));
    await user.click(lasting());
    await user.keyboard("{Escape}");
    expect(answered).toHaveBeenCalledExactlyOnceWith("one", null, false);
  });

  it("takes no answer meant for what was there before", async () => {
    read.mockResolvedValue(asking());
    render(<PluginPassing />);
    await wait(SETTLES_MS / 2);
    const go = screen.getByRole<HTMLButtonElement>("button", { name: t("pluginPassingGoCovered") });
    expect(go.disabled).toBe(true);
    await user.keyboard("{Escape}");
    expect(answered).not.toHaveBeenCalled();
  });

  it("goes on being so for what comes next when the person says it", async () => {
    await shown(asking());
    await choose(t("pluginPassingLeftOut"));
    await user.click(lasting());
    await press(t("pluginPassingGoLeftOut"));
    expect(answered).toHaveBeenCalledExactlyOnceWith("one", "leftOut", true);
  });

  it("names everybody who could read it and how each could take it away", async () => {
    await shown(
      asking({
        readers: {
          own: reader({ ways: ["talks", "sites"], sites: ["a.com", "b.com"] }),
          others: {
            board: reader({ name: "Board" }),
            web: reader({ name: "Web", ways: ["runs"] }),
          },
          agents: true,
          travels: true,
        },
        lasts: false,
      }),
    );
    const all = screen.getAllByRole("listitem").map((one) => one.textContent);
    const own = all.find((one) => one?.startsWith("Acme"));
    expect(own).toContain(t("pluginPassingTalks"));
    expect(own).toContain("a.com");
    expect(own).toContain("b.com");
    expect(all).toContain(`Board ${perCount("pluginPassingSendsNot", 3)}`);
    expect(all).toContain(
      `Web ${perCount("pluginPassingSends", 3, { name: t("pluginPassingRuns") })}`,
    );
    expect(all).toContain(t("pluginPassingAgents"));
    expect(all).toContain(t("pluginPassingTravels"));
  });

  it("lets «as it is» go only once the end of who could read it was seen", async () => {
    inSight = false;
    const many = Array.from({ length: 40 }, (_, n) => [`one-${n}`, reader({ name: `One ${n}` })]);
    const readers = {
      own: reader(),
      others: Object.fromEntries(many),
      agents: true,
      travels: true,
    };
    await shown(asking({ readers }));
    expect(go(t("pluginPassingGoCovered")).disabled).toBe(false);
    await choose(t("pluginPassingAsIs"));
    expect(go(t("pluginPassingGoAsIs")).disabled).toBe(true);
    expect(screen.getByRole("status").textContent).toBe(t("pluginPassingUnread"));
    act(() => {
      for (const then of reached) then(REACHED);
    });
    expect(screen.getByRole("status").textContent).toBe("");
    await press(t("pluginPassingGoAsIs"));
    expect(answered).toHaveBeenCalledExactlyOnceWith("one", "asIs", false);
  });

  it("speaks of one key or of several, and each button says what it does", async () => {
    adopt("es");
    const one = [{ title: "a.md", keys: [{ named: "TOKEN", line: 1 }], more: 0 }];
    await shown(asking({ things: one }));
    expect(words()).toContain("Traerlo con la clave tapada");
    expect(words()).toContain("Podrá leer la clave:");
    cleanup();
    await shown(asking());
    expect(words()).toContain("Traerlo con las claves tapadas");
    expect(words()).toContain("Podrá leer las claves:");
    expect(go("Traer tapado")).toBeTruthy();
    await choose("No traer lo que tiene claves");
    expect(go("No traerlo")).toBeTruthy();
    await choose("Traerlo tal cual");
    expect(go("Traer tal cual")).toBeTruthy();
  });

  it("never lets «as it is» go on when somebody could send it away", async () => {
    await shown(asking({ lasts: false }));
    await user.click(lasting());
    await choose(t("pluginPassingAsIs"));
    expect(lasting().disabled).toBe(true);
    expect(lasting().checked).toBe(false);
    expect(words()).toContain(perCount("pluginPassingOnce", 3));
    await press(t("pluginPassingGoAsIs"));
    expect(answered).toHaveBeenCalledExactlyOnceWith("one", "asIs", false);
  });

  it("waits while something is about to leave, and another question starts anew", async () => {
    sends.mockResolvedValue({ ticket: "send" } as PluginSend);
    await shown(asking());
    expect(screen.queryByRole("dialog")).toBeNull();
    sends.mockResolvedValue(null);
    for (const then of heard.get("pluginSend") ?? []) then();
    await settle();
    await choose(t("pluginPassingAsIs"));
    read.mockResolvedValue(asking({ ticket: "two" }));
    for (const then of heard.get("pluginPassing") ?? []) then();
    await settle();
    const covered = screen.getByRole<HTMLInputElement>("radio", {
      name: perCount("pluginPassingCovered", 3),
    });
    expect(covered.checked).toBe(true);
  });
});

describe("a file with a password in it that a mirror would move", () => {
  const radios = () =>
    screen.getAllByRole<HTMLInputElement>("radio").map((one) => one.labels?.[0]?.textContent);

  it("goes to a folder only as it is, and stays unless the person says so", async () => {
    adopt("es");
    await shown(asking({ toward: "out", words: ["leftOut", "asIs"] }));
    expect(words()).toContain("Acme va a copiar a tu carpeta algo que parece tener claves");
    expect(words()).toContain("Para «Notes»");
    expect(radios()).toEqual(["No copiar lo que tiene claves", "Copiarlo tal cual"]);
    expect(words()).toContain("Podrá leerlas cualquier programa que la abra.");
    await press("No copiarlo");
    expect(answered).toHaveBeenCalledExactlyOnceWith("one", "leftOut", false);
    cleanup();
    await shown(asking({ ticket: "two", toward: "out", words: ["leftOut", "asIs"] }));
    await choose("Copiarlo tal cual");
    await user.click(lasting());
    await press("Copiar tal cual");
    expect(answered).toHaveBeenLastCalledWith("two", "asIs", true);
  });

  it("names the plugin that reads it to make a file, and the folder it stays in", async () => {
    adopt("es");
    const readers = { own: reader(), others: {}, agents: true, travels: false };
    await shown(asking({ toward: "shaped", words: ["leftOut", "asIs"], lasts: false, readers }));
    expect(words()).toContain(
      "Acme va a leer algo que parece tener claves y copiarlo a tu carpeta",
    );
    expect(words()).toContain("Para «Notes»");
    expect(radios()).toEqual(["No copiar lo que tiene claves", "Copiarlo tal cual"]);
    expect(words()).toContain(perCount("pluginPassingReaders", 3));
    expect(words()).toContain("Podrá leerlas cualquier programa que la abra.");
    expect(words()).toContain("Si las guarda en Tisty, también las leerán:");
    expect(words()).toContain("Tus agentes conectados a Tisty");
    await choose("Copiarlo tal cual");
    expect(lasting().disabled).toBe(true);
    expect(words()).toContain("vale solo para estos archivos: alguien podría sacar las claves");
    await press("Copiar tal cual");
    expect(answered).toHaveBeenCalledExactlyOnceWith("one", "asIs", false);
  });

  it("comes to a document covered or not at all when the plugin may have no password", async () => {
    adopt("es");
    await shown(asking({ toward: "in", words: ["covered", "leftOut"] }));
    expect(words()).toContain("Acme va a copiar a Tisty algo que parece tener claves");
    expect(radios()).toEqual(["Traerlo con las claves tapadas", "No traer lo que tiene claves"]);
    expect(words()).toContain("El documento se queda como está.");
  });

  it("says that as it is holds for those files alone when somebody could send the document", async () => {
    adopt("es");
    const readers = { own: reader(), others: {}, agents: true, travels: false };
    await shown(asking({ toward: "in", lasts: false, readers }));
    expect(words()).toContain("Las claves quedarán en un documento de Tisty y podrán leerlas:");
    expect(words()).not.toContain(perCount("pluginPassingKeeps", 3));
    await choose("Traerlo tal cual");
    expect(lasting().disabled).toBe(true);
    expect(words()).toContain("vale solo para estos archivos");
  });

  it("says why it cannot come covered, and what the plugin needs for it to come as it is", async () => {
    adopt("es");
    const things = [{ title: "notes.md", keys: [], more: 0 }];
    await shown(asking({ toward: "marked", words: ["leftOut"], things }));
    expect(words()).toContain("Acme va a copiar a Tisty un archivo que ya trae claves tapadas");
    expect(words()).toContain("no se sabrá cuál es cuál");
    expect(words()).toContain("Con claves tapadas");
    expect(radios()).toEqual(["No traer lo que tiene claves"]);
    expect(words()).toContain(`Acme necesita el permiso «${t("pluginCanSecretsPass")}»`);
    expect(words()).not.toContain("sin tapar");
    cleanup();
    await shown(asking({ ticket: "one", toward: "marked", words: ["leftOut", "asIs"] }));
    expect(words()).toContain("También trae 3 claves sin tapar");
    expect(words()).not.toContain("Si las guarda en Tisty");
    cleanup();
    await shown(asking({ ticket: "two", toward: "showing", words: ["leftOut", "asIs"] }));
    expect(words()).toContain("Acme va a copiar a Tisty claves que no se pueden tapar");
    expect(words()).toContain("una parte seguiría a la vista");
    expect(words()).not.toContain("necesita el permiso");
    await choose("Traerlo tal cual");
    await press("Traer tal cual");
    expect(answered).toHaveBeenLastCalledWith("two", "asIs", false);
  });
});

describe("what was said of the passwords of a place", () => {
  it("is listed with its way back", async () => {
    kept.mockResolvedValue([
      { toward: "read", place: "place notes", title: "Notes", word: "asIs", files: 0 },
      { toward: "read", place: "attached", title: "", word: "covered", files: 0 },
    ]);
    const take = vi.fn();
    render(<PluginPassingKept id="acme" kept={{} as Kept} working={false} onTake={take} />);
    const rows = await screen.findAllByRole("listitem");
    expect(rows.map((one) => one.textContent)).toEqual([
      `Notes${t("pluginPassingKeptAsIs")}${t("pluginApprovedTake")}`,
      `${t("pluginPassingAttached")}${t("pluginPassingKeptCovered")}${t("pluginApprovedTake")}`,
    ]);
    await user.click(screen.getByRole("button", { name: `${t("pluginApprovedTake")}: Notes` }));
    expect(take).toHaveBeenCalledExactlyOnceWith("read", "place notes");
  });

  it("tells each sense apart, and how many files have a word of their own", async () => {
    adopt("es");
    kept.mockResolvedValue([
      { toward: "in", place: "place notes", title: "Notes", word: "covered", files: 2 },
      { toward: "out", place: "place notes", title: "Notes", word: null, files: 1 },
      { toward: "shaped", place: "place notes", title: "Notes", word: "asIs", files: 1 },
    ]);
    const take = vi.fn();
    render(<PluginPassingKept id="acme" kept={{} as Kept} working={false} onTake={take} />);
    const [inward, outward, shaped] = await screen.findAllByRole("listitem");
    expect(inward?.textContent).toContain("Llegan tapadas a tus documentos");
    expect(inward?.textContent).toContain("elegiste aparte para 2 archivos");
    expect(outward?.textContent).toContain(
      "Al copiar a la carpeta, elegiste aparte para 1 archivo",
    );
    expect(shaped?.textContent).toContain("Las lee y las copia a la carpeta tal cual");
    expect(shaped?.textContent).toContain("De los archivos que prepara para la carpeta");
    await user.click(outward?.querySelector("button") as HTMLButtonElement);
    expect(take).toHaveBeenCalledExactlyOnceWith("out", "place notes");
  });
});
