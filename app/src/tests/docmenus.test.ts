import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Filed, Folded, Papers } from "../core";
import { docChoices, folderChoices, type Hands, hereChoices, stageFor } from "../docMenus";
import { AGENTS, hide, isHidden, showAll } from "../hiding";
import { fill, t } from "../locales";
import { placesRules, type Ruling } from "../places";
import { setOpen } from "../plugins/kept/opened";
import { asksSure } from "../sure";
import { TRASH_OPEN } from "../trashing";
import type { Choice } from "../ui/Menu";
import { openCarriers } from "./carriedOpen";

const calls: { cmd: string; args: Record<string, unknown> }[] = [];

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args: Record<string, unknown>) => {
    calls.push({ cmd, args });
    if (cmd === "doc_read") return Promise.resolve({ body: "# Hola" });
    if (cmd === "doc_export") return Promise.resolve({ files: 2, missed: 0, left: 0 });
    if (cmd === "doc_copy") return Promise.resolve({ id: "d9" });
    if (cmd === "places_rules") return Promise.resolve(ruling);
    if (cmd === "agents_state") return agentsAnswer.now();
    if (cmd === "agents_moving") return Promise.resolve(movingAnswer.now);
    if (cmd === "agents_turn" && agentsAnswer.refuses) return Promise.reject({ code: "x" });
    return Promise.resolve(null);
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  open: () => Promise.resolve("C:/fuera"),
}));

const ruling = vi.hoisted(() => {
  const open = {
    makes: ["doc", "diagram", "folder", "import", "parcel"],
    pages: true,
    moves: true,
    copies: true,
    goes: true,
  };
  return {
    plain: open,
    agents: open,
    diary: {
      makes: [],
      pages: false,
      moves: false,
      copies: false,
      goes: true,
      says: { pages: "diaryHoldsOnlyDays", moves: "diaryStaysPut", copies: "diaryIsOne" },
    },
    ideas: {
      makes: [],
      pages: false,
      moves: false,
      copies: false,
      goes: false,
      says: {
        pages: "ideasHoldNoPages",
        moves: "ideasStayPut",
        copies: "ideasAreOne",
        goes: "ideasStay",
      },
    },
  } as Ruling;
});

const movingAnswer = vi.hoisted(() => ({ now: null as unknown }));

const agentsAnswer = vi.hoisted(() => ({
  refuses: false,
  now: (): Promise<unknown> =>
    Promise.resolve({ folder: "a1", held: 0, consented: true, allOn: true, assistants: [] }),
}));

const linking = vi.hoisted(() => ({ files: [] as string[], refuses: false }));

vi.mock("../copying", () => ({
  asPlain: () => Promise.resolve(),
  asLink: (file: string) => {
    linking.files.push(file);
    return linking.refuses ? Promise.reject({ code: "noClipboard" }) : Promise.resolve();
  },
}));

const folder = { id: "f1", name: "Casa", away: false, archived: false } as unknown as Folded;
const agentsRoot = {
  id: "a1",
  name: "AGENTS",
  icon: "robot",
  parent: null,
  away: false,
  archived: false,
} as unknown as Folded;
const agentsClaude = {
  id: "a2",
  name: "Claude",
  icon: null,
  parent: "a1",
  away: false,
  archived: false,
} as unknown as Folded;
const agentsGlobal = { ...agentsClaude, id: "a3", name: "Global" } as unknown as Folded;
const ownFolder = { ...agentsClaude, id: "a4", name: "Mine", parent: "a2" } as unknown as Folded;
const doc = {
  id: "d1",
  file: "dev_a-0001",
  title: "Minuta",
  folder: "f1",
  away: false,
  archived: false,
  locked: false,
} as unknown as Filed;
const other = { ...doc, id: "d2", file: "dev_a-0002", title: "Otra" } as unknown as Filed;
const papers = { folders: [folder], docs: [doc, other] } as unknown as Papers;

const hands = () => {
  const h = {
    papers,
    showing: doc.file,
    newDoc: vi.fn(),
    newFrom: vi.fn(),
    bringIn: vi.fn(),
    makeFolderIn: vi.fn(),
    rename: vi.fn(),
    parcels: { takeParcel: vi.fn(), packUp: vi.fn() },
    changed: vi.fn(),
    fail: vi.fn(),
    failWith: vi.fn(),
    noted: vi.fn(),
    open: vi.fn(),
    dropFolder: vi.fn(),
    dropDoc: vi.fn(),
    bringBack: vi.fn(),
    hangIt: vi.fn(),
    history: vi.fn(),
  };
  return h as typeof h & Hands;
};

const pick = (choices: Choice[], key: string) => {
  const one = choices.find((choice) => choice.key === key);
  if (!one) throw new Error(`no ${key}`);
  return one;
};
const into = (choices: Choice[], key: string, inner: string) =>
  pick(pick(choices, key).into?.choices ?? [], inner);
