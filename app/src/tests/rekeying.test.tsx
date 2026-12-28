import { act, render, screen, waitFor, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { SealShown, SealTold } from "../core";
import { PHONE_JOINING } from "../featureFlags";
import { t } from "../locales";
import { plainly } from "../refusal";
import { asksSure } from "../sure";
import { RowsContext } from "../ui/RowNotes";
import Sealing from "../ui/Sealing";
import { useCards } from "../ui/useCards";
import { asksOnScreen } from "./askedOnScreen";

const ipc = vi.hoisted(() => ({
  calls: [] as string[],
  shown: null as unknown,
  status: null as unknown,
  room: null as unknown,
  left: [] as unknown[],
  damaged: [] as { at: string; name: string; on: string[] }[],
  finished: 0,
  refuse: {} as Record<string, string>,
}));

const bus = vi.hoisted(() => ({
  heard: new Map<string, ((said: { payload: unknown }) => void)[]>(),
}));

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string) => {
    ipc.calls.push(cmd);
    if (ipc.refuse[cmd]) return Promise.reject({ code: ipc.refuse[cmd] });
    if (cmd === "sync_state") return Promise.resolve({ mode: "cloud", cloudProvider: "onedrive" });
    if (cmd === "cloud_status") return Promise.resolve(ipc.status);
    if (cmd === "sealing_shown") return Promise.resolve(ipc.shown);
    if (cmd === "rekey_room") return Promise.resolve(ipc.room);
    if (cmd === "sealing_damaged") return Promise.resolve(ipc.damaged);
    if (cmd === "rekey_finish") return Promise.resolve(ipc.finished);
    if (cmd === "rekey_left") {
      const next = ipc.left.length > 1 ? ipc.left.shift() : ipc.left[0];
      return next === "unread" ? Promise.reject({ code: "cloudLost" }) : Promise.resolve(next);
    }
    if (cmd === "sealing_heard") return Promise.resolve([]);
    return Promise.resolve(null);
  },
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: (named: string, fn: (said: { payload: unknown }) => void) => {
    bus.heard.set(named, [...(bus.heard.get(named) ?? []), fn]);
    return Promise.resolve(() => {});
  },
}));

vi.mock("@tauri-apps/plugin-dialog", () => ({
  save: () => Promise.resolve(null),
  ask: () => Promise.resolve(true),
}));

const sealed: SealShown = {
  cloud: "onedrive",
  state: "sealed",
  joined: true,
  held: true,
  confirmed: true,
  phraseElsewhere: false,
  behind: [],
  turning: null,
  orphan: false,
  turned: 0,
  rekey: [],
  keyLeft: null,
};

const turnedOnce: SealShown = { ...sealed, turned: 1, rekey: null };

const copying: SealTold = {
  turn: "rekey",
  step: "copying",
  done: 40,
  left: 60,
  refused: 0,
  stopped: false,
  why: null,
};

const status = (over: Record<string, unknown> = {}) => ({
  provider: "onedrive",
  account: "a",
  email: "a@example.invalid",
  joined: true,
  unitsSpent: 0,
  unitsADay: 0,
  bytesSpent: 0,
  bytesADay: 0,
  pausedHere: false,
  owed: 0,
  last: { at: 1, code: "ok", left: 0, names: [] },
  ...over,
});

const sent = (cmd: string) => ipc.calls.filter((one) => one === cmd);

function Shell({ onSync, round }: { onSync?: () => void; round?: string }) {
  const cards = useCards(() => {});
  return (
    <RowsContext.Provider value={cards}>
      <Sealing
        round={round}
        busy={cards.busy}
        run={cards.run}
        tell={cards.tell}
        fail={cards.fail}
        onChanged={() => {}}
        onSync={onSync}
      />
    </RowsContext.Provider>
  );
}

const heard = (told: SealTold) =>
  act(() => {
    for (const fn of bus.heard.get("sealing") ?? []) fn({ payload: told });
  });

const button = (name: string) => screen.queryByRole("button", { name });

const isOff = (name: string) => screen.getByRole("button", { name }).hasAttribute("disabled");

