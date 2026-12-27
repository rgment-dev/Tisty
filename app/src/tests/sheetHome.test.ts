import { expect, it, vi } from "vitest";
import { t } from "../locales";
import type { Seat } from "../ui/pageWriter";
import { asideTold, homeHands, homeOf, keptHome } from "../ui/sheetHome";

const homed = (
  over: { here?: boolean; ours?: boolean; keep?: boolean; now?: string | null; last?: string } = {},
) => {
  const { here = true, ours = true, keep = true, now = null, last } = over;
  const said = {
    written: vi.fn(),
    kept: vi.fn(),
    told: vi.fn(),
    lost: vi.fn(),
    landed: vi.fn(),
    aside: vi.fn(),
  };
  const seat: Seat = {
    current:
      now === null
        ? null
        : (next) => {
            const words = next(now);
            if (words === null) return false;
            said.landed(words);
            return true;
          },
  };
  const hands = homeHands({
    home: { file: "uno.md", seats: new Set(), keep: keep ? said.kept : undefined, last },
    seat,
    text: () => "uno\n",
    here: () => here,
    ours: () => ours,
    written: said.written,
    told: said.told,
    lost: said.lost,
    aside: said.aside,
  });
  return { ...said, write: hands.write, late: hands.late ?? (() => {}) };
};

it("writes on the page while the sheet still shows the document", () => {
  const { write, written, kept } = homed();
  write("dos\n");
  expect(written).toHaveBeenCalledWith("dos\n");
  expect(kept).not.toHaveBeenCalled();
});

it("keeps the words in their own document once the sheet shows another", () => {
  const { write, late, written, kept, aside } = homed({ here: false, ours: false });
  write("dos\n");
  late("uno\n", "tres\n");
  expect(kept.mock.calls).toEqual([["dos\n", "uno\n"]]);
  expect(aside.mock.calls).toEqual([["tres\n"]]);
  expect(written).not.toHaveBeenCalled();
});

it("tells whoever holds the page when it went away with nobody else to keep it", () => {
  const { write, told, lost } = homed({ here: false, keep: false });
  write("dos\n");
  expect(told).toHaveBeenCalledWith("dos\n");
  expect(lost).not.toHaveBeenCalled();
});

it("writes nothing into another document when nobody keeps the words, and says so", () => {
  const { write, written, told, lost } = homed({ here: false, ours: false, keep: false });
  write("dos\n");
  expect(written).not.toHaveBeenCalled();
  expect(told).not.toHaveBeenCalled();
  expect(lost).toHaveBeenCalledWith(t("keyNoPlace"));
});

it("lands on the sheet that shows the same document by now, over its newer words", () => {
  const { write, landed, told } = homed({ here: false, keep: false, now: "de fuera\n\nuno\n" });
  write("uno más\n");
  expect(landed).toHaveBeenCalledWith("de fuera\n\nuno más\n");
  expect(told).not.toHaveBeenCalled();
});

it("keeps what was typed on the document after the late words were asked for", () => {
  const { late, kept } = homed({ here: false, last: "antes\n\nuno\n" });
  late("uno\n", "uno más\n");
  expect(kept.mock.calls.map(([words]) => words)).toEqual(["antes\n\nuno más\n"]);
});

it("lays late words over the late words before them, whose sheet is gone", () => {
  const { late, kept } = homed({ here: false, last: "uno\n" });
  late("uno\n", "uno\ndos\n");
  late("uno\ndos\n", "uno\ndos\ntres\n");
  expect(kept.mock.calls).toEqual([
    ["uno\ndos\n", "uno\n"],
    ["uno\ndos\ntres\n", "uno\ndos\n"],
  ]);
});

it("saves nothing over a document left saying something else, and keeps the words aside", () => {
  const { late, kept, aside } = homed({ here: false, last: "otra cosa\n" });
  late("uno\n", "dos\n");
  expect(kept).not.toHaveBeenCalled();
  expect(aside.mock.calls).toEqual([["dos\n"]]);
});

it("never saves over a sheet that shows the same document with words these no longer fit in", () => {
  const { write, kept, landed, aside } = homed({ here: false, now: "otra cosa\n" });
  write("dos\n");
  expect(kept).not.toHaveBeenCalled();
  expect(landed).not.toHaveBeenCalled();
  expect(aside.mock.calls).toEqual([["dos\n"]]);
});

it("lays late words over what the page says by then", () => {
  const { late, landed } = homed({ now: "antes\n\nuno\n" });
  late("uno\n", "uno más\n");
  expect(landed).toHaveBeenCalledWith("antes\n\nuno más\n");
});

it("keeps late words aside when they no longer find their place", () => {
  const { late, landed, aside } = homed({ now: "otra cosa\n" });
  late("uno\n", "dos\n");
  expect(landed).not.toHaveBeenCalled();
  expect(aside.mock.calls).toEqual([["dos\n"]]);
});

it("tells of words kept aside only whoever has left their page, which offers them back itself", () => {
  const [keep, told] = [vi.fn(), vi.fn()];
  asideTold(keep, () => false, told)("uno\n");
  expect(told).not.toHaveBeenCalled();
  asideTold(keep, () => true, told)("dos\n");
  expect(told.mock.calls).toEqual([[t("inPlaceAside")]]);
  expect(keep.mock.calls).toEqual([["uno\n"], ["dos\n"]]);
});

it("writes on the sheet that shows the document again, over what it shows", () => {
  const shown: string[] = [];
  const kept = vi.fn();
  const home = { file: "uno.md", seats: new Set<Seat>(), keep: kept, last: "uno\n" };
  home.seats.add({
    current: (next) => {
      const words = next("uno\n\notro\n");
      if (words !== null) shown.push(words);
      return words !== null;
    },
  });

  expect(keptHome(home, "Otra\n", "uno\n", "uno dos\n")).toBe(true);

  expect(shown).toEqual(["uno dos\n\notro\n"]);
  expect(kept).not.toHaveBeenCalled();
});

it("lays each key of a page being left after the ones before it, where its document shows again", () => {
  let there = "uno\ndos\n";
  const seat = {
    current: (next: (now: string) => string | null) => {
      there = next(there) ?? there;
      return true;
    },
  };
  const home = { ...homeOf("again.md"), seats: new Set([seat]), last: "uno\ndos\n" };
  for (const key of ["c", "d"]) {
    const was = home.last;
    keptHome(home, "", was, was.replace("\ndos", `${key}\ndos`));
  }
  expect(there).toBe("unocd\ndos\n");
  expect(home.last).toBe("unocd\ndos\n");
});