const flush = () => new Promise((ready) => setTimeout(ready, 0));
const sent = () => calls.map((one) => one.cmd);

beforeEach(() => {
  setOpen(null);
  calls.length = 0;
  agentsAnswer.refuses = false;
  movingAnswer.now = null;
  asksSure(null);
  showAll();
  linking.files.length = 0;
  linking.refuses = false;
});

describe("the menu of the documents themselves", () => {
  it("makes a document or brings one in where the person stands", () => {
    const h = hands();
    const choices = hereChoices(h, "f1");

    pick(choices, "newDoc").onPick?.();
    pick(choices, "import").onPick?.();
    pick(choices, "newFolder").onPick?.();
    pick(choices, "unpack").onPick?.();
    pick(choices, "packAll").onPick?.();
    pick(hereChoices(h), "newFolder").onPick?.();

    expect(h.newDoc).toHaveBeenCalledWith("f1");
    expect(h.bringIn).toHaveBeenCalledWith("f1");
    expect(h.makeFolderIn.mock.calls).toEqual([["f1"], [undefined]]);
    expect(h.parcels.takeParcel).toHaveBeenCalled();
    expect(h.parcels.packUp).toHaveBeenCalledWith([], "tisty");
  });

  it("has no choice of a new diagram while no plugin makes one", () => {
    setOpen([]);
    const keys = hereChoices(hands(), "f1").map((one) => one.key);
    expect(keys.filter((key) => key.startsWith("create:") || /diagram/i.test(key))).toEqual([]);
  });

  it("makes a new diagram with whichever other plugin draws them", () => {
    setOpen([
      {
        id: "mermaid",
        name: "Mermaid",
        granted: ["ui.blocks"],
        contributes: {
          commands: [],
          views: [],
          bars: [],
          blocks: [{ language: "mermaid", title: "Diagram", entry: "b.html" }],
          create: [{ id: "flow", title: "New flow", language: "mermaid", starts: [] }],
        },
      },
    ]);
    const h = hands();
    const choices = hereChoices(h, "f1");
    setOpen([]);

    const made = pick(choices, "create:mermaid/flow");
    expect(made.mark).toBeUndefined();
    made.onPick?.();
    expect(h.newFrom).toHaveBeenCalledWith(
      expect.objectContaining({ plugin: expect.objectContaining({ id: "mermaid" }) }),
      "f1",
    );
  });

  it("offers the trash only when something waits in it", () => {
    const h = hands();

    expect(hereChoices(h).some((one) => one.key === "trash")).toBe(false);

    h.papers = { ...papers, trashed: 0 };
    expect(hereChoices(h).some((one) => one.key === "trash")).toBe(false);

    h.papers = { ...papers, trashed: 3 };
    const trash = pick(hereChoices(h), "trash");
    expect(trash.label).toBe(fill("trashOpen", "3"));
  });

  it("opens the trash window when the choice is picked", () => {
    const h = hands();
    h.papers = { ...papers, trashed: 1 };
    const opened = vi.fn();
    window.addEventListener(TRASH_OPEN, opened);

    pick(hereChoices(h), "trash").onPick?.();
    window.removeEventListener(TRASH_OPEN, opened);

    expect(opened).toHaveBeenCalledTimes(1);
  });
});

describe("the menu of a folder", () => {
  it("does each thing to that folder", async () => {
    const h = hands();
    const choices = folderChoices(folder, h);

    pick(choices, "newDoc").onPick?.();
    pick(choices, "newFolder").onPick?.();
    pick(choices, "rename").onPick?.();
    into(choices, "more", "import").onPick?.();
    pick(choices, "packFolder").onPick?.();
    pick(choices, "away").onPick?.();
    pick(choices, "drop").onPick?.();
    await flush();

    expect(h.newDoc).toHaveBeenCalledWith("f1");
    expect(h.makeFolderIn).toHaveBeenCalledWith("f1");
    expect(h.rename).toHaveBeenCalledWith(folder);
    expect(h.bringIn).toHaveBeenCalledWith("f1");
    expect(h.parcels.packUp).toHaveBeenCalledWith(["dev_a-0001", "dev_a-0002"], "Casa");
    expect(h.dropFolder).toHaveBeenCalledWith(folder);
    expect(sent()).toContain("folder_away");
    expect(h.changed).toHaveBeenCalled();
  });
});

