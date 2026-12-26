import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { useState } from "react";
import { beforeEach, describe, expect, it, vi } from "vitest";
import { hushedHere } from "../agentsAmiss";
import { offeredHere } from "../agentsOffered";
import { ended, unstuck } from "../coming";
import type { Ready } from "../core";
import { decideAll, decidesWhole, settledElsewhere } from "../deciding";
import { knock, settled } from "../knocking";
import { adopt } from "../locales";
import { useSettingsDesk } from "../settingsDesk";
import { landedOn } from "../settingsRows";
import { parted, skippedHere } from "../skipped";
import { useStored } from "../stored";
import About from "../ui/About";
import AgentsAmiss, { useUnheeded } from "../ui/AgentsAmiss";
import Heeding, { SkipHere } from "../ui/Heeding";
import Settings from "../ui/Keeping";
import SettingsNav from "../ui/SettingsNav";
import type { Chosen } from "../views";
import { knownFor, lostOne } from "./knownFor";

const ipc = vi.hoisted(() => ({
  state: {} as Record<string, unknown>,
  standing: {} as Record<string, unknown>,
  alias: null as string | null,
  keys: "Ctrl+Alt+T" as string | null,
  door: false,
  wired: [] as unknown[],
  reviewed: null as Record<string, unknown> | null,
  unread: false,
  knocking: [] as unknown[],
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    switch (cmd) {
      case "sync_state":
        return Promise.resolve({ ...ipc.state });
      case "signed":
        return Promise.resolve({
          alias: ipc.alias,
          name: null,
          before: [],
          mine: 0,
          aliasImitates: false,
          nameImitates: false,
        });
      case "settings":
        return Promise.resolve({
          quiet: [],
          holds: "everywhere",
          shares: true,
          onlySharedAbove: 0,
          historyDays: 90,
        });
      case "waking":
        return Promise.resolve({ offered: true, wakes: false, theirs: false });
      case "shortcut":
        return Promise.resolve(ipc.keys);
      case "shortcuts_offered":
        return Promise.resolve(["Ctrl+Alt+T"]);
      case "about":
        return Promise.resolve({
          version: "1.49.0",
          sandbox: null,
          repository: "",
          license: "AGPL-3.0-only",
          store: "",
          candidates: false,
          candidatesApply: true,
          autoUpdates: false,
          autoUpdatesApply: true,
          keptByTheStore: false,
          standing: { ...ipc.standing },
        });
      case "wiring_watched":
        return Promise.resolve({ agent: { on: ipc.door }, seen: ipc.door ? ipc.wired : null });
      case "agent":
        return Promise.resolve({ on: ipc.door });
      case "wiring":
        return Promise.resolve(ipc.wired);
      case "assistants":
        return Promise.resolve([]);
      case "checked":
        return Promise.resolve(ipc.reviewed);
      case "repeated_lists":
        return ipc.unread ? Promise.reject({ code: "cannotRead" }) : Promise.resolve([]);
      case "unvouched_attachments":
        return Promise.resolve({ found: [], unread: null });
      case "docs":
        return Promise.resolve({ docs: [] });
      case "still_at_odds":
        return Promise.resolve([]);
      case "waiting_machines":
        return Promise.resolve(ipc.knocking);
      default:
        return Promise.resolve(null);
    }
  },
}));

const day = 86_400_000;

beforeEach(async () => {
  decidesWhole(() => Promise.resolve(null));
  await settledElsewhere();
  adopt("es");
  offeredHere.put([]);
  hushedHere.put({ said: [] });
  skippedHere.put({});
  ipc.door = false;
  ipc.wired = [];
  ipc.alias = "Mario";
  ipc.keys = "Ctrl+Alt+T";
  ipc.reviewed = null;
  ipc.unread = false;
  ipc.knocking = [];
  unstuck();
  settled();
  ipc.state = {
    asked: true,
    open: 3,
    archived: 1,
    lists: 1,
    attachments: 0,
    weight: 1_000,
    carries: 8_000_000_000,
    mode: "alone",
    cloudOffered: true,
    clouds: [],
    freesSpace: false,
    backedUpAt: new Date(Date.now() - 2 * day).toISOString(),
  };
  ipc.standing = { phrase: "ok", door: null, looked: new Date().toISOString() };
});

