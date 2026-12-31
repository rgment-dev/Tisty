import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { ClashShown, ClashTold } from "../api/clashes";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
const served = vi.hoisted(() => ({ doors: {} as Record<string, unknown> }));
vi.mock("../plugins/kept/served", async (real) => ({
  ...(await real<typeof import("../plugins/kept/served")>()),
  DOORS: served.doors,
}));

import { fill, perCount, t } from "../locales";
import ClashNotice from "../ui/ClashNotice";
import ClashWindow from "../ui/ClashWindow";
import { SETTLES_MS } from "../ui/settled";
import { shownClash as clash } from "./clashShown";

type Word = Parameters<typeof t>[0];

const button = (word: Word) =>
  screen.queryByRole("button", { name: t(word) }) as HTMLButtonElement | null;
const press = (word: Word) => userEvent.click(button(word) as HTMLButtonElement);
const dialog = () => screen.getByRole("dialog");
const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
const sent = (command: string) => tauri.invoke.mock.calls.filter(([one]) => one === command);

let told: ClashTold[];
let next: ClashShown;
let refusal: string | undefined;

beforeEach(() => {
  served.doors["mirror.set"] = {};
  told = [{ review: "o-1", by: "Agents", file: "all/style.md", asks: "choose", covered: 0 }];
  next = clash();
  refusal = undefined;
  tauri.invoke.mockReset().mockImplementation(async (command: string) => {
    if (command === "clashes_told") return told;
    if (command === "clash_shown") return next;
    if (command === "clash_settle" && refusal) throw { code: refusal };
    return null;
  });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

function drawn(more: Partial<ClashShown> = {}, leaning: "take" | "leave" | null = null) {
  const onKeep = vi.fn();
  const shown = clash(more);
  render(
    <ClashWindow
      shown={shown}
      leaning={leaning}
      ready
      busy={false}
      onKeep={onKeep}
      onClose={vi.fn()}
    />,
  );
  return { onKeep, shown };
}

describe("a file and a document that say something else", () => {
  it("shows both, says where each is and hands over the side that is chosen", async () => {
    const { onKeep, shown } = drawn();
    const said = dialog().textContent;
    for (const words of ["words in tisty", "words in the file", t("clashBoth")])
      expect(said).toContain(words);
    expect(said).toContain(fill("clashIn", "Style"));
    expect(said).toContain(fill("clashFile", "all/style.md", "Rules"));

    await press("clashKeepFile");
    await press("clashKeepDoc");
    expect(onKeep.mock.calls).toStrictEqual([
      [shown, "file"],
      [shown, "doc"],
    ]);
  });

  it("offers only the side that can stay, and says why the other cannot", () => {
    drawn({ doc: { may: false, why: null }, outside: { may: true, why: null } });
    expect(button("clashKeepDoc")).toBeNull();
    expect(button("clashKeepFile")).toBeTruthy();
    expect(dialog().textContent).toContain(t("clashOnlyIn"));
    cleanup();

    drawn({ outside: { may: false, why: "It holds a key." } });
    expect(button("clashKeepFile")).toBeNull();
    expect(dialog().textContent).toContain("It holds a key.");
  });

  it("waits until what is covered is shown", async () => {
    const { onKeep } = drawn({ veiled: true });
    expect(button("clashKeepDoc")?.disabled).toBe(true);
    next = clash({ here: "bared" });
    await press("linesUnveil");
    expect(sent("clash_shown")).toStrictEqual([["clash_shown", { review: "o-1", bared: true }]]);
    await press("clashKeepDoc");
    expect(onKeep).toHaveBeenCalledWith(next, "doc");
  });

  it("says what else keeping the document lets go", () => {
    drawn({ warns: ["Another program would run a part."] });
    expect(dialog().textContent).toContain("Another program would run a part.");
  });

  it("waits until two long texts are read to the end", () => {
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
    const { lines: _, ...rest } = clash().looked;
    drawn({ looked: { ...rest, lines: [], long: { goes: "all of tisty", comes: "all of it" } } });
    expect(dialog().textContent).toContain("all of tisty");
    expect(dialog().textContent).toContain(t("clashLongUnseen"));
    expect(button("clashKeepDoc")?.disabled).toBe(true);
    expect(button("clashKeepFile")?.disabled).toBe(true);

    const reached = [{ isIntersecting: true, intersectionRatio: 1 }];
    act(() => ends[0]?.(reached));
    expect(button("clashKeepDoc")?.disabled).toBe(true);
    act(() => ends[1]?.(reached));
    expect(button("clashKeepDoc")?.disabled).toBe(false);
    expect(dialog().textContent).toContain(t("clashLongSeen"));
  });
});

describe("the notice in the document", () => {
  const notice = () => {
    const onSettle = vi.fn(async () => undefined);
    const onError = vi.fn();
    render(<ClashNotice doc="style" onSettle={onSettle} onError={onError} />);
    return { onSettle, onError };
  };

  it("keeps what is being written, opens it and sends back what was seen", async () => {
    const { onSettle } = notice();
    await screen.findByText(fill("clashTold", "all/style.md"));
    await press("clashSee");
    await screen.findByRole("dialog");
    expect(onSettle).toHaveBeenCalledOnce();
    await settle();
    told = [];
    await press("clashKeepDoc");
    expect(sent("clash_settle")).toStrictEqual([
      [
        "clash_settle",
        {
          review: "o-1",
          keep: "doc",
          seen: { here: "print-of-tisty", there: "print-of-file" },
        },
      ],
    ]);
    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it.each(["reviewChanged", "clashGone", "clashNotThat", "clashUnread"] as const)(
    "stays open and says it when it cannot be done: %s",
    async (why) => {
      refusal = why;
      notice();
      await screen.findByText(fill("clashTold", "all/style.md"));
      await press("clashSee");
      await screen.findByRole("dialog");
      await settle();
      await press("clashKeepFile");
      expect((await screen.findByRole("alert")).textContent).toBe(t(why));
      expect(screen.getByRole("dialog")).toBeTruthy();
    },
  );

  it("tells how many passwords came in covered, once nothing waits in that document", async () => {
    const covered = { review: "o-1", by: "Agents", file: "style.md", asks: "covered", covered: 2 };
    told = [covered as ClashTold, { ...covered, review: "o-2", covered: 1 } as ClashTold];
    notice();
    await screen.findByText(perCount("keysCovered", 2, { name: "style.md" }));
    cleanup();
    told = [...told, { ...covered, file: "other.md", asks: "in", covered: 0 }];
    notice();
    await screen.findByText(fill("yesToldIn", "other.md"));
  });

  it.each([
    ["go out", "keys", 0],
    ["come in", "keysIn", 0],
    ["came in covered", "covered", 1],
  ] as const)(
    "asks in their own window about the passwords that %s, and is gone once said",
    async (_, asks, covered) => {
      told = [{ review: "o-1", by: "Agents", file: "all/style.md", asks, covered }];
      let said = false;
      const others = tauri.invoke.getMockImplementation();
      tauri.invoke.mockImplementation(async (command: string) => {
        if (command === "clash_shown") return { review: "o-1", asks: "keys" };
        if (command !== "mirror_keys_ask") return others?.(command);
        if (said) told = [];
        return said;
      });
      notice();
      const name = "all/style.md";
      const words = {
        keys: fill("yesToldKeys", name),
        keysIn: fill("yesToldKeysIn", name),
        covered: perCount("keysCovered", 1, { name }),
      };
      await screen.findByText(words[asks]);
      await press("pluginWroteSee");
      expect(sent("mirror_keys_ask")).toStrictEqual([["mirror_keys_ask", { review: "o-1" }]]);
      expect(screen.queryByRole("dialog")).toBeNull();
      expect(screen.getByRole("status")).toBeTruthy();
      said = true;
      await press("pluginWroteSee");
      await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    },
  );

  it("counts them when they are several, and asks nothing where no mirror is served", async () => {
    told = [...told, { review: "o-2", by: "Agents", file: "other.md", asks: "choose", covered: 0 }];
    notice();
    expect(await screen.findByText(perCount("clashesTold", 2))).toBeTruthy();
    cleanup();
    tauri.invoke.mockClear();
    delete served.doors["mirror.set"];
    notice();
    await settle();
    expect(sent("clashes_told")).toStrictEqual([]);
  });
});