describe("the menu inside AGENTS", () => {
  const withRoot = (h: ReturnType<typeof hands>) => {
    h.papers = { folders: [folder, agentsRoot, agentsClaude], docs: [] } as unknown as Papers;
    return h;
  };
  const keys = (choices: Choice[]) => choices.map((one) => one.key);

  it("offers Hide on Agents and every folder inside it, whatever the stage", () => {
    const h = withRoot(hands());
    for (const stage of ["unbrought", "brought", "syncs", null] as const) {
      expect(keys(folderChoices(agentsRoot, h, stage))).toContain("hide");
      expect(keys(folderChoices(agentsClaude, h, stage))).toContain("hide");
    }
    expect(keys(folderChoices(folder, h))).toContain("hide");
  });

  it("offers inside Agents only hiding and deleting, and no document", () => {
    const h = withRoot(hands());
    h.papers = {
      folders: [folder, agentsRoot, agentsClaude, agentsGlobal, ownFolder],
      docs: [],
    } as unknown as Papers;
    for (const stage of ["syncs", "brought", "unbrought", null] as const) {
      for (const one of [agentsClaude, agentsGlobal, ownFolder]) {
        expect(keys(folderChoices(one, h, stage))).toEqual(["hide", "drop"]);
      }
    }
    const shelved = { ...agentsClaude, away: true, archived: true } as unknown as Folded;
    const back = folderChoices(shelved, h, "brought");
    expect(keys(back)).toEqual(["hide", "away", "drop"]);
    expect(pick(back, "away").off).toBe(false);
  });

  it("deletes the folder from inside Agents", () => {
    const h = withRoot(hands());
    pick(folderChoices(agentsClaude, h, "syncs"), "drop").onPick?.();
    expect(h.dropFolder).toHaveBeenCalledWith(agentsClaude);
  });

  it("offers only Hide on an Agents with nothing brought", () => {
    const h = withRoot(hands());
    expect(keys(folderChoices(agentsRoot, h, "unbrought"))).toEqual(["hide"]);
  });

  it("offers no folder action on Agents itself, whatever its stage, and every one below it", () => {
    const h = withRoot(hands());
    for (const stage of ["unbrought", "brought", "syncs", null] as const) {
      const choices = keys(folderChoices(agentsRoot, h, stage));
      for (const one of [
        "newDoc",
        "newRule",
        "newFolder",
        "rename",
        "move",
        "agentsMore",
        "away",
        "drop",
      ])
        expect(choices).not.toContain(one);
    }
    const below = keys(folderChoices(agentsClaude, h));
    for (const one of ["newDiagram", "newFolder", "rename", "move", "import", "unpack", "packAll"])
      expect(below).not.toContain(one);
  });

  it("offers no sync choice on Agents nor on any folder, whatever stage it is given", () => {
    const h = withRoot(hands());
    for (const stage of ["unbrought", "brought", "syncs", null] as const) {
      expect(keys(folderChoices(agentsRoot, h, stage))).toEqual(["hide"]);
      for (const one of [folder, agentsClaude]) {
        const choices = keys(folderChoices(one, h, stage));
        expect(choices.filter((key) => key.startsWith("agents"))).toEqual([]);
        expect(choices).toContain("hide");
      }
    }
  });

  it("asks for the stage only inside Agents, and counts unknown as syncing", async () => {
    const at = { folders: [folder, agentsRoot, agentsClaude], docs: [] } as unknown as Papers;
    const then = vi.fn();
    stageFor(folder, at, then);
    expect(then).toHaveBeenLastCalledWith(null, null);
    expect(sent()).toEqual([]);
    stageFor(agentsClaude, at, then);
    await flush();
    expect(then).toHaveBeenLastCalledWith("syncs", {
      at: "assistant",
      id: "claude",
      name: "Claude",
      syncs: false,
    });
    stageFor(agentsRoot, at, then);
    await flush();
    expect(then).toHaveBeenLastCalledWith("syncs", expect.anything());
    agentsAnswer.now = () =>
      Promise.resolve({ folder: "a1", held: 0, consented: false, allOn: true, assistants: [] });
    stageFor(agentsRoot, at, then);
    await flush();
    expect(then).toHaveBeenLastCalledWith("unbrought", null);
    agentsAnswer.now = () =>
      Promise.resolve({ folder: "a1", held: 1, consented: false, allOn: true, assistants: [] });
    stageFor(agentsRoot, at, then);
    await flush();
    expect(then).toHaveBeenLastCalledWith("brought", { at: "root", syncs: false });
    agentsAnswer.now = () => Promise.reject({ code: "x" });
    stageFor(agentsRoot, at, then);
    await flush();
    expect(then).toHaveBeenLastCalledWith("syncs", null);
    agentsAnswer.now = () =>
      Promise.resolve({ folder: "a1", held: 0, consented: true, allOn: true, assistants: [] });
  });

  it("hides AGENTS under its own key, so the row stays hidden once its folder is made again", () => {
    showAll();
    const h = hands();
    h.papers = { folders: [folder, agentsRoot], docs: [] } as unknown as Papers;
    pick(folderChoices(agentsRoot, h, "brought"), "hide").onPick?.();
    expect(isHidden(AGENTS)).toBe(true);
    expect(isHidden("a1")).toBe(false);
    pick(folderChoices(agentsRoot, h, "brought"), "hide").onPick?.();
    expect(isHidden(AGENTS)).toBe(false);
  });

  const answering = (yes: boolean) => {
    const asked: unknown[] = [];
    asksSure((said, buttons) => {
      asked.push({ said, buttons });
      return Promise.resolve(yes);
    });
    return asked;
  };

  it("asks to stop syncing before hiding a syncing Agents, and stops first", async () => {
    const h = withRoot(hands());
    const asked = answering(true);
    pick(folderChoices(agentsRoot, h, "syncs"), "hide").onPick?.();
    await flush();
    expect(asked).toEqual([
      {
        said: "To hide Agents, first stop syncing. Your agent files are not touched.",
        buttons: { yes: "Stop syncing and hide", no: "Cancel" },
      },
    ]);
    expect(calls).toEqual([{ cmd: "agents_turn", args: { assistant: null, on: false } }]);
    expect(isHidden(AGENTS)).toBe(true);
    expect(h.changed).toHaveBeenCalled();
  });

  it("leaves Agents shown and syncing when the person cancels, the unknown stage asking too", async () => {
    const h = withRoot(hands());
    const asked = answering(false);
    pick(folderChoices(agentsRoot, h, null), "hide").onPick?.();
    pick(folderChoices(agentsClaude, h, "syncs"), "hide").onPick?.();
    await flush();
    expect(asked).toHaveLength(2);
    expect(calls).toEqual([]);
    expect(isHidden(AGENTS)).toBe(false);
    expect(isHidden("a2")).toBe(false);
  });

  it("hides a folder inside a syncing Agents only after stopping the sync", async () => {
    const h = withRoot(hands());
    answering(true);
    pick(folderChoices(agentsClaude, h, "syncs"), "hide").onPick?.();
    await flush();
    expect(calls).toEqual([{ cmd: "agents_turn", args: { assistant: null, on: false } }]);
    expect(isHidden("a2")).toBe(true);
  });

  it("never hides when stopping the sync fails", async () => {
    agentsAnswer.refuses = true;
    const h = withRoot(hands());
    answering(true);
    pick(folderChoices(agentsClaude, h, "syncs"), "hide").onPick?.();
    await flush();
    expect(isHidden("a2")).toBe(false);
    expect(h.fail).toHaveBeenCalled();
  });

  it("hides without asking once Agents does not sync, and shows again without asking", () => {
    const h = withRoot(hands());
    const asked = answering(true);
    pick(folderChoices(agentsClaude, h, "brought"), "hide").onPick?.();
    expect(isHidden("a2")).toBe(true);
    hide(AGENTS);
    pick(folderChoices(agentsRoot, h, "syncs"), "hide").onPick?.();
    expect(isHidden(AGENTS)).toBe(false);
    expect(asked).toEqual([]);
    expect(calls).toEqual([]);
  });
});

