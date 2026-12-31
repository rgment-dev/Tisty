import { act, cleanup, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import en from "../../../locales/en/app/plugins.json";
import nativeEn from "../../../locales/en/shell/native.json";
import es from "../../../locales/es/app/plugins.json";
import nativeEs from "../../../locales/es/shell/native.json";
import fr from "../../../locales/fr/app/plugins.json";
import nativeFr from "../../../locales/fr/shell/native.json";
import type { ReviewShown, ReviewTold } from "../api/reviews";

const tauri = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/api/core", () => ({ invoke: tauri.invoke }));
const desk = vi.hoisted(() => ({ papersChanged: vi.fn() }));
vi.mock("../desk", async (real) => ({
  ...(await real<typeof import("../desk")>()),
  useDeskActsIfAny: () => desk,
}));
const served = vi.hoisted(() => ({ doors: {} as Record<string, unknown> }));
vi.mock("../plugins/kept/served", async (real) => ({
  ...(await real<typeof import("../plugins/kept/served")>()),
  DOORS: served.doors,
}));

import { fill, perCount, t } from "../locales";
import { DOORS } from "../plugins/kept/apiNext";
import { reviewsChanged, settleReview } from "../reviewSettling";
import ReviewNotice from "../ui/ReviewNotice";
import ReviewWindow from "../ui/ReviewWindow";
import { SETTLES_MS } from "../ui/settled";
import WaitingHere from "../ui/WaitingHere";
import { leaves, shownReview } from "./reviewShown";

vi.mock("../ui/ProposalBar", () => ({ default: () => <p>a proposal of an agent</p> }));

type Word = Parameters<typeof t>[0];

const button = (word: Word) =>
  screen.queryByRole("button", { name: t(word) }) as HTMLButtonElement | null;
const press = (word: Word) => userEvent.click(button(word) as HTMLButtonElement);
const settle = () => act(() => new Promise((done) => setTimeout(done, SETTLES_MS + 50)));
const sent = (command: string) => tauri.invoke.mock.calls.filter(([one]) => one === command);
const dialog = () => screen.getByRole("dialog");

let shownNext: (args: Record<string, unknown>) => Promise<ReviewShown>;
let told: ReviewTold[];
let refusal: string | undefined;

function drawn(more: Partial<ReviewShown> = {}) {
  const onSaid = vi.fn();
  render(
    <ReviewWindow
      shown={shownReview(more)}
      leaning={null}
      ready
      busy={false}
      onSaid={onSaid}
      onClose={vi.fn()}
    />,
  );
  return onSaid;
}

const piece = (n: number) => ({ was: `was ${n}`, mine: `mine ${n}`, theirs: `theirs ${n}` });
const radios = (word: Word) => screen.getAllByRole("radio", { name: t(word) });
const one = (review: string, by: string, title = "Minutes"): ReviewTold => ({
  review,
  by,
  title,
});

beforeEach(() => {
  Object.assign(served.doors, DOORS);
  told = [];
  refusal = undefined;
  shownNext = async () => shownReview();
  desk.papersChanged.mockClear();
  tauri.invoke.mockReset().mockImplementation(async (command: string, args) => {
    if (command === "review_shown") return shownNext(args);
    if (command === "reviews_told") return told;
    if (refusal) throw { code: refusal };
    return null;
  });
});
afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
});