function Window({ ready = null }: { ready?: Ready | null }) {
  const desk = useSettingsDesk();
  const [chosen, setChosen] = useState<Chosen>({ named: "keeping", tab: "summary" });
  const tab = chosen.tab ?? "summary";
  return (
    <>
      <nav>
        <SettingsNav
          tab={tab}
          onTab={(next) => setChosen({ named: "keeping", tab: next })}
          onBack={() => {}}
          keeping={desk}
        />
      </nav>
      <Settings
        tab={tab}
        onTab={(next) => setChosen({ named: "keeping", tab: next })}
        onPack={() => {}}
        onUnpack={() => {}}
        onChanged={() => {}}
        onDoc={() => {}}
        ready={ready}
        about={<About ready={ready} onError={() => {}} />}
        desk={desk}
        onLand={(spot) => setChosen(landedOn(spot))}
        shelf={chosen.shelf}
        row={chosen.row}
        landedAt={chosen.landedAt}
      />
    </>
  );
}

const bar = () => within(screen.getByRole("navigation"));
const button = (name: RegExp) => screen.getByRole("button", { name });
const press = (name: RegExp) => userEvent.click(button(name));
const focused = (name: RegExp) => expect(document.activeElement).toBe(button(name));
const told = (said: RegExp) =>
  expect(screen.getByText(said).closest('[role="status"]')).toBeTruthy();
const warnings = () =>
  [...document.querySelectorAll('[data-note="warn"]')].map((one) => one.textContent).join(" ");

const PHRASE = /^Tu frase todavía no está confirmada · /;
const BACKUP = /^Tu último respaldo es de .+ · Crear respaldo$/;
const KEYS = /^La captura rápida se quedó sin atajo · /;
const SKIP_PHRASE = /^Recordar en 30 días · Tu frase/;
const SKIP_BACKUP = /^Omitir · Tu último respaldo/;
const SKIP_KEYS = /^No recordar más · La captura/;

const backupOld = () => {
  ipc.state = { ...ipc.state, backedUpAt: new Date(Date.now() - 47 * day).toISOString() };
};

const three = async () => {
  ipc.standing = { ...ipc.standing, phrase: "loose" };
  ipc.keys = null;
  backupOld();
  render(<Window />);
  expect(await screen.findByText("Por atender · 3")).toBeTruthy();
};