describe("the menu of a document", () => {
  it("offers the width of the text, in its own submenu", () => {
    const choice = pick(docChoices(doc, hands()), "measure");

    expect(choice.into?.choices).toHaveLength(4);
  });

  it("does each thing to that document", async () => {
    const h = hands();
    const choices = docChoices(doc, h);

    pick(choices, "newPage").onPick?.();
    into(choices, "move", "pageOf").into?.choices[0]?.onPick?.();
    into(choices, "copyAs", "asPlain").onPick?.();
    into(choices, "exportAs", "takeOut").onPick?.();
    into(choices, "exportAs", "packIt").onPick?.();
    into(choices, "copyAs", "copy").onPick?.();
    pick(choices, "lock").onPick?.();
    pick(choices, "away").onPick?.();
    pick(choices, "drop").onPick?.();
    await flush();
    await flush();

    expect(h.newDoc).toHaveBeenCalledWith(undefined, "d1");
    expect(h.hangIt).toHaveBeenCalledWith("d1", "d2");
    expect(h.parcels.packUp).toHaveBeenCalledWith(["dev_a-0001"], "Minuta");
    expect(h.open).toHaveBeenCalledWith("d9");
    expect(h.dropDoc).toHaveBeenCalledWith(doc);
    expect(h.noted).toHaveBeenCalledTimes(2);
    expect(sent()).toEqual(
      expect.arrayContaining(["doc_export", "doc_copy", "doc_lock", "doc_away"]),
    );
  });

  it("shows the earlier versions of that document, by its file and whatever its state", () => {
    for (const one of [doc, { ...doc, locked: true }, { ...doc, away: true, archived: true }]) {
      const h = hands();
      const choice = pick(docChoices(one as Filed, h), "history");
      expect(choice.label).toBe(t("earlierList"));
      choice.onPick?.();
      expect(h.history).toHaveBeenCalledExactlyOnceWith("dev_a-0001");
    }
  });

  it("copies the link of that document and says so", async () => {
    const h = hands();

    into(docChoices(other, h), "copyAs", "asLink").onPick?.();
    await flush();

    expect(linking.files).toEqual(["dev_a-0002"]);
    expect(h.noted).toHaveBeenCalledWith(t("linkCopied"));
    expect(h.fail).not.toHaveBeenCalled();
  });

  it("reports a link that could not be copied instead of saying it was", async () => {
    const h = hands();
    linking.refuses = true;

    into(docChoices(doc, h), "copyAs", "asLink").onPick?.();
    await flush();

    expect(h.fail).toHaveBeenCalledWith({ code: "noClipboard" });
    expect(h.noted).not.toHaveBeenCalled();
  });

  it("brings an archived document back instead of putting it away", () => {
    const h = hands();

    pick(docChoices({ ...doc, archived: true } as Filed, h), "away").onPick?.();

    expect(h.bringBack).toHaveBeenCalled();
    expect(sent()).not.toContain("doc_away");
  });

  it("offers the PDF only for the document on screen", () => {
    const h = hands();

    const away = into(docChoices(other, h), "exportAs", "seePdf");
    const here = into(docChoices(doc, h), "exportAs", "seePdf");

    expect(away.hint).toBe(t("openToExport"));
    away.onPick?.();
    expect(h.failWith).toHaveBeenCalledWith(t("openToExport"));
    expect(here.hint).toBeUndefined();
  });

  it("leaves out what the one that draws it hides, and nothing that keeps the words", () => {
    const every = ["new-page", "move", "duplicate", "languages", "width"] as const;
    const whole = docChoices(doc, hands());
    const left = docChoices(doc, hands(), false, {}, every);

    expect(left.map((one) => one.key)).toEqual([
      "copyAs",
      "exportAs",
      "history",
      "lock",
      "away",
      "drop",
    ]);
    expect(left[0]?.apart).toBeFalsy();
    const copies = pick(left, "copyAs").into?.choices ?? [];
    expect(copies.map((one) => one.key)).toEqual(["asPlain", "asLink"]);
    expect(copies[0]?.apart).toBeFalsy();
    expect(pick(whole, "copyAs").into?.choices.map((one) => one.key)).toContain("copy");
    expect(docChoices(doc, hands(), false, { common: true }, every).map((one) => one.key)).toEqual(
      whole.map((one) => one.key).filter((key) => key !== "newPage"),
    );
  });

  it("offers the idea board only its shelving, hiding it and its deletion", () => {
    openCarriers();
    const board = docChoices(doc, hands(), true);

    expect(board.map((one) => one.key)).toEqual(["history", "away", "hide", "drop"]);
    expect(board[0]?.apart).toBe(false);
  });
});