const openBefore = async () => {
  await userEvent.click(await screen.findByRole("button", { name: "Encrypt again…" }));
  return screen.findByRole("dialog");
};

const turning = async (told: SealTold) => {
  ipc.shown = { ...sealed, state: "turning", turning: told };
  render(<Shell />);
  await screen.findByText("Encrypting your cloud again");
};

beforeEach(() => {
  ipc.calls.length = 0;
  ipc.shown = sealed;
  ipc.status = status();
  ipc.room = { free: 10_000_000_000, needed: 2_000_000 };
  ipc.left = [0];
  ipc.damaged = [];
  ipc.finished = 0;
  ipc.refuse = {};
  bus.heard.clear();
  asksSure(() => Promise.resolve(true));
});

describe("the offer to encrypt again", () => {
  it.each([
    ["no old computer", []],
    ["an old computer", ["Old laptop"]],
  ])("is made with %s, and says why naming the provider", async (_, rekey) => {
    ipc.shown = { ...sealed, rekey };
    render(<Shell />);

    expect(await screen.findByRole("button", { name: "Encrypt again…" })).toBeTruthy();
    expect(screen.getByText(/OneDrive may have kept that message/)).toBeTruthy();
  });

  it.each([
    ["null", null],
    ["absent", undefined],
  ])("is not made when rekey is %s", async (_, rekey) => {
    ipc.shown = { ...sealed, rekey };
    render(<Shell />);

    await screen.findByText("Your cloud is encrypted");
    expect(button("Encrypt again…")).toBeNull();
  });

  it.each([
    ["does not keep the phrase", { held: false, confirmed: false, phraseElsewhere: true }],
    ["never confirmed it", { confirmed: false }],
  ])("is not made on a computer that %s", async (_, over) => {
    ipc.shown = { ...sealed, ...over };
    render(<Shell />);

    await screen.findByText("Your cloud is encrypted");
    expect(button("Encrypt again…")).toBeNull();
  });
});

describe("the card of a cloud whose key never changed", () => {
  it.each([
    ["offered again", []],
    ["not offered again", null],
  ])("shows no stray zero when %s", async (_, rekey) => {
    ipc.shown = { ...sealed, rekey };
    const { container } = render(<Shell />);

    await screen.findByText("Your cloud is encrypted");
    expect(container.textContent).not.toContain("0");
  });
});