describe("skipping a notice", () => {
  it("takes it from the list, its count, the bar and its row, and leaves the tile as it was", async () => {
    backupOld();
    render(<Window />);
    expect(await screen.findByText("Por atender · 1")).toBeTruthy();
    await userEvent.click(await bar().findByRole("tab", { name: "Copias · 1" }));
    await screen.findByRole("heading", { name: "Copias" });
    await waitFor(() => expect(warnings()).toContain("Tu último respaldo es de"));
    await userEvent.click(bar().getByRole("tab", { name: "Resumen" }));
    await screen.findByText("Por atender · 1");
    const tile = button(/^Copias/).textContent;

    await press(SKIP_BACKUP);
    await userEvent.click(screen.getByRole("menuitem", { name: "Recordar en 30 días" }));

    expect(screen.queryByRole("button", { name: BACKUP })).toBeNull();
    expect(screen.queryByText(/^Por atender · /)).toBeNull();
    expect(screen.queryByText("Nada pide tu atención.")).toBeNull();
    expect(screen.getByText("1 omitido")).toBeTruthy();
    told(/^Omitido: Tu último respaldo/);
    expect(bar().getByRole("tab", { name: "Copias" })).toBeTruthy();
    expect(button(/^Copias/).textContent).toBe(tile);
    await userEvent.click(bar().getByRole("tab", { name: "Copias" }));
    await waitFor(() => expect(document.querySelector('[data-setting="backup"]')).toBeTruthy());
    expect(warnings()).not.toContain("Tu último respaldo es de");
  });

  it("lists what was skipped and brings each back", async () => {
    await three();
    await press(SKIP_PHRASE);
    await press(SKIP_KEYS);
    expect(screen.getByText("Por atender · 1")).toBeTruthy();
    expect(screen.getByText("2 omitidos")).toBeTruthy();

    await press(/^Mostrar$/);
    expect(screen.getAllByRole("button", { name: /^Volver a mostrar · / })).toHaveLength(2);
    expect(document.querySelector("button button")).toBeNull();

    await press(/^Volver a mostrar · Tu frase/);
    told(/^De vuelta en la lista: Tu frase/);
    focused(/^Volver a mostrar · La captura/);
    expect(screen.getByText("Por atender · 2")).toBeTruthy();
    expect(bar().getByRole("tab", { name: "Seguridad · 1" })).toBeTruthy();

    await press(/^Volver a mostrar · La captura/);
    focused(KEYS);
    expect(screen.getByText("Por atender · 3")).toBeTruthy();
    expect(screen.queryByText(/omitido/)).toBeNull();
  });

  it("does not pass its rows for a notice standing in the window, which would take the Esc", async () => {
    await three();
    expect(document.querySelector("[data-notice]")).toBeNull();
  });

  it("moves the focus to the next row, then the previous one, then the way to the skipped", async () => {
    await three();

    await press(SKIP_BACKUP);
    expect(document.querySelector("button button")).toBeNull();
    await userEvent.click(screen.getByRole("menuitem", { name: "No recordar más" }));
    focused(KEYS);

    await press(SKIP_KEYS);
    focused(PHRASE);

    await press(SKIP_PHRASE);
    focused(/^Mostrar$/);
    expect(screen.getByText("3 omitidos")).toBeTruthy();
    expect(screen.queryByText("Nada pide tu atención.")).toBeNull();
  });

  it("does the same through the backup's menu by keyboard", async () => {
    await three();
    button(SKIP_BACKUP).focus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole("menuitem", { name: "Recordar en 30 días" }),
      ),
    );

    await userEvent.keyboard("{ArrowDown}{Enter}");

    focused(KEYS);
    told(/^Omitido: Tu último respaldo/);
    expect(skippedHere.current().backup?.always).toBe(true);
  });

  it("skips one version of an update, still installable on its page, until a later one", async () => {
    const ready = (version: string): Ready => ({ version, route: "download", installs: true });
    const first = render(<Window ready={ready("1.50.0")} />);
    await screen.findByText("Por atender · 1");
    await press(/^Omitir esta versión · /);
    expect(screen.getByText("1 omitido")).toBeTruthy();
    await userEvent.click(bar().getByRole("tab", { name: "Ayuda y acerca de" }));
    expect(await screen.findByRole("button", { name: "Actualizar" })).toBeTruthy();
    first.unmount();

    render(<Window ready={ready("1.51.0")} />);
    expect(await screen.findByText("Por atender · 1")).toBeTruthy();
    expect(screen.queryByText(/omitido/)).toBeNull();
  });

  it("says it again once its term is over", async () => {
    ipc.standing = { ...ipc.standing, phrase: "loose" };
    skippedHere.put({ phrase: { said: [], until: Date.now() - day } });
    render(<Window />);
    expect(await screen.findByText("Por atender · 1")).toBeTruthy();
    expect(screen.queryByText(/omitido/)).toBeNull();
  });

  it("forgets a skipped phrase once mended, so breaking again says it", async () => {
    skippedHere.put({ phrase: { said: [], until: Date.now() + day } });
    render(<Window />);
    await waitFor(() => expect(skippedHere.current().phrase).toBeUndefined());
  });

  it("keeps a skipped computer and skills while neither was read", async () => {
    const skips = {
      "machine-mac-1": { said: ["aa"] },
      "agents-skills": { said: ["1.50.0|/a/SKILL.md"] },
    };
    skippedHere.put(skips);
    render(<Window />);
    expect(await screen.findByText("Nada pide tu atención.")).toBeTruthy();
    expect(skippedHere.current()).toEqual(skips);
  });
});