describe("the menus of the folders and documents of the computers in Agents", () => {
  const mineFolder = {
    ...agentsClaude,
    id: "m1",
    name: "desk",
    parent: "a1",
    agents: { computer: "Desk", mine: true, room: false },
  } as unknown as Folded;
  const mineClaude = {
    ...agentsClaude,
    id: "m2",
    parent: "m1",
    agents: { mine: true, room: true },
  } as unknown as Folded;
  const theirFolder = {
    ...agentsClaude,
    id: "o1",
    name: "laptop",
    parent: "a1",
    agents: { computer: "Laptop", mine: false, room: false },
  } as unknown as Folded;
  const theirClaude = {
    ...agentsClaude,
    id: "o2",
    parent: "o1",
    agents: { mine: false, room: true },
  } as unknown as Folded;
  const theirRule = { ...doc, id: "d3", file: "dev_a-0003", folder: "o2" } as unknown as Filed;
  const mineRule = { ...doc, id: "d4", file: "dev_a-0004", folder: "m2" } as unknown as Filed;

  const inComputers = () => {
    const h = hands();
    h.papers = {
      folders: [folder, agentsRoot, mineFolder, mineClaude, theirFolder, theirClaude],
      docs: [theirRule, mineRule],
    } as unknown as Papers;
    return h;
  };
  const keys = (choices: Choice[]) => choices.map((one) => one.key);

  it("offers only Hide on every folder of another computer, whatever the stage", () => {
    const h = inComputers();
    for (const stage of ["syncs", "brought", null] as const) {
      expect(keys(folderChoices(theirFolder, h, stage))).toEqual(["hide"]);
      expect(keys(folderChoices(theirClaude, h, stage))).toEqual(["hide"]);
    }
  });

  it("hides the folder of another computer and nothing else", () => {
    const h = inComputers();
    pick(folderChoices(theirClaude, h, "brought"), "hide").onPick?.();
    expect(isHidden("o2")).toBe(true);
    expect(calls).toEqual([]);
  });

  it("offers on a document of another computer only to move, copy as text or link and take out", () => {
    const h = inComputers();
    const choices = docChoices(theirRule, h);
    expect(keys(choices)).toEqual(["move", "copyAs", "takeOut", "history"]);
    const copies = pick(choices, "copyAs").into?.choices ?? [];
    expect(keys(copies)).toEqual(["asPlain", "asLink"]);
    expect(copies[0]?.apart).toBeFalsy();
    expect(keys(choices)).not.toContain("drop");
  });

  it("offers on a document of this computer to move, copy as text or link, take out, archive and delete", () => {
    const h = inComputers();
    const choices = docChoices(mineRule, h);
    expect(keys(choices)).toEqual(["move", "copyAs", "takeOut", "history", "away", "drop"]);
    const copies = pick(choices, "copyAs").into?.choices ?? [];
    expect(keys(copies)).toEqual(["asPlain", "asLink"]);
    expect(copies[0]?.apart).toBeFalsy();
  });

  it("keeps the lock on a locked document of this computer so it can be lifted", () => {
    const h = inComputers();
    const locked = { ...mineRule, locked: true } as Filed;
    expect(keys(docChoices(locked, h))).toEqual([
      "move",
      "copyAs",
      "takeOut",
      "history",
      "lock",
      "away",
      "drop",
    ]);
    expect(keys(docChoices(mineRule, h))).not.toContain("lock");
  });

  it("offers on the folders of this computer only hiding and deleting", () => {
    const h = inComputers();
    for (const one of [mineFolder, mineClaude]) {
      expect(keys(folderChoices(one, h, "syncs"))).toEqual(["hide", "drop"]);
    }
  });

  it("offers a common document in Agents all but what would make another one there", () => {
    const h = inComputers();
    const plain = { ...mineRule, id: "d9", file: "dev_a-0009", folder: "f1" } as unknown as Filed;
    h.papers = {
      ...h.papers,
      folders: [...h.papers.folders, folder],
      docs: [...h.papers.docs, plain],
    } as unknown as Papers;
    const full = docChoices(plain, h);
    const inside = (all: Choice[], key: string) => keys(pick(all, key).into?.choices ?? []);
    expect(full.length).toBeGreaterThan(5);
    expect(keys(full)).toContain("newPage");
    expect(inside(full, "copyAs")).toContain("copy");
    expect(inside(full, "languages")).toContain("translate");
    for (const one of [mineRule, theirRule]) {
      const left = docChoices(one, h, false, { common: true });
      expect(keys(left)).toEqual(keys(full).filter((key) => key !== "newPage"));
      expect(inside(left, "copyAs")).toEqual(inside(full, "copyAs").filter((k) => k !== "copy"));
      expect(inside(left, "languages")).toEqual(
        inside(full, "languages").filter((k) => k !== "translate"),
      );
      expect(inside(left, "languages").length).toBeGreaterThan(0);
      for (const folder of ["a1", "m1", "m2", "o1", "o2"])
        expect(inside(left, "move")).not.toContain(folder);
    }
    expect(keys(docChoices(mineRule, h, false, { common: true }))).toContain("measure");
  });

  it("leaves an agent's file as it was while it is not told to be common", () => {
    const h = inComputers();
    expect(keys(docChoices(theirRule, h, false, {}))).toEqual([
      "move",
      "copyAs",
      "takeOut",
      "history",
    ]);
    expect(keys(docChoices(mineRule, h, false, {}))).toEqual([
      "move",
      "copyAs",
      "takeOut",
      "history",
      "away",
      "drop",
    ]);
  });

  it("offers no text width on an agent's file, which shows as its card", () => {
    const h = inComputers();
    expect(keys(docChoices(mineRule, h))).not.toContain("measure");
    expect(keys(docChoices(theirRule, h))).not.toContain("measure");
  });
});

