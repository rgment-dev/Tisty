import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ClashTold, WaitingShown, YesShown } from "../api/clashes";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
const served = vi.hoisted(() => ({ doors: {} as Record<string, unknown> }));
vi.mock("../plugins/kept/api", async (real) => ({
  ...(await real<typeof import("../plugins/kept/api")>()),
  DOORS: served.doors,
}));

import { fill, perCount, t } from "../locales";
import ClashNotice from "../ui/ClashNotice";
import { SETTLES_MS } from "../ui/settled";
import YesWindow from "../ui/YesWindow";
import { shownClash, shownYes } from "./clashShown";

type Word = Parameters<typeof t>[0];

const button = (word: Word) =>
  screen.queryByRole("button", { name: t(word) }) as HTMLButtonElement | null;
const press = (word: Word) => userEvent.click(button(word) as HTMLButtonElement);
const dialog = () => screen.getByRole("dialog");
const said = () => dialog().textContent;
const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
const sent = (command: string) => tauri.invoke.mock.calls.filter(([one]) => one === command);

let told: ClashTold[];
let next: WaitingShown;
let refusal: { command: string; code: string } | undefined;

beforeEach(() => {
  served.doors["mirror.set"] = {};
  told = [{ review: "o-1", by: "Agents", file: "all/style.md", asks: "out", covered: 0 }];
  next = shownYes();
  refusal = undefined;
  tauri.invoke.mockReset().mockImplementation(async (command: string) => {
    if (refusal?.command === command) throw { code: refusal.code };
    if (command === "clashes_told") return told;
    if (command === "clash_shown") return next;
    return null;
  });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function drawn(more: Partial<YesShown> = {}) {
  const onYes = vi.fn();
  const onLeave = vi.fn();
  const shown = shownYes(more);
  render(
    <YesWindow
      shown={shown}
      ready
      busy={false}
      onYes={onYes}
      onLeave={onLeave}
      onClose={vi.fn()}
    />,
  );
  return { onYes, onLeave, shown };
}

function watched() {
  const ends: ((all: object[]) => void)[] = [];
  vi.stubGlobal(
    "IntersectionObserver",
    class {
      constructor(tell: (all: object[]) => void) {
        ends.push(tell);
      }
      observe() {}
      disconnect() {}
    },
  );
  return () => act(() => ends[ends.length - 1]?.([{ isIntersecting: true, intersectionRatio: 1 }]));
}

const longOne = () => ({
  ...shownYes().looked,
  lines: [],
  long: { goes: "", comes: "all of what goes" },
});

describe("what waits for a yes", () => {
  it("names the scripts that what goes out calls", () => {
    drawn({ scripts: [{ name: "guard.sh", line: "before", yes: "holds" }] });
    expect(said()).toContain(fill("mirrorScript", "guard.sh · before"));
  });

  it("says what goes out, to each file and its folder, and every reason it waits", async () => {
    const { onYes, shown } = drawn({
      files: [
        { place: "Rules", file: "all/style.md" },
        { place: "Skills", file: "tone.md" },
      ],
      whys: ["others", "elsewhere", "first", "file", "asks"],
    });
    for (const words of [
      t("yesOutTitle"),
      fill("clashIn", "Style"),
      t("yesFiles"),
      fill("clashFile", "all/style.md", "Rules"),
      fill("clashFile", "tone.md", "Skills"),
      t("yesWhyOthers"),
      t("yesWhyElsewhere"),
      t("yesWhyFirst"),
      t("yesWhyFile"),
      fill("yesWhyAsks", "Agents"),
      "words that go out",
    ])
      expect(said()).toContain(words);
    expect(said()).not.toContain(fill("yesWhyAsksIn", "Agents"));
    expect(button("agentHookNotNow")).toBeTruthy();
    expect(button("yesBring")).toBeNull();

    await press("yesLet");
    expect(onYes).toHaveBeenCalledExactlyOnceWith(shown);
  });

  it("does not speak of several files where there is one", () => {
    drawn();
    expect(said()).toContain(fill("clashFile", "all/style.md", "Rules"));
    expect(said()).not.toContain(t("yesFiles"));
  });

  it("asks to bring in what the file says, in the words of what comes in", () => {
    drawn({ asks: "in", whys: ["asks"] });
    expect(said()).toContain(t("yesInTitle"));
    expect(said()).toContain(fill("yesWhyAsksIn", "Agents"));
    expect(said()).not.toContain(fill("yesWhyAsks", "Agents"));
    expect(said()).not.toContain(t("yesOutTitle"));
    expect(button("yesBring")).toBeTruthy();
    expect(button("yesLet")).toBeNull();
  });

  it("asks to bring a file in as a new document, and lets it be left out", async () => {
    const leaves = { plugin: "agents", mirror: "notes", doc: "01A", place: "rules" };
    const inside = { asks: "in", whys: ["asks"], new: false } as const;
    const { onLeave } = drawn({ ...inside, becomes: { folder: "Notes", leaves } });
    expect(said()).toContain(t("yesNewTitle"));
    expect(said()).toContain(fill("yesNewIn", "Notes"));
    expect(said()).toContain(fill("yesWhyAsksNew", "Agents"));
    expect(said()).not.toContain(t("pluginWriteNow"));
    expect(button("yesBring")).not.toBeNull();
    expect(said()).toContain(fill("yesLeaveOutSaid", "Agents"));
    await press("yesLeaveOut");
    expect(onLeave).toHaveBeenCalledWith(leaves);
    cleanup();
    drawn({ ...inside, becomes: { folder: null, leaves } });
    expect(said()).toContain(t("yesNewLoose"));
  });

  it("asks to write again what was deleted outside, or to leave it deleted in that folder", async () => {
    const leaves = { plugin: "agents", mirror: "rules", doc: "01A", place: "rules" };
    const { onYes, onLeave, shown } = drawn({ whys: ["gone", "others"], leaves });
    for (const words of [
      t("yesAgainTitle"),
      t("yesWhyGone"),
      t("yesWhyOthers"),
      fill("yesLeaveGoneSaid", "Agents"),
    ])
      expect(said()).toContain(words);
    expect(button("yesLet")).toBeNull();
    await press("yesAgain");
    expect(onYes).toHaveBeenCalledExactlyOnceWith(shown);
    await press("yesLeaveGone");
    expect(onLeave).toHaveBeenCalledExactlyOnceWith(leaves);
    cleanup();
    drawn({ whys: ["gone"], leaves, new: false });
    expect(said()).toContain(t("yesWhyGonePiece"));
  });

  it("shows each line another program would run and marks them in the comparison", () => {
    drawn({
      whys: ["runs"],
      runs: [
        { kind: "header", at: 1, lines: ["run: from the header"] },
        { kind: "block", at: 5, lines: ["first of the block", "second of the block"] },
        { kind: "line", at: 9, lines: ["a command inside"] },
      ],
      marks: [1, 2],
      looked: {
        ...shownYes().looked,
        lines: [
          { side: "file", text: "plain before" },
          { side: "file", text: "marked one" },
          { side: "file", text: "marked two" },
          { side: "file", text: "plain after" },
        ],
      },
    });
    for (const words of [
      t("yesRuns"),
      fill("yesRunHeader", "1"),
      fill("yesRunBlock", "5"),
      fill("yesRunLine", "9"),
      "run: from the header",
      "first of the block\nsecond of the block",
      "a command inside",
    ])
      expect(said()).toContain(words);
    const compared = [...dialog().querySelectorAll("pre > span.block")];
    expect(compared.map((line) => line.classList.contains("bg-hue-amber/10"))).toStrictEqual([
      false,
      true,
      true,
      false,
    ]);
  });

  it("waits until what is covered is shown, and hands over what was shown then", async () => {
    const { onYes } = drawn({ veiled: true });
    expect(said()).toContain(t("yesVeiled"));
    expect(button("yesLet")?.disabled).toBe(true);
    const bared = shownYes({ print: "print-once-bared" });
    next = bared;
    await press("linesUnveil");
    expect(sent("clash_shown")).toStrictEqual([["clash_shown", { review: "o-1", bared: true }]]);
    await press("yesLet");
    expect(onYes).toHaveBeenCalledExactlyOnceWith(bared);
  });

  it("lets no yes through when unveiling finds it waits for something else", async () => {
    const { onYes } = drawn({ veiled: true });
    next = shownClash();
    await press("linesUnveil");
    expect((await screen.findByRole("alert")).textContent).toBe(t("reviewChanged"));
    expect(said()).toContain(t("yesOutTitle"));
    expect(button("yesLet")?.disabled).toBe(true);
    await press("yesLet");
    expect(onYes).not.toHaveBeenCalled();
  });

  it("waits until a long text is read to its end", async () => {
    const reach = watched();
    const { onYes, shown } = drawn({ looked: longOne() });
    expect(said()).toContain("all of what goes");
    expect(said()).toContain(t("yesLongUnseen"));
    expect(said()).not.toContain(t("yesSame"));
    expect(button("yesLet")?.disabled).toBe(true);

    reach();
    expect(said()).toContain(t("yesLongSeen"));
    await press("yesLet");
    expect(onYes).toHaveBeenCalledExactlyOnceWith(shown);
  });

  it("offers no yes where it cannot be given, and says why", () => {
    drawn({ yes: { may: false, why: "It holds a key." } });
    expect(button("yesLet")).toBeNull();
    expect(button("agentHookNotNow")).toBeTruthy();
    expect(said()).toContain("It holds a key.");
    expect(said()).not.toContain(fill("yesAfter", "Agents"));
    expect(said()).not.toContain(t("yesOnly"));
  });

  it("says whether later changes go out with no more asking", () => {
    drawn({ after: true });
    expect(said()).toContain(fill("yesAfter", "Agents"));
    expect(said()).not.toContain(t("yesOnly"));
    expect(said()).not.toContain(t("yesSame"));
    cleanup();

    drawn({ after: false });
    expect(said()).toContain(t("yesOnly"));
    expect(said()).not.toContain(fill("yesAfter", "Agents"));
  });

  it("says that a file which already says the same does not change", () => {
    const lines = [{ side: "same" as const, text: "words that are there" }];
    drawn({ same: true, new: false, looked: { ...shownYes().looked, lines } });
    expect(said()).toContain(t("yesSame"));
    expect(said()).toContain("words that are there");
  });
});

describe("the notice of a yes in the document", () => {
  const notice = (onSettle: () => Promise<void> = async () => undefined) => {
    const onError = vi.fn();
    render(<ClashNotice doc="style" onSettle={onSettle} onError={onError} />);
    return { onError };
  };

  async function opened(word: Word = "yesTold") {
    notice();
    await screen.findByText(fill(word, "all/style.md"));
    await press("pluginWroteSee");
    await screen.findByRole("dialog");
    await settle();
  }

  it.each([
    ["out", "yesTold"],
    ["in", "yesToldIn"],
    ["again", "yesToldAgain"],
  ] as const)("says what waits to go %s", async (asks, word) => {
    told = [{ review: "o-1", by: "Agents", file: "all/style.md", asks, covered: 0 }];
    notice();
    expect(await screen.findByText(fill(word, "all/style.md"))).toBeTruthy();
  });

  it.each([
    ["a yes and a choice", ["out", "choose"], "yesesTold"],
    ["two yeses", ["out", "in"], "yesesTold"],
    ["two choices", ["choose", "choose"], "clashesTold"],
  ] as const)("counts %s together", async (_, all, word) => {
    told = all.map((asks, n) => ({
      review: `o-${n}`,
      by: "Agents",
      file: `${n}.md`,
      asks,
      covered: 0,
    }));
    notice();
    expect(await screen.findByText(perCount(word, 2))).toBeTruthy();
  });

  it("opens only once what is being written is kept", async () => {
    let kept = () => {};
    notice(
      () =>
        new Promise<void>((done) => {
          kept = done;
        }),
    );
    await screen.findByText(fill("yesTold", "all/style.md"));
    await press("pluginWroteSee");
    expect(sent("clash_shown")).toStrictEqual([]);
    expect(screen.queryByRole("dialog")).toBeNull();
    await act(async () => kept());
    await screen.findByRole("dialog");
  });

  it("sends back the print of what was seen and closes", async () => {
    await opened();
    told = [];
    await press("yesLet");
    expect(sent("waiting_let")).toStrictEqual([
      ["waiting_let", { review: "o-1", print: "print-of-it-all" }],
    ]);
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("pauses it in that folder when it is left deleted", async () => {
    const what = { mirror: "rules", doc: "01A", place: "rules" };
    next = shownYes({ whys: ["gone"], leaves: { plugin: "agents", ...what } });
    await opened();
    told = [];
    await press("yesLeaveGone");
    expect(sent("plugin_mirror_pause")).toStrictEqual([
      ["plugin_mirror_pause", { id: "agents", what, paused: true }],
    ]);
    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  });

  it("answers nothing when it is left for later", async () => {
    await opened();
    tauri.invoke.mockClear();
    await press("agentHookNotNow");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(screen.getByRole("status")).toBeTruthy();
    expect(tauri.invoke).not.toHaveBeenCalled();
  });

  it.each(["reviewChanged", "clashNotThat", "clashGone"] as const)(
    "stays open and says %s in words when the yes is refused",
    async (code) => {
      await opened();
      refusal = { command: "waiting_let", code };
      await press("yesLet");
      expect((await screen.findByRole("alert")).textContent).toBe(t(code));
      expect(screen.getByRole("dialog")).toBeTruthy();
    },
  );

  it.each(["clashNotThat", "clashGone"] as const)(
    "says %s in words when it cannot be opened",
    async (code) => {
      refusal = { command: "clash_shown", code };
      const { onError } = notice();
      await screen.findByText(fill("yesTold", "all/style.md"));
      await press("pluginWroteSee");
      await waitFor(() => expect(onError).toHaveBeenCalledExactlyOnceWith(t(code)));
      expect(screen.queryByRole("dialog")).toBeNull();
    },
  );
});