describe("the window of what a plugin proposed", () => {
  it("shows the change and hands back the prints and no words on a yes", async () => {
    const shown = shownReview({ why: "the map was missing" });
    render(
      <ReviewWindow
        shown={shown}
        leaning={null}
        ready
        busy={false}
        onSaid={settleReview}
        onClose={vi.fn()}
      />,
    );
    expect(screen.getByRole("dialog", { name: fill("reviewChangeTitle", "acme") })).toBeTruthy();
    expect(dialog().textContent).toContain("words of now");
    expect(dialog().textContent).toContain("words proposed");
    expect(dialog().textContent).toContain(fill("reviewReason", "acme", "the map was missing"));
    expect(dialog().textContent).toContain(t("reviewHereKept"));

    await press("reviewTake");

    expect(sent("review_take")).toStrictEqual([
      [
        "review_take",
        { review: "p-1", picks: [], seen: { text: "print-of-after", over: "print-of-now" } },
      ],
    ]);
  });

  it("says under its title which plugin proposed it, and none once it is gone", () => {
    drawn({ from: { id: "acme.minutes", provenance: "loose" } });
    expect(dialog().querySelector("[data-plugin-from]")?.textContent).toContain("acme.minutes");
    cleanup();

    drawn({ from: null, shut: { code: "reviewByOff" } });
    expect(dialog().querySelector("[data-plugin-from]")).toBeNull();
    expect(dialog().textContent).toContain(t("reviewByOff"));
  });

  it("warns that two texts put together may not read right", () => {
    drawn({ stands: "joins", leaves: leaves({ uneven: true }) });

    expect(dialog().textContent).toContain(t("reviewJoins"));
    expect(dialog().textContent).toContain(t("reviewUneven"));
    expect(button("reviewTake")?.disabled).toBe(false);
  });

  it("waits for every pick and for the words they make, counting what is left", async () => {
    let answer: (shown: ReviewShown) => void = () => {};
    shownNext = () => new Promise((done) => (answer = done));
    const torn = { stands: "torn" as const, torn: [piece(1), piece(2)], leaves: null };
    const onSaid = drawn(torn);
    expect(dialog().textContent).toContain(fill("reviewLeft", "2"));
    expect(button("reviewTake")?.disabled).toBe(true);

    await userEvent.click(radios("reviewMine")[0]);
    expect(dialog().textContent).toContain(fill("reviewLeft", "1"));
    expect(button("reviewTake")?.disabled).toBe(true);
    await userEvent.click(radios("reviewTheirs")[1]);

    expect(dialog().textContent).not.toContain(fill("reviewLeft", "1"));
    expect(sent("review_shown")).toStrictEqual([
      ["review_shown", { review: "p-1", picks: ["mine", "theirs"], bared: false }],
    ]);
    expect(button("reviewTake")?.disabled).toBe(true);
    await act(async () => answer(shownReview({ ...torn, leaves: leaves() })));
    await press("reviewTake");
    expect(onSaid.mock.calls[0][1]).toStrictEqual({ take: leaves(), picks: ["mine", "theirs"] });
  });

  it.each([
    ["reviewInto", "Trips"],
    ["reviewLoose", null],
  ] as const)("says where something new would go: %s", (word, folder) => {
    drawn({ new: true, folder, leaves: leaves({ over: null }) });

    expect(screen.getByRole("dialog", { name: fill("reviewNewTitle", "acme") })).toBeTruthy();
    expect(dialog().textContent).toContain(fill(word, "Minutes", folder ?? undefined));
    expect(button("reviewMake")?.disabled).toBe(false);
    expect(dialog().textContent).not.toContain(t("pluginWriteNow"));
  });

  it.each([
    ["there", "reviewThere"],
    ["lost", "reviewLost"],
  ] as const)("can only be cleared when it is %s", async (stands, word) => {
    const onSaid = drawn({ stands, leaves: null });

    expect(dialog().textContent).toContain(t(word));
    expect(button("reviewTake")).toBeNull();
    expect(button("agentDiscardChange")).toBeNull();
    await press("reviewClear");
    expect(onSaid.mock.calls[0][1]).toBe("leave");
  });

  it("can only be discarded when it is shut, and says why", () => {
    drawn({ shut: { code: "reviewOutOfReach" } as ReviewShown["shut"] });

    expect(dialog().textContent).toContain(t("reviewOutOfReach"));
    expect(button("reviewTake")).toBeNull();
    expect(button("agentDiscardChange")?.disabled).toBe(false);
  });

  it("keeps the yes off over covered lines until they are shown", async () => {
    shownNext = async () => shownReview();
    drawn({ veiled: true });
    expect(button("reviewTake")?.disabled).toBe(true);

    await press("linesUnveil");

    await waitFor(() => expect(button("reviewTake")?.disabled).toBe(false));
    expect(sent("review_shown")).toStrictEqual([
      ["review_shown", { review: "p-1", picks: [], bared: true }],
    ]);
  });

  it("waits for the end of all that goes and all that comes, when it is too long to compare", () => {
    const watched: ((all: object[]) => void)[] = [];
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        constructor(tell: (all: object[]) => void) {
          watched.push(tell);
        }
        observe() {}
        disconnect() {}
      },
    );
    const long = { goes: "first\nwhat is lost", comes: "last line" };
    drawn({ leaves: leaves({ looked: { lines: [], onlyEndings: false, endings: false, long } }) });
    expect(dialog().textContent).toContain(t("reviewLong"));
    expect(dialog().textContent).toContain("what is lost");
    expect(dialog().textContent).toContain("last line");
    expect(watched).toHaveLength(2);

    act(() => watched[1]?.([{ isIntersecting: true, intersectionRatio: 1 }]));
    expect(dialog().textContent).toContain(t("reviewLongUnseen"));
    expect(button("reviewTake")?.disabled).toBe(true);

    act(() => watched[0]?.([{ isIntersecting: true, intersectionRatio: 1 }]));
    expect(button("reviewTake")?.disabled).toBe(false);
  });

  it("asks to read again to the end the words that a lifted veil shows", async () => {
    const watched: { tell: (all: object[]) => void; live: boolean }[] = [];
    vi.stubGlobal(
      "IntersectionObserver",
      class {
        readonly mine: { tell: (all: object[]) => void; live: boolean };
        constructor(tell: (all: object[]) => void) {
          this.mine = { tell, live: true };
          watched.push(this.mine);
        }
        observe() {}
        disconnect() {
          this.mine.live = false;
        }
      },
    );
    const reach = () =>
      act(() => {
        for (const one of watched)
          if (one.live) one.tell([{ isIntersecting: true, intersectionRatio: 1 }]);
      });
    const long = (comes: string) =>
      leaves({
        looked: { lines: [], onlyEndings: false, endings: false, long: { goes: "", comes } },
      });
    shownNext = async () => shownReview({ leaves: long("the secret") });
    drawn({ veiled: true, leaves: long("covered") });
    reach();

    await press("linesUnveil");
    await waitFor(() => expect(dialog().textContent).toContain("the secret"));
    expect(button("reviewTake")?.disabled).toBe(true);

    reach();
    expect(button("reviewTake")?.disabled).toBe(false);
  });

  it("says that a hook is a script, and that the line endings change too", () => {
    const { looked } = leaves();
    drawn({ taken: "run", leaves: leaves({ looked: { ...looked, endings: true } }) });
    expect(dialog().textContent).toContain(t("reviewRuns"));
    expect(dialog().textContent).toContain(t("reviewEndingsToo"));
  });

  it("says that another program obeys what it is about to be written in", () => {
    drawn({ taken: "obeyed" });
    expect(dialog().textContent).toContain(t("reviewObeyed"));
  });

  it("spells out the characters that would reorder a name", () => {
    drawn({ new: true, title: "a\u202Eb", folder: "c\u202Ed", why: "e\u202Ef", by: "g\u202Eh" });

    const said = screen.getByRole("dialog").parentElement?.textContent ?? "";
    expect(said).not.toContain("\u202E");
    for (const spelled of ["a", "c", "e", "g"]) expect(said).toContain(`${spelled}⟨U+202E⟩`);
  });
});