describe("moving inside Agents asks first", () => {
  const claude = { ...agentsClaude, id: "a2" } as unknown as Folded;
  const preview = {
    from: { is: "everyone" },
    to: { is: "mine" },
    docs: [{ title: "Minuta", file: "AGENTS.md", here: "keeps" }],
    older: [],
  };
  const inAgents = () => {
    const h = hands();
    h.papers = { folders: [folder, agentsRoot, claude], docs: [doc] } as unknown as Papers;
    return h;
  };
  const files = () => sent().filter((cmd) => cmd === "doc_file" || cmd === "folder_file");
  const land = (choices: Choice[]) => pick(pick(choices, "move").into?.choices ?? [], "a2");

  it("does not move a document when the answer is no", async () => {
    movingAnswer.now = preview;
    const asked: string[] = [];
    asksSure((said) => {
      asked.push(said);
      return Promise.resolve(false);
    });
    const h = inAgents();
    land(docChoices(doc, h, false, { file: true })).onPick?.();
    await flush();
    expect(asked).toHaveLength(1);
    expect(sent().filter((cmd) => cmd === "agents_moving")).toHaveLength(1);
    expect(files()).toEqual([]);
    expect(h.changed).not.toHaveBeenCalled();
  });

  it("moves a document when the answer is yes", async () => {
    movingAnswer.now = preview;
    asksSure(() => Promise.resolve(true));
    const h = inAgents();
    land(docChoices(doc, h, false, { file: true })).onPick?.();
    await flush();
    expect(files()).toEqual(["doc_file"]);
    expect(h.changed).toHaveBeenCalledTimes(1);
  });

  it("offers Agents as a place only to an agent's file", () => {
    const h = inAgents();
    const offered = (file: boolean) =>
      (pick(docChoices(doc, h, false, { file }), "move").into?.choices ?? []).map((one) => one.key);
    expect(offered(true)).toContain("a2");
    expect(offered(false)).not.toContain("a1");
    expect(offered(false)).not.toContain("a2");
  });

  it("never offers Agents as a place for a plain folder, which it does not take", () => {
    const h = inAgents();
    const offered = (pick(folderChoices(folder, h), "move").into?.choices ?? []).map(
      (one) => one.key,
    );
    expect(offered).not.toContain("a2");
  });

  it("moves without asking when the core has nothing to say", async () => {
    const asked = vi.fn(() => Promise.resolve(false));
    asksSure(asked);
    const h = inAgents();
    land(docChoices(doc, h, false, { file: true })).onPick?.();
    await flush();
    expect(asked).not.toHaveBeenCalled();
    expect(files()).toEqual(["doc_file"]);
  });
});