describe("skipping the first steps", () => {
  const fresh = () => {
    ipc.alias = null;
    ipc.state = { ...ipc.state, asked: false, backedUpAt: undefined };
    ipc.standing = { phrase: "none", door: null, looked: null };
  };

  it("skips one, then all of them, and brings one back", async () => {
    fresh();
    render(<Window />);
    await screen.findByText("Deja Tisty a tu medida · 0 de 5");

    await press(/^Omitir · Elige dónde van tus copias$/);
    expect(screen.getByText("Deja Tisty a tu medida · 0 de 4")).toBeTruthy();
    expect(screen.getByText("1 omitido")).toBeTruthy();
    focused(/^Crea tu frase de 24 palabras · /);
    told(/^Omitido: Elige dónde van tus copias$/);

    await press(/^Ocultar estos pasos$/);
    expect(screen.queryByText(/^Deja Tisty a tu medida/)).toBeNull();
    expect(screen.getByText("5 omitidos")).toBeTruthy();
    expect(screen.queryByText("Nada pide tu atención.")).toBeNull();
    focused(/^Mostrar$/);
    told(/^4 omitidos$/);

    await press(/^Mostrar$/);
    await press(/^Volver a mostrar · Crea tu frase/);
    expect(screen.getByText("Deja Tisty a tu medida · 0 de 1")).toBeTruthy();
    expect(screen.getByText("4 omitidos")).toBeTruthy();
  });

  it("does not skip the backup notice along with the backup step", async () => {
    fresh();
    const first = render(<Window />);
    await screen.findByText("Deja Tisty a tu medida · 0 de 5");
    await press(/^Omitir · Haz tu primer respaldo$/);
    first.unmount();
    backupOld();

    render(<Window />);

    expect(await screen.findByRole("button", { name: BACKUP })).toBeTruthy();
  });
});

const lost = [lostOne("Codex"), lostOne("Cursor")];
const sidebar = knownFor({ agent: { on: true }, everywhere: lost } as Parameters<
  typeof knownFor
>[0]);

function Side() {
  return (
    <aside>
      <AgentsAmiss amiss={useUnheeded(sidebar)} onOpen={() => {}} />
    </aside>
  );
}

describe("lost agents, here and in the sidebar", () => {
  const ROW = /^2 agentes apuntan a un Tisty que ya no existe · /;

  const side = () => within(screen.getByRole("complementary"));
  const both = async () => {
    ipc.door = true;
    ipc.standing = { ...ipc.standing, door: "espino 3" };
    ipc.wired = lost;
    render(
      <>
        <Side />
        <Window />
      </>,
    );
    expect(await screen.findByRole("button", { name: ROW })).toBeTruthy();
    expect(side().getByRole("button", { name: "Ahora no" })).toBeTruthy();
  };

  it("is put off in both by «Ahora no» and returns to both from here", async () => {
    await both();

    await userEvent.click(side().getByRole("button", { name: "Ahora no" }));

    expect(screen.queryByRole("button", { name: ROW })).toBeNull();
    expect(screen.getByText("1 omitido")).toBeTruthy();
    expect(bar().getByRole("tab", { name: "Agentes" })).toBeTruthy();

    await press(/^Mostrar$/);
    await press(/^Volver a mostrar · 2 agentes/);

    expect(button(ROW)).toBeTruthy();
    expect(side().getByRole("button", { name: "Ahora no" })).toBeTruthy();
  });

  it("leaves the sidebar when skipped here", async () => {
    await both();

    await press(/^Omitir · 2 agentes/);

    expect(side().queryByRole("button", { name: "Ahora no" })).toBeNull();
  });
});

const reviewed = (over: Record<string, unknown> = {}) => ({
  tasks: 3,
  lists: 1,
  agrees: true,
  loose: 0,
  looseBytes: 0,
  astray: [],
  unread: null,
  stranded: [],
  missing: [],
  events: 0,
  machines: [],
  logBytes: 0,
  docsBytes: 0,
  heldBytes: 0,
  heldFiles: 0,
  ...over,
});

const macMini = {
  id: "mac-1",
  called: "Mac mini",
  when: 1,
  mine: false,
  signs: "aa".repeat(32),
  confirmed: null,
  confirmedWhen: 0,
  turnedAway: "unconfirmed",
};