describe("the line that says something waits", () => {
  const line = () => screen.findByRole("status");

  it.each([
    ["one", [one("p-1", "acme")], () => fill("reviewChangeTitle", "acme"), "agentProposalSee"],
    [
      "several of one plugin",
      [one("p-1", "acme"), one("p-2", "acme")],
      () => perCount("reviewChangesBy", 2, { name: "acme" }),
      "agentsSettingsReview",
    ],
    [
      "several plugins",
      [one("p-1", "acme"), one("p-2", "zeta"), one("p-3", "acme")],
      () => perCount("reviewChangesAre", 3),
      "agentsSettingsReview",
    ],
  ] as const)("in a document tells %s", async (_, all, said, see) => {
    told = [...all];

    render(<ReviewNotice doc="doc-1" />);

    expect((await line()).textContent).toBe(`${said()}${t(see)}`);
    expect(screen.getAllByRole("button")).toHaveLength(1);
    expect(sent("reviews_told")[0][1]).toStrictEqual({ doc: "doc-1", folder: null });
  });

  it.each([
    [
      "one",
      "f1",
      [one("p-1", "acme")],
      () => fill("reviewNewTold", "acme", "Minutes"),
      "agentDraftSee",
    ],
    [
      "one with no title",
      undefined,
      [one("p-1", "acme", "")],
      () => fill("reviewNewTold", "acme", t("untitledDoc")),
      "agentDraftSee",
    ],
    [
      "several of one plugin",
      "f1",
      [one("p-1", "acme"), one("p-2", "acme")],
      () => perCount("reviewNewBy", 2, { name: "acme" }),
      "agentsSettingsReview",
    ],
    [
      "several plugins",
      undefined,
      [one("p-1", "acme"), one("p-2", "zeta")],
      () => perCount("reviewNewAre", 2),
      "agentsSettingsReview",
    ],
  ] as const)("for new documents tells %s", async (_, folder, all, said, see) => {
    told = [...all];

    render(<ReviewNotice {...(folder && { folder })} />);

    expect((await line()).textContent).toBe(`${said()}${t(see)}`);
    expect(sent("reviews_told")[0][1]).toStrictEqual({ doc: null, folder: folder ?? null });
  });

  it("asks nothing while Tisty answers no proposals", async () => {
    delete served.doors["reviews.propose"];
    told = [one("p-1", "acme")];

    render(<ReviewNotice doc="doc-1" />);
    await act(async () => reviewsChanged());

    expect(tauri.invoke).not.toHaveBeenCalled();
    expect(screen.queryByRole("status")).toBeNull();
  });

  it("settles the words first, opens the newest and tells what is left", async () => {
    told = [one("p-2", "acme"), one("p-1", "zeta")];
    const order: string[] = [];
    shownNext = async ({ review }) => {
      order.push(`shown ${review}`);
      return shownReview({ review: String(review) });
    };
    const onTaken = vi.fn(async () => undefined);
    render(
      <ReviewNotice
        doc="doc-1"
        onSettle={async () => void order.push("settled")}
        onTaken={onTaken}
      />,
    );
    await line();

    await press("agentsSettingsReview");
    await screen.findByRole("dialog");
    expect(order).toStrictEqual(["settled", "shown p-2"]);
    await settle();
    told = [one("p-1", "zeta")];
    await press("reviewTake");

    await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
    await waitFor(async () =>
      expect((await line()).textContent).toBe(
        `${fill("reviewChangeTitle", "zeta")}${t("agentProposalSee")}`,
      ),
    );
    expect(onTaken).toHaveBeenCalledOnce();
    expect(desk.papersChanged).toHaveBeenCalledOnce();
  });

  it("goes once the last is discarded, and writes nothing", async () => {
    told = [one("p-1", "acme")];
    const onTaken = vi.fn(async () => undefined);
    render(<ReviewNotice folder="f1" onTaken={onTaken} />);
    await line();
    await press("agentDraftSee");
    await screen.findByRole("dialog");
    await settle();
    told = [];

    await press("agentDiscardChange");

    await waitFor(() => expect(screen.queryByRole("status")).toBeNull());
    expect(sent("review_leave")).toStrictEqual([
      ["review_leave", { review: "p-1", print: "print-of-proposed" }],
    ]);
    expect(onTaken).not.toHaveBeenCalled();
    expect(desk.papersChanged).not.toHaveBeenCalled();
  });

  it("keeps a refused yes open with its reason", async () => {
    told = [one("p-1", "acme")];
    render(<ReviewNotice doc="doc-1" />);
    await line();
    await press("agentProposalSee");
    await screen.findByRole("dialog");
    await settle();
    refusal = "reviewChanged";

    await press("reviewTake");

    expect((await screen.findByRole("alert")).textContent).toBe(t("reviewChanged"));
    expect(screen.queryByRole("dialog")).not.toBeNull();
  });

  it("says where it was asked to when what waits cannot be opened", async () => {
    told = [one("p-1", "acme")];
    shownNext = () => Promise.reject({ code: "reviewGone" });
    const onError = vi.fn();
    render(<ReviewNotice doc="doc-1" onError={onError} />);
    await line();

    await press("agentProposalSee");

    await waitFor(() => expect(onError).toHaveBeenCalledExactlyOnceWith(t("reviewGone")));
    expect(screen.queryByRole("dialog")).toBeNull();
  });
});