describe("the one shape of the menus", () => {
  const keysOf = (choices: Choice[]) => choices.map((one) => one.key);

  it("keeps the same choices in the same order for every kind of document", () => {
    const h = hands();
    const page = { ...other, pageOf: "d1" } as Filed;
    const shapes = [
      doc,
      { ...doc, locked: true },
      { ...doc, away: true, archived: true },
      { ...doc, away: true },
      page,
    ].map((one) => keysOf(docChoices(one as Filed, h)));

    for (const shape of shapes) expect(shape).toEqual(shapes[0]);
  });

  it("keeps a choice that does not apply in its place, with the reason, and refuses on pick", () => {
    const h = hands();
    const locked = docChoices({ ...doc, locked: true } as Filed, h);

    for (const key of ["newPage", "drop"]) {
      const one = pick(locked, key);
      expect(one.hint).toBe(t("lockedSaid"));
      expect(one.into).toBeUndefined();
      one.onPick?.();
    }
    expect(h.failWith).toHaveBeenCalledTimes(2);
    expect(h.failWith).toHaveBeenCalledWith(t("lockedSaid"));
    expect(h.dropDoc).not.toHaveBeenCalled();
    expect(h.newDoc).not.toHaveBeenCalled();
  });

  it("keeps the choices of a folder in the archive in place and refuses what it cannot do", () => {
    const h = hands();
    const shelved = { ...folder, away: true, archived: true } as unknown as Folded;
    const live = folderChoices(folder, h);
    const kept = folderChoices(shelved, h);

    expect(keysOf(kept)).toEqual(keysOf(live));
    for (const key of ["newDoc", "newFolder", "more", "rename", "move"]) {
      expect(pick(kept, key).hint).toBe(t("inArchiveSaid"));
      pick(kept, key).onPick?.();
    }
    expect(h.failWith).toHaveBeenCalledTimes(5);
    expect(h.newDoc).not.toHaveBeenCalled();
    expect(h.rename).not.toHaveBeenCalled();
  });

  it("keeps a folder with nothing in it from offering to export it", () => {
    const h = hands();
    h.papers = { folders: [folder], docs: [] } as unknown as Papers;
    const one = pick(folderChoices(folder, h), "packFolder");

    expect(one.hint).toBe(t("folderEmptySaid"));
    one.onPick?.();
    expect(h.parcels.packUp).not.toHaveBeenCalled();
  });

  it("keeps a diary book to copy, export and archive, and Ideas to archive, hide and delete", () => {
    openCarriers();
    const h = hands();
    const book = { ...doc, id: "b1", file: "dev_a-0003", diary: true } as unknown as Filed;
    h.papers = { folders: [folder], docs: [doc, book] } as unknown as Papers;

    expect(keysOf(docChoices(book, h))).toEqual(["copyAs", "exportAs", "history", "away"]);
    expect(keysOf(docChoices(doc, h, true))).toEqual(["history", "away", "hide", "drop"]);
  });

  it("keeps Ideas to archive and delete in the menu, with why they refuse, and refuses on pick", async () => {
    openCarriers();
    await placesRules();
    const h = hands();
    const board = docChoices(doc, h, true);

    for (const key of ["away", "drop"]) {
      const one = pick(board, key);
      expect(one.hint).toBe(t("ideasStay"));
      one.onPick?.();
    }
    expect(h.failWith).toHaveBeenCalledTimes(2);
    expect(h.failWith).toHaveBeenCalledWith(t("ideasStay"));
    expect(h.dropDoc).not.toHaveBeenCalled();
    expect(pick(board, "hide").hint).toBeUndefined();
  });

  it("leaves duplicating a diary book out of its menu", async () => {
    openCarriers();
    await placesRules();
    const h = hands();
    const book = { ...doc, id: "b1", file: "dev_a-0003", diary: true } as unknown as Filed;
    h.papers = { folders: [folder], docs: [doc, book] } as unknown as Papers;
    const all = docChoices(book, h);

    expect(keysIn(all, "copyAs")).not.toContain("copy");
    expect(into(all, "copyAs", "asLink").hint).toBeUndefined();
    expect(pick(all, "away").hint).toBeUndefined();
  });

  it("notes no trouble by opening a menu that says why something does not apply", async () => {
    await placesRules();
    docChoices(doc, hands(), true);
    expect(sent().filter((cmd) => cmd.includes("trouble"))).toEqual([]);
  });

  it("lets an archived sheet that was Ideas once come back", () => {
    const h = hands();
    const back = pick(docChoices({ ...doc, archived: true, away: true } as Filed, h, true), "away");
    expect(back.hint).toBeUndefined();
  });
});