const exit = (name: RegExp) => screen.queryByRole("button", { name });
const found = (name: RegExp) => screen.findByRole("button", { name });
const goTo = async (tab: RegExp) => userEvent.click(await bar().findByRole("tab", { name: tab }));
const setting = (row: string) => document.querySelector(`[data-setting="${row}"]`);
const heard = () => screen.getAllByRole("status").map((one) => one.textContent);
const folder = (quietFor: number) => {
  ipc.state = {
    ...ipc.state,
    mode: "folder",
    chosen: "C:/OneDrive/Tisty",
    heard: new Date(Date.now() - quietFor * day).toISOString(),
  };
};

interface Case {
  kind: string;
  raise: () => unknown;
  total: number;
  tab: string;
  name: RegExp;
  menu?: string;
  said: RegExp;
}

const CASES: Case[] = [
  {
    kind: "old backup, for a month",
    raise: backupOld,
    total: 1,
    tab: "Copias",
    name: /^Omitir · Tu último respaldo/,
    menu: "Recordar en 30 días",
    said: /^Omitido: Tu último respaldo/,
  },
  {
    kind: "old backup, for good",
    raise: backupOld,
    total: 1,
    tab: "Copias",
    name: /^Omitir · Tu último respaldo/,
    menu: "No recordar más",
    said: /^Omitido: Tu último respaldo/,
  },
  {
    kind: "unconfirmed phrase",
    raise: () => {
      ipc.standing = { ...ipc.standing, phrase: "loose" };
    },
    total: 1,
    tab: "Seguridad",
    name: SKIP_PHRASE,
    said: /^Omitido: Tu frase/,
  },
  {
    kind: "quick keys",
    raise: () => {
      ipc.keys = null;
    },
    total: 1,
    tab: "Tareas y avisos",
    name: SKIP_KEYS,
    said: /^Omitido: La captura rápida/,
  },
  {
    kind: "quiet folder",
    raise: () => folder(9),
    total: 1,
    tab: "Sincronización",
    name: /^Recordar en una semana · Llevas días/,
    said: /^Omitido: Llevas días/,
  },
  {
    kind: "folder with something to look at",
    raise: () => {
      folder(0);
      ended({ code: "syncBroke" });
    },
    total: 1,
    tab: "Sincronización",
    name: /^Recordar en una semana · La sincronización tiene/,
    said: /^Omitido: La sincronización tiene/,
  },
];

const HELD = {
  key: "held",
  spot: { page: "sync" as const, row: "syncing" as const },
  said: "held",
  act: "see",
  exits: ["week" as const],
};

function BusySetting() {
  const apart = parted([HELD], useStored(skippedHere));
  return (
    <Heeding page="sync" skipped={apart.skipped}>
      <div data-setting="syncing">
        <button type="button" disabled>
          busy
        </button>
        {apart.items?.map((one) => (
          <SkipHere key={one.key} item={one} />
        ))}
      </div>
    </Heeding>
  );
}