describe("all that waits in a document", () => {
  const here = (file: string) => (
    <WaitingHere
      doc={file}
      card={{ file } as never}
      carded={false}
      went={false}
      page={{} as never}
      style={{}}
    />
  );

  it("draws each once, and nothing of the one before", async () => {
    const complained = vi.spyOn(console, "error");
    told = [one("p-1", "acme")];
    const drawnHere = render(here("doc-1"));
    await screen.findByRole("status");

    drawnHere.rerender(here("doc-2"));
    await screen.findByRole("status");
    drawnHere.rerender(here("doc-3"));
    await screen.findByRole("status");

    expect(screen.getAllByText("a proposal of an agent")).toHaveLength(1);
    expect(screen.getAllByRole("status")).toHaveLength(1);
    expect(complained).not.toHaveBeenCalled();
    complained.mockRestore();
  });
});

describe("the words of the proposals", () => {
  const reviewing = (all: object) =>
    Object.keys(all)
      .filter((key) => /^review[A-Z]/.test(key))
      .sort();

  it.each([
    ["the window", en, es, fr],
    ["Rust", nativeEn, nativeEs, nativeFr],
  ])("of %s are there in the three languages", (_, english, spanish, french) => {
    expect(reviewing(english).length).toBeGreaterThan(0);
    expect(reviewing(spanish)).toStrictEqual(reviewing(english));
    expect(reviewing(french)).toStrictEqual(reviewing(english));
    for (const all of [english, spanish, french] as Record<string, string>[])
      for (const key of reviewing(english)) expect(all[key].trim(), key).not.toBe("");
  });
});
