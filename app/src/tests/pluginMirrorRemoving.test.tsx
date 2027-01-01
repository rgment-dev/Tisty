import { act, cleanup, render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { Kept } from "../api/pluginKeeping";
import type { KeptMirror, MirrorRemoval } from "../api/pluginMirrors";
import { adopt, perCount, t } from "../locales";
import PluginMirrorsKept from "../ui/PluginMirrorsKept";
import { SETTLES_MS } from "../ui/settled";

const ipc = vi.hoisted(() => ({
  all: [] as unknown[],
  removal: {} as object,
  asked: [] as unknown[],
  stays: false,
}));

interface Args {
  readonly sheet: string;
  readonly asked: { readonly mirror: string; readonly remove: boolean };
}

vi.mock("@tauri-apps/api/core", () => ({
  invoke: async (cmd: string, args: Args) => {
    if (cmd === "plugin_mirrors_kept") return ipc.all;
    if (cmd === "plugin_mirror_removal") {
      ipc.asked.push(args.asked);
      const { remove } = args.asked;
      return { ...ipc.removal, sheet: String(remove), removes: remove, goes: remove ? 1 : 0 };
    }
    if (cmd === "plugin_mirror_remove") {
      ipc.asked.push(args.sheet);
      if (ipc.stays) throw { code: "undoneHalf" };
    }
    return null;
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: async () => () => {} }));

const removal: Omit<MirrorRemoval, "sheet" | "removes" | "goes"> = {
  whole: true,
  halts: false,
  of: [],
  docs: 1,
  places: [{ title: "Notes", at: "D:\\work\\out" }],
  pieces: 0,
  stays: 0,
  some: [],
  more: 0,
  mayTake: true,
};

const one: KeptMirror = {
  mirror: "one",
  what: {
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
        chosen: { title: "Notes", at: "D:\\work\\out", state: "ready", brings: true, endings: [] },
        notHere: false,
      },
    ],
  },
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
};

const user = userEvent.setup();
const removed = vi.fn();
const press = (name: string) => user.click(screen.getByRole("button", { name }));
const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
const words = () => document.body.textContent ?? "";

const opened = async () => {
  const kept = { row: { name: "Acme", provenance: "loose" } } as unknown as Kept;
  const acts = { working: false, onPause: () => {}, onPlaced: () => {}, onRemoved: removed };
  render(<PluginMirrorsKept id="acme" kept={kept} {...acts} />);
  await act(async () => {});
  await press("Quitar: Notes");
  screen.getByRole("dialog", { name: t("pluginMirrorsRemoveTitle") });
  await settle();
};

beforeEach(() => {
  adopt("es");
  ipc.all = [one];
  ipc.removal = removal;
  ipc.asked = [];
  ipc.stays = false;
  removed.mockClear();
});
afterEach(cleanup);

describe("removing a mirror in the settings of its plugin", () => {
  it("asks first, and leaves its files unless the person marks them", async () => {
    await opened();
    expect(words()).toContain(t("pluginUndoStays"));
    expect(ipc.asked).toEqual([{ mirror: "one", remove: false }]);
    await press(t("pluginUndoYes"));
    expect(ipc.asked).toEqual([{ mirror: "one", remove: false }, "false"]);
    expect(removed).toHaveBeenCalledOnce();
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("shows what goes once they are marked, and takes only a yes to that", async () => {
    await opened();
    await user.click(screen.getByRole("checkbox", { name: t("pluginMirrorsRemoveFiles") }));
    expect(words()).toContain(perCount("pluginUndoTakes", 1));
    const yes = screen.getByRole<HTMLButtonElement>("button", { name: t("pluginUndoFilesYes") });
    expect(yes.disabled).toBe(true);
    await settle();
    await user.click(yes);
    const asked = [{ mirror: "one", remove: false }, { mirror: "one", remove: true }, "true"];
    expect(ipc.asked).toEqual(asked);
  });

  it("offers to take no files away when Tisty may not", async () => {
    ipc.removal = { ...removal, mayTake: false };
    await opened();
    expect(screen.queryByRole("checkbox")).toBeNull();
  });

  it("says what could not go, and offers only to close", async () => {
    ipc.stays = true;
    await opened();
    await press(t("pluginUndoYes"));
    expect(screen.getByRole("alert").textContent).toBe(t("undoneHalf"));
    expect(screen.queryByRole("checkbox")).toBeNull();
    expect(removed).not.toHaveBeenCalled();
    await press(t("close"));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});