describe("skipping a notice on its own page", () => {
  const onPage = async (tab: string) => {
    await goTo(new RegExp(`^${tab}( ·|$)`));
  };

  it.each(CASES)("$kind", async ({ raise, total, tab, name, menu, said }) => {
    raise();
    render(<Window />);
    expect(await screen.findByText(`Por atender · ${total}`)).toBeTruthy();
    await onPage(tab);
    await userEvent.click(await found(name));
    if (menu) await userEvent.click(screen.getByRole("menuitem", { name: menu }));

    expect(exit(name)).toBeNull();
    told(said);
    expect(bar().queryByRole("tab", { name: `${tab} · 1` })).toBeNull();
    expect(document.activeElement).not.toBe(document.body);
    expect(document.activeElement?.closest("[data-setting]")).toBeTruthy();

    await goTo(/^Resumen/);
    expect(heard().join("")).not.toContain("Omitido");
    expect(screen.queryByText(/^Por atender · /)).toBeNull();
    expect(screen.getByText("1 omitido")).toBeTruthy();
    await press(/^Mostrar$/);
    await press(/^Volver a mostrar · /);
    expect(screen.getByText(`Por atender · ${total}`)).toBeTruthy();

    await onPage(tab);
    expect(await found(name)).toBeTruthy();
    expect(bar().getByRole("tab", { name: `${tab} · 1` })).toBeTruthy();
  });

  it("puts the focus back into the setting when no notice is left", async () => {
    backupOld();
    render(<Window />);
    await screen.findByText("Por atender · 1");
    await onPage("Copias");
    await userEvent.click(await found(SKIP_BACKUP));
    await userEvent.click(screen.getByRole("menuitem", { name: "Recordar en 30 días" }));
    const home = setting("backup") as HTMLElement;
    expect(home.contains(document.activeElement)).toBe(true);
    expect(document.activeElement).toBe(home.querySelector("button:enabled") ?? home);
  });

  it("leaves the other notice of the page, moves to its way out, and from the last into its setting", async () => {
    ipc.standing = { ...ipc.standing, phrase: "loose" };
    ipc.reviewed = reviewed({ machines: [macMini] });
    render(<Window />);
    await screen.findByText("Por atender · 1");
    await onPage("Seguridad");
    const machine = /^Omitir este equipo · Mac mini/;
    await found(machine);
    expect(bar().getByRole("tab", { name: "Seguridad · 2" })).toBeTruthy();

    await press(SKIP_PHRASE);
    expect(exit(SKIP_PHRASE)).toBeNull();
    focused(machine);
    expect(bar().getByRole("tab", { name: "Seguridad · 1" })).toBeTruthy();

    await press(machine);
    expect(exit(machine)).toBeNull();
    told(/^Omitido: Mac mini/);
    expect(setting("machines")?.contains(document.activeElement)).toBe(true);
    expect(bar().getByRole("tab", { name: "Seguridad" })).toBeTruthy();

    await goTo(/^Resumen/);
    expect(screen.getByText("2 omitidos")).toBeTruthy();
    await press(/^Mostrar$/);
    await press(/^Volver a mostrar · Mac mini/);
    expect(screen.getByText("Por atender · 1")).toBeTruthy();
    await onPage("Seguridad");
    expect(await found(machine)).toBeTruthy();
    expect(exit(SKIP_PHRASE)).toBeNull();
  });

  it("takes a computer knocking on a folder as a new thing to look at", async () => {
    folder(0);
    ipc.knocking = [macMini];
    await knock();
    render(<Window />);
    await screen.findByText("Por atender · 1");
    await onPage("Sincronización");
    const name = /^Recordar en una semana · La sincronización tiene/;
    await userEvent.click(await found(name));
    expect(exit(name)).toBeNull();

    ipc.knocking = [macMini, { ...macMini, id: "mac-2", called: "MacBook" }];
    await act(() => knock());

    expect(await found(name)).toBeTruthy();
  });

  it("takes another document put off as a new thing to look at", async () => {
    folder(0);
    await decideAll(["a.md"]);
    render(<Window />);
    await screen.findByText("Por atender · 1");
    await onPage("Sincronización");
    const name = /^Recordar en una semana · La sincronización tiene/;
    await userEvent.click(await found(name));
    expect(exit(name)).toBeNull();

    await act(async () => void (await decideAll(["b.md"])));

    expect(await found(name)).toBeTruthy();
  });

  it("tells a document put off from another, however many stay", async () => {
    folder(0);
    await decideAll(["a.md"]);
    render(<Window />);
    await screen.findByText("Por atender · 1");
    await onPage("Sincronización");
    const name = /^Recordar en una semana · La sincronización tiene/;
    await userEvent.click(await found(name));
    expect(exit(name)).toBeNull();

    const picks = ["mine" as const, null];
    decidesWhole(() => Promise.resolve(picks.shift() ?? null));
    await act(async () => void (await decideAll(["a.md", "b.md"], true)));

    expect(await found(name)).toBeTruthy();
  });

  it("puts the focus on the setting itself while all its buttons are off", async () => {
    render(<BusySetting />);

    await press(/^Recordar en una semana · held$/);

    expect(document.activeElement).toBe(setting("syncing"));
  });

  it("does the same by keyboard, menu included", async () => {
    backupOld();
    render(<Window />);
    await screen.findByText("Por atender · 1");
    await onPage("Copias");
    (await found(SKIP_BACKUP)).focus();
    await userEvent.keyboard("{Enter}");
    await waitFor(() =>
      expect(document.activeElement).toBe(
        screen.getByRole("menuitem", { name: "Recordar en 30 días" }),
      ),
    );
    await userEvent.keyboard("{ArrowDown}{Enter}");

    expect(exit(SKIP_BACKUP)).toBeNull();
    told(/^Omitido: Tu último respaldo/);
    expect(setting("backup")?.contains(document.activeElement)).toBe(true);
    expect(skippedHere.current().backup?.always).toBe(true);
  });
});

