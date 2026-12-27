import { t } from "../locales";
import type { Hands, Seat } from "./pageWriter";
import { laidOver } from "./tableMeanwhile";

/** The document a sheet shows, and who keeps its words once the sheet shows another. */
export type Home = {
  readonly file?: string;
  readonly seats: Set<Seat>;
  keep?: (words: string, over?: string) => void;
  last?: string;
};

// A page never written yet goes by a name of its own until its first save gives it a file.
export const sameDocument = (was: string | undefined, now: string | undefined) =>
  was === now || Boolean(was?.startsWith("unwritten:"));

// Weak, so a document's home is let go once no sheet shows it and no answer is on its way to it.
const homes = new Map<string, WeakRef<Home>>();

/** The one home of a document, whichever sheet shows it, so a late answer finds where it is shown now. */
export const homeOf = (file: string | undefined): Home => {
  const known = file === undefined ? undefined : homes.get(file)?.deref();
  if (known) return known;
  const made: Home = { file, seats: new Set() };
  if (file !== undefined) homes.set(file, new WeakRef(made));
  return made;
};

/** The words a sheet leaves and who keeps them go together: another sheet may hand its keeper a different text. */
export const leftBehind = (home: Home, words: string, keep: Home["keep"]) => {
  home.last = words;
  home.keep = keep;
};

/** Lands an answer in the document it was asked on, on the sheet that shows it or by whoever keeps its words. */
export const landedHome = (
  home: Home,
  next: (now: string) => string | null,
  now?: string,
): boolean => {
  const shown = [...home.seats].reverse().find((one) => one.current);
  if (shown) return shown.current?.(next) ?? false;
  const over = home.last ?? now;
  const laid = home.keep && over !== undefined ? next(over) : null;
  if (laid === null) return false;
  home.keep?.(laid, over);
  home.last = laid;
  return true;
};

export const keptHome = (home: Home, now: string, was: string, next: string): boolean =>
  landedHome(home, (there) => laidOver(was, next, there), now);

/** Keeps words aside. Their own page offers them back, so only whoever has left it is told. */
export const asideTold =
  (keep: (words: string) => void, away: () => boolean, told: (notice: string) => void) =>
  (words: string): void => {
    keep(words);
    if (away()) told(t("inPlaceAside"));
  };

type Reach = {
  readonly home: Home;
  readonly seat: Seat | null;
  readonly text: () => string;
  readonly here: () => boolean;
  readonly ours: () => boolean;
  readonly written: (next: string) => void;
  readonly told: (words: string) => void;
  readonly lost: (notice: string) => void;
  readonly aside: (words: string) => void;
};

/** Reads and writes the document the words were typed on, whichever one the sheet shows when they arrive. */
export const homeHands = (reach: Reach): Pick<Hands, "text" | "write" | "late"> => {
  const { home, seat, here, ours, written, told, lost, aside } = reach;
  const text = () => (here() ? reach.text() : (home.last ?? reach.text()));
  const landed = (was: string, next: string) =>
    seat?.current?.((now) => laidOver(was, next, now)) ?? false;
  const kept = (was: string, words: string) => {
    // Another sheet may show the same document by now, and what it says is newer than these words.
    const shown = seat?.current;
    if (shown || home.keep) {
      if (!(shown ? landed(was, words) : keptHome(home, text(), was, words))) aside(words);
    } else if (ours()) told(words);
    else lost(t("keyNoPlace"));
  };
  return {
    text,
    write: (next) => (here() ? written(next) : kept(text(), next)),
    late: (was, next) => {
      if (!here()) return kept(was, next);
      if (!landed(was, next)) aside(next);
    },
  };
};