const keysIn = (all: Choice[], key: string) =>
  (pick(all, key).into?.choices ?? []).map((one) => one.key);

describe("the menu of a book or of the Ideas sheet that nobody draws", () => {
  const keysOf = (choices: Choice[]) => choices.map((one) => one.key);

  it("is the one of any document but for what would make another one there", async () => {
    await placesRules();
    setOpen([]);
    const h = hands();
    const book = { ...doc, id: "b1", file: "dev_a-0003", diary: true } as unknown as Filed;
    h.papers = { folders: [folder], docs: [doc, book] } as unknown as Papers;
    const kept = (choices: Choice[]) =>
      keysOf(choices).filter((key) => key !== "newPage" && key !== "languages");
    const plain = kept(docChoices(other, h));

    for (const [one, board] of [
      [book, false],
      [doc, true],
    ] as const) {
      const all = docChoices(one, h, board);
      expect(kept(all)).toEqual(plain);
      expect(keysOf(all)).not.toContain("newPage");
      expect(keysIn(all, "copyAs")).not.toContain("copy");
    }
  });

  it("still refuses what the rules of its place refuse, with why", async () => {
    await placesRules();
    setOpen([]);
    const h = hands();
    const book = { ...doc, id: "b1", file: "dev_a-0003", diary: true } as unknown as Filed;
    h.papers = { folders: [folder], docs: [doc, book] } as unknown as Papers;

    expect(pick(docChoices(book, h), "move").hint).toBe(t("diaryStaysPut"));
    expect(pick(docChoices(doc, h, true), "drop").hint).toBe(t("ideasStay"));
  });
});

describe("the lock of a book or of the Ideas sheet that a plugin draws", () => {
  const book = { ...doc, id: "b1", file: "dev_a-0003", diary: true } as unknown as Filed;

  it.each([
    ["a diary book", book, false],
    ["the Ideas sheet", doc, true],
  ] as [string, Filed, boolean][])("is offered on %s only while it is locked", (_, one, board) => {
    openCarriers();
    const h = hands();
    h.papers = { folders: [folder], docs: [doc, book] } as unknown as Papers;
    const locked = { ...one, locked: true } as Filed;

    expect(docChoices(one, h, board).map((choice) => choice.key)).not.toContain("lock");
    expect(docChoices(locked, h, board).map((choice) => choice.key)).toContain("lock");
  });
});

describe("a document that went to the archive with its task", () => {
  const gone = { ...doc, away: true, goneWithTask: true } as Filed;

  it("says it went with its task, not that a folder is away, for what it cannot do", () => {
    const h = hands();
    const choices = docChoices(gone, h);

    for (const key of ["move", "lock", "drop"]) {
      const one = pick(choices, key);
      expect(one.hint).toBe(t("goneWithTask"));
      one.onPick?.();
    }
    expect(h.failWith).toHaveBeenCalledTimes(3);
    expect(h.failWith).toHaveBeenCalledWith(t("goneWithTask"));
    expect(h.failWith).not.toHaveBeenCalledWith(t("folderIsAway"));
    expect(h.dropDoc).not.toHaveBeenCalled();
  });

  it("still says a folder is away for a document its folder holds", () => {
    const h = hands();
    expect(pick(docChoices({ ...doc, away: true } as Filed, h), "drop").hint).toBe(
      t("folderIsAway"),
    );
  });
});