describe("before encrypting again", () => {
  it("says what is good to know, and begins through the commands of its own", async () => {
    render(<Shell />);
    const dialog = await openBefore();

    expect(await within(dialog).findByText("There is room in OneDrive")).toBeTruthy();
    expect(within(dialog).getByText("Your phrase is confirmed")).toBeTruthy();
    expect(within(dialog).getByText("Your computers are up to date")).toBeTruthy();
    const known = [
      /Your phrase is the same/,
      /OneDrive may have kept copies/,
      /takes twice the room/,
      /bring the whole cloud again/,
      /you cannot decrypt this cloud from here.*move to a folder on your computer/,
    ];
    for (const one of known) expect(within(dialog).getByText(one)).toBeTruthy();
    expect(within(dialog).queryByText(/scan a computer's code again/) !== null).toBe(PHONE_JOINING);

    await userEvent.click(within(dialog).getByRole("button", { name: "Encrypt again" }));

    await waitFor(() => expect(sent("rekey_begin")).toHaveLength(1));
    expect(sent("rekey_room")).toHaveLength(1);
    expect(sent("sealing_room")).toHaveLength(0);
    expect(sent("sealing_begin")).toHaveLength(0);
  });

  it.each([
    [
      "an unencrypted copy is left",
      { plainLeft: true },
      "Delete first the unencrypted copy that is still in OneDrive",
    ],
    ["a computer is too old", { rekey: ["Old laptop"] }, "Old laptop runs an older Tisty"],
  ])("will not begin while %s", async (_, over, why) => {
    ipc.shown = { ...sealed, ...over };
    render(<Shell />);
    const dialog = await openBefore();

    await within(dialog).findByText("There is room in OneDrive");
    expect(within(dialog).getByText(why)).toBeTruthy();
    expect(isOff("Encrypt again")).toBe(true);
  });

  it("begins with files left unencrypted for good, and says how many another key does not protect", async () => {
    ipc.shown = { ...sealed, plainLeft: true, plainKept: 3 };
    render(<Shell />);
    const dialog = await openBefore();

    await within(dialog).findByText("There is room in OneDrive");
    expect(within(dialog).getByText(/Files still unencrypted in OneDrive: 3\./)).toBeTruthy();
    expect(within(dialog).queryByText(/Delete first the unencrypted copy/)).toBeNull();
    expect(isOff("Encrypt again")).toBe(false);
  });

  it("names no file left unencrypted when there is none", async () => {
    ipc.shown = { ...sealed, plainLeft: false, plainKept: 0 };
    render(<Shell />);
    const dialog = await openBefore();

    await within(dialog).findByText("There is room in OneDrive");
    expect(within(dialog).queryByText(/still unencrypted/)).toBeNull();
  });

  it("stops being ready if the phrase is no longer confirmed while it is open", async () => {
    const { rerender } = render(<Shell round="12:30" />);
    const dialog = await openBefore();
    await within(dialog).findByText("There is room in OneDrive");

    ipc.shown = { ...sealed, confirmed: false };
    rerender(<Shell round="12:31" />);

    expect(await within(dialog).findByText("Your phrase is not confirmed yet")).toBeTruthy();
    expect(isOff("Encrypt again")).toBe(true);
  });

  it("will not begin without room", async () => {
    ipc.room = { free: 1_000, needed: 2_000_000 };
    render(<Shell />);
    await openBefore();

    expect(await screen.findByText("There is not enough room in OneDrive")).toBeTruthy();
    expect(isOff("Encrypt again")).toBe(true);
  });

  it("will not begin when the room cannot be read", async () => {
    ipc.refuse = { rekey_room: "cloudLost" };
    render(<Shell />);
    await openBefore();

    expect(await screen.findByText(/could not look at the room in OneDrive/)).toBeTruthy();
    expect(isOff("Encrypt again")).toBe(true);
  });

  it("begins when the cloud does not say how much room is left", async () => {
    ipc.room = { free: null, needed: 2_000_000 };
    render(<Shell />);
    await openBefore();

    expect(await screen.findByText(/does not say how much room is left/)).toBeTruthy();
    expect(isOff("Encrypt again")).toBe(false);
  });

  it("closes on Not now without beginning", async () => {
    render(<Shell />);
    await openBefore();

    await userEvent.click(screen.getByRole("button", { name: "Not now" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("rekey_begin")).toHaveLength(0);
  });

  it.each(["sealingTurned", "sealingPlainFirst", "cloudKeyLeft", "sealingBehind"])(
    "says in its own words why %s refused it",
    async (code) => {
      const said = plainly({ code });
      expect(said).not.toBe(plainly({ code: "internal" }));
      ipc.refuse = { rekey_begin: code };
      render(<Shell />);
      await openBefore();
      await screen.findByText("There is room in OneDrive");

      await userEvent.click(screen.getByRole("button", { name: "Encrypt again" }));

      expect(await screen.findByText(said)).toBeTruthy();
    },
  );
});

describe("encrypting again under way", () => {
  it("counts the copy under a title and steps of its own", async () => {
    await turning(copying);

    expect(screen.getByText("40 files copied, 60 left")).toBeTruthy();
    expect(screen.getByText("Switch to the new key")).toBeTruthy();
    expect(screen.getByText(t("rekeyWipe"))).toBeTruthy();
    expect(screen.queryByText("Decrypting your cloud")).toBeNull();
  });

  it("says what stays as it was until it switches to the new key", async () => {
    await turning(copying);

    expect(screen.getByText(t("rekeyIntact"))).toBeTruthy();
    expect(screen.queryByText(t("sealIntact"))).toBeNull();
  });

  it.each(["on", "off"] as const)("keeps the usual promise when turning %s", async (turn) => {
    ipc.shown = { ...sealed, state: "turning", turning: { ...copying, turn } };
    render(<Shell />);

    expect(await screen.findByText(t("sealIntact"))).toBeTruthy();
    expect(screen.queryByText(t("rekeyIntact"))).toBeNull();
  });

  it("says when it is closing and why it waits", async () => {
    await turning(copying);

    await heard({ ...copying, step: "settling", done: 0, left: 3 });
    expect(screen.getByText("3 changes left to bring over")).toBeTruthy();

    await heard({ ...copying, waiting: "offline" });
    expect(screen.getByRole("status").textContent).toMatch(/connection is back/);
  });

  it("offers to try again once stopped", async () => {
    await turning({ ...copying, stopped: true });

    await userEvent.click(screen.getByRole("button", { name: "Try again" }));

    await waitFor(() => expect(sent("sealing_resume")).toHaveLength(1));
  });

  it("cancels once confirmed", async () => {
    asksOnScreen();
    await turning(copying);

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    await userEvent.click(await screen.findByRole("button", { name: "Yes, cancel" }));

    await waitFor(() => expect(sent("sealing_cancel")).toHaveLength(1));
  });

  it("goes on when the answer is to keep going", async () => {
    asksOnScreen();
    await turning(copying);

    await userEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(await screen.findByText(t("sealCancelSure"))).toBeTruthy();
    await userEvent.click(screen.getByRole("button", { name: "No, keep going" }));

    await waitFor(() => expect(screen.queryByText(t("sealCancelSure"))).toBeNull());
    expect(sent("sealing_cancel")).toHaveLength(0);
    expect(button("Cancel")).toBeTruthy();
  });

  it("can no longer be cancelled while the old copy is deleted", async () => {
    await turning({ ...copying, step: "wiping", done: 7, left: 5 });

    expect(screen.getByText("7 files deleted, 5 left")).toBeTruthy();
    expect(screen.getByText(/this can no longer be cancelled/)).toBeTruthy();
    expect(button("Cancel")).toBeNull();
    expect(button("Try again")).toBeNull();
  });

  it("only offers to try again when stopped while deleting", async () => {
    await turning({ ...copying, step: "wiping", done: 7, left: 5, stopped: true });

    expect(button("Try again")).toBeTruthy();
    expect(button("Cancel")).toBeNull();
  });

  it.each(["on", "off"] as const)("has no fourth step when turning %s", async (turn) => {
    ipc.shown = { ...sealed, state: "turning", turning: { ...copying, turn } };
    render(<Shell />);

    await screen.findByText("Copy");
    expect(screen.getAllByRole("listitem")).toHaveLength(3);
    expect(screen.queryByText(t("rekeyWipe"))).toBeNull();
  });
});

describe("a cloud whose key has changed", () => {
  it("sends to Sync instead of offering to decrypt", async () => {
    ipc.shown = turnedOnce;
    const onSync = vi.fn();
    render(<Shell onSync={onSync} />);

    expect(await screen.findByText("Your cloud uses the new key.")).toBeTruthy();
    expect(screen.getByText(t("rekeyOffWhy"))).toBeTruthy();
    expect(button("Decrypt my cloud")).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Go to Sync" }));

    expect(onSync).toHaveBeenCalledTimes(1);
  });

  it("leaves the careful zone out while there is nothing to delete", async () => {
    ipc.shown = turnedOnce;
    render(<Shell />);

    await screen.findByText(t("rekeyOffWhy"));
    await waitFor(() => expect(sent("rekey_left")).toHaveLength(1));
    expect(screen.queryByRole("region", { name: t("delicateZone") })).toBeNull();
  });

  it("shows the deletion it was turned away for, with no way to try in vain", async () => {
    ipc.left = [3];
    ipc.refuse = { rekey_begin: "cloudKeyLeft" };
    render(<Shell />);
    const dialog = await openBefore();
    await within(dialog).findByText(/There is room/);
    ipc.shown = turnedOnce;

    await userEvent.click(within(dialog).getByRole("button", { name: "Encrypt again" }));

    expect(await screen.findByText(t("cloudKeyLeft"))).toBeTruthy();
    expect(await screen.findByRole("button", { name: "Delete 3 files" })).toBeTruthy();
    expect(button("Try again")).toBeNull();
  });

  it.each([
    [3, "Delete 3 files"],
    [1, "Delete 1 file"],
    [1240, "Delete 1240 files"],
  ])("offers to delete the %i files left with the key before", async (left, label) => {
    ipc.shown = turnedOnce;
    ipc.left = [left];
    render(<Shell />);

    const found = await screen.findByRole("button", { name: label });
    expect(found.closest("[data-setting='rekeyWipe']")).toBeTruthy();
  });

  it("offers nothing to delete when none is left", async () => {
    ipc.shown = turnedOnce;
    render(<Shell />);

    await screen.findByText("Your cloud uses the new key.");
    await waitFor(() => expect(sent("rekey_left")).toHaveLength(1));
    await act(async () => {});
    expect(screen.queryByRole("button", { name: /^Delete/ })).toBeNull();
  });

  it("keeps the button and says so when it could not check what is left", async () => {
    ipc.shown = turnedOnce;
    ipc.left = ["unread"];
    render(<Shell />);

    expect(await screen.findByText(/could not check whether any of it is left/)).toBeTruthy();
    expect(button("Delete the copy")).toBeTruthy();
  });

  it("does not ask what is left while the key never changed", async () => {
    render(<Shell />);

    await screen.findByText("Your cloud is encrypted");
    await act(async () => {});
    expect(sent("rekey_left")).toHaveLength(0);
  });

  it("deletes only once it is marked as not to be undone, says how many, and asks again", async () => {
    ipc.shown = turnedOnce;
    ipc.left = [3, 0];
    ipc.finished = 3;
    render(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Delete 3 files" }));
    const dialog = await screen.findByRole("dialog");
    const go = within(dialog).getByRole("button", { name: "Delete the copy" });
    expect(go.hasAttribute("disabled")).toBe(true);

    expect(within(dialog).getByText(t("carefulRekeyWipeLate"))).toBeTruthy();
    await userEvent.click(within(dialog).getByRole("checkbox"));
    await userEvent.click(go);

    expect(await screen.findByText("3 files with the previous key deleted.")).toBeTruthy();
    expect(sent("rekey_finish")).toHaveLength(1);
    await waitFor(() => expect(sent("rekey_left").length).toBeGreaterThan(1));
    await waitFor(() => expect(button("Delete 3 files")).toBeNull());
  });

  it("deletes nothing when the deletion is called off", async () => {
    ipc.shown = turnedOnce;
    ipc.left = [3];
    render(<Shell />);
    await userEvent.click(await screen.findByRole("button", { name: "Delete 3 files" }));

    const dialog = await screen.findByRole("dialog");
    await userEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));

    expect(screen.queryByRole("dialog")).toBeNull();
    expect(sent("rekey_finish")).toHaveLength(0);
  });

  it("tells a computer locked out that the key changed", async () => {
    ipc.shown = { ...turnedOnce, state: "locked" };
    render(<Shell />);

    expect(await screen.findByText(/The key to your cloud changed/)).toBeTruthy();
  });
});

describe("what is left behind after the key changed", () => {
  const oldCopy = "The old unencrypted copy stays in OneDrive until you delete it.";

  it("still offers to delete an unencrypted copy that is there, and says it is", async () => {
    ipc.shown = { ...turnedOnce, plainLeft: true };
    render(<Shell />);

    expect(await screen.findByRole("button", { name: "Delete the unencrypted copy" })).toBeTruthy();
    expect(screen.getByText(oldCopy)).toBeTruthy();
  });

  it.each([false, true])(
    "offers no unencrypted copy to delete when there is none, wiping %s",
    async (wiping) => {
      ipc.shown = { ...turnedOnce, plainLeft: false, wiping };
      render(<Shell />);

      await screen.findByText("Your cloud uses the new key.");
      expect(button("Delete the unencrypted copy")).toBeNull();
      expect(screen.queryByText(oldCopy)).toBeNull();
      expect(
        screen.queryByText(/Deleting from OneDrive the copy with the previous key/) !== null,
      ).toBe(wiping);
    },
  );

  it("counts what is left only once the deleting under way is over", async () => {
    ipc.shown = { ...turnedOnce, wiping: true };
    ipc.left = [2];
    const { rerender } = render(<Shell round="12:30" />);
    await screen.findByText("Your cloud uses the new key.");
    await act(async () => {});
    expect(sent("rekey_left")).toHaveLength(0);

    ipc.shown = { ...turnedOnce, wiping: false };
    rerender(<Shell round="12:31" />);

    expect(await screen.findByRole("button", { name: "Delete 2 files" })).toBeTruthy();
    expect(sent("rekey_left")).toHaveLength(1);
  });

  it("does not let a late count overwrite a newer one", async () => {
    let answerLate: (left: number) => void = () => {};
    ipc.left = [
      new Promise<number>((resolve) => {
        answerLate = resolve;
      }),
      0,
    ];
    ipc.shown = turnedOnce;
    const { rerender } = render(<Shell round="12:30" />);
    await waitFor(() => expect(sent("rekey_left")).toHaveLength(1));

    ipc.shown = { ...turnedOnce, wiping: true };
    rerender(<Shell round="12:31" />);
    await screen.findByText(/Deleting from OneDrive the copy/);
    ipc.shown = turnedOnce;
    rerender(<Shell round="12:32" />);
    await waitFor(() => expect(sent("rekey_left")).toHaveLength(2));
    await act(async () => answerLate(3));

    expect(button("Delete 3 files")).toBeNull();
  });

  it("counts again for another cloud whose key changed as many times", async () => {
    ipc.shown = turnedOnce;
    ipc.left = [3, 1];
    const { rerender } = render(<Shell round="12:30" />);
    await screen.findByRole("button", { name: "Delete 3 files" });

    ipc.shown = { ...turnedOnce, cloud: "google" };
    rerender(<Shell round="12:31" />);

    expect(await screen.findByRole("button", { name: "Delete 1 file" })).toBeTruthy();
    expect(sent("rekey_left")).toHaveLength(2);
  });
});

describe("another computer changing the key", () => {
  it("says work can go on and what this computer will do at the end", async () => {
    ipc.shown = { ...sealed, state: "elsewhere", rekey: null };
    ipc.status = status({ sealingElsewhere: "rekey" });
    render(<Shell />);

    expect(await screen.findByText(t("rekeyElsewhereWhy"))).toBeTruthy();
  });

  it("is told apart, and an orphaned change can be cancelled", async () => {
    asksOnScreen();
    ipc.shown = { ...sealed, state: "elsewhere", rekey: null, orphan: true };
    ipc.status = status({ sealingElsewhere: "rekey" });
    render(<Shell />);

    expect(await screen.findByText(t("rekeyElsewhere"))).toBeTruthy();
    expect(screen.queryByText(t("rekeyElsewhereWhy"))).toBeNull();

    await userEvent.click(screen.getByRole("button", { name: "Cancel it from here" }));
    await userEvent.click(await screen.findByRole("button", { name: "Yes, cancel" }));

    await waitFor(() => expect(sent("sealing_cancel")).toHaveLength(1));
  });
});

describe("files of the cloud that do not open", () => {
  const two = [
    { at: "docs/a-0001.md", name: "The plan", on: ["Laptop", "Tower"] },
    { at: "attachments/photo-c187767d.png", name: "photo-c187767d.png", on: [] },
  ];

  it.each([
    ["encrypted", sealed],
    ["encrypted again", turnedOnce],
    ["decrypted", { ...sealed, state: "plain" as const }],
  ])("are named with what to do in a cloud %s", async (_, shown) => {
    ipc.shown = shown;
    ipc.damaged = two;
    render(<Shell />);

    expect(await screen.findByText("2 files in your cloud are damaged")).toBeTruthy();
    expect(screen.getByText(/set aside in OneDrive.*it sends them again/)).toBeTruthy();
    expect(screen.getByText("The plan")).toBeTruthy();
    expect(screen.getByText("It should be on: Laptop, Tower")).toBeTruthy();
    expect(screen.getByText("photo-c187767d.png")).toBeTruthy();
    expect(screen.getAllByText(/It should be on/)).toHaveLength(1);
  });

  it("are not spoken of when there is none, nor when the cloud cannot be asked", async () => {
    ipc.refuse = { sealing_damaged: "cloudLost" };
    render(<Shell />);

    await screen.findByText("Your cloud is encrypted");
    await waitFor(() => expect(sent("sealing_damaged")).toHaveLength(1));
    expect(screen.queryByText(/damaged/)).toBeNull();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("leave the list once a round finds they were sent again", async () => {
    ipc.shown = turnedOnce;
    ipc.damaged = two;
    const { rerender } = render(<Shell round="one" />);
    await screen.findByText("2 files in your cloud are damaged");

    ipc.damaged = [];
    rerender(<Shell round="two" />);

    await waitFor(() => expect(screen.queryByText(/damaged/)).toBeNull());
    const asked = sent("sealing_damaged").length;
    rerender(<Shell round="three" />);
    await act(async () => {});
    expect(sent("sealing_damaged").length).toBeLessThanOrEqual(asked + 1);
  });

  it("are counted while the key changes, and the cloud is asked for them only at the end", async () => {
    await turning({ ...copying, damaged: 2 });

    expect(screen.getByText(/^2 damaged files do not open/)).toBeTruthy();
    expect(sent("sealing_damaged")).toHaveLength(0);

    ipc.shown = turnedOnce;
    ipc.damaged = two;
    heard({ ...copying, step: "done", done: 0, left: 0 });
    expect(await screen.findByText("2 files in your cloud are damaged")).toBeTruthy();
  });

  it.each([
    ["cloudDamagedMany", null, /Too many files/],
    ["cloudDamagedHistory", "Laptop", /Part of the history of Laptop is damaged/],
  ])("stop it and say why with %s", async (why, about, said) => {
    await turning({ ...copying, stopped: true, why, about });

    expect(screen.getByRole("alert").textContent).toMatch(said);
    expect(button("Cancel")).toBeTruthy();
  });

  const missing = [
    { at: "dev_a-0001", name: "The plan", on: ["Laptop"] },
    { at: "dev_a-0002", name: "The list", on: ["Laptop", "Tower"] },
  ];
  const why = { stopped: true, why: "cloudDamagedPapers", about: "The plan, The list" };

  it("stop it at the documents whose last version is elsewhere, all named, with the ways to go on", async () => {
    await turning({ ...copying, ...why, missing });

    expect(screen.getByRole("alert").textContent).toMatch(/^2 documents are damaged/);
    expect(screen.getByText("The plan")).toBeTruthy();
    expect(screen.getByText("The list")).toBeTruthy();
    expect(screen.getByText("It should be on: Laptop, Tower")).toBeTruthy();
    expect(screen.getByText(/do it from a computer that has the last version/)).toBeTruthy();
    expect(screen.getByText(/may have a later version.*only in the version history/)).toBeTruthy();
    expect(screen.getByText(/Delete the document for good/)).toBeTruthy();
    expect(button("Cancel")).toBeTruthy();
    expect(button("Try again")).toBeTruthy();
  });

  it("offer no other computer when none has the last version", async () => {
    await turning({ ...copying, ...why, missing: [{ ...missing[0], on: [] }] });

    expect(screen.getByText(/use the one on this computer/)).toBeTruthy();
    expect(screen.queryByText(/do it from a computer/)).toBeNull();
  });

  it("ask only for a sync while the cloud was not read whole here", async () => {
    await turning({ ...copying, ...why, missing, unread: ["Laptop"] });

    expect(
      screen.getByText(/has not read what Laptop wrote.*Sync and try again.*confirm it/),
    ).toBeTruthy();
    expect(screen.queryByText(/use the one on this computer/)).toBeNull();
  });

  it("ask to start again once the cloud is closed, where no sync reads", async () => {
    await turning({ ...copying, ...why, step: "settling", missing, unread: ["Laptop"] });

    expect(screen.getByText(/Cancel, sync and start again/)).toBeTruthy();
    expect(screen.queryByText(/Sync and try again/)).toBeNull();
  });
});