describe("skipping what Health found", () => {
  const SKIP = /^Omitir · 1 cosa por revisar/;
  const top = () => {
    const box = setting("review") as HTMLElement;
    return [
      box.querySelector('[aria-hidden="true"]')?.className,
      box.querySelector('[role="status"]')?.className,
    ].join(" ");
  };
  const look = async () => {
    ipc.reviewed = reviewed({ agrees: false });
    render(<Window />);
    await screen.findByText("Nada pide tu atención.");
    await goTo(/^Salud/);
    await userEvent.click(await found(SKIP));
  };

  it("calms the top line, stays on the list of the skipped and comes back from there", async () => {
    await look();

    expect(exit(SKIP)).toBeNull();
    told(/^Omitido: 1 cosa por revisar/);
    expect(top()).not.toContain("amber");
    expect(top()).not.toContain("green");
    expect(setting("review")?.contains(document.activeElement)).toBe(true);
    expect(bar().getByRole("tab", { name: "Salud" })).toBeTruthy();

    await goTo(/^Resumen/);
    expect(screen.getByText("1 omitido")).toBeTruthy();
    await press(/^Mostrar$/);
    await press(/^Volver a mostrar · 1 cosa/);
    expect(screen.getByText("Por atender · 1")).toBeTruthy();
    await goTo(/^Salud/);
    expect(await found(SKIP)).toBeTruthy();
    expect(top()).toContain("amber");
  });

  it("stays amber when the check was only partial", async () => {
    ipc.unread = true;

    await look();

    expect(exit(SKIP)).toBeNull();
    expect(top()).toContain("bg-hue-amber");
    expect(top()).toContain("text-hue-amber");
  });
});

describe("skipping the folder nobody is known to upload", () => {
  const KEEPER = /^Tisty no reconoce quién sincroniza esta carpeta$/;
  const SKIP = /^Omitir · Tisty no reconoce/;
  const folder = (chosen: string, over = {}) => {
    ipc.state = { ...ipc.state, mode: "folder", chosen, keeper: "plain", ...over };
  };
  const toSync = async () =>
    userEvent.click(await bar().findByRole("tab", { name: "Sincronización" }));

  it("counts nowhere, leaves its page and comes back from the overview", async () => {
    folder("C:/Copias");
    render(<Window />);
    await toSync();
    expect(await screen.findByText(KEEPER)).toBeTruthy();

    await press(SKIP);

    expect(screen.queryByText(KEEPER)).toBeNull();
    told(/^Omitido: Tisty no reconoce/);
    focused(/^Sincronizar ahora$/);
    await userEvent.click(bar().getByRole("tab", { name: "Resumen" }));
    expect(screen.getByText("1 omitido")).toBeTruthy();
    expect(screen.queryByText(/^Por atender · /)).toBeNull();
    await press(/^Mostrar$/);
    await press(/^Volver a mostrar · Tisty no reconoce/);
    await toSync();
    expect(await screen.findByText(KEEPER)).toBeTruthy();
  });

  it("is said again for another folder", async () => {
    skippedHere.put({ keeper: { said: ["C:/Copias"] } });
    folder("D:/Otra");
    render(<Window />);
    await toSync();
    expect(await screen.findByText(KEEPER)).toBeTruthy();
  });

  it("offers no way out of what is only information", async () => {
    folder("C:/OneDrive/Tisty", { keeper: "cloud", keptBy: "OneDrive" });
    render(<Window />);
    await toSync();
    expect(await screen.findAllByText(/OneDrive/)).not.toHaveLength(0);
    expect(screen.queryByRole("button", { name: /^Omitir/ })).toBeNull();
  });
});
