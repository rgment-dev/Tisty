import { useMemo } from "react";
import type { Filed } from "../../../core";
import { type TypeRow, useRows } from "../../kept/rows";

export interface Gathered {
  readonly row: TypeRow;
  /** The document the row opens, drawn as the row itself. */
  readonly main?: Filed;
  readonly under: readonly Filed[];
}

const stands = (doc: Filed): boolean => !doc.away && !doc.pageOf;

const isOf = (doc: Filed, kind: string, ideas: string | null | undefined): boolean => {
  if (kind === "diary") return doc.diary === true;
  if (kind === "ideas" && doc.file === ideas) return true;
  return doc.kinds?.includes(kind) === true;
};

/** Which document each type opens. `ideas` is the sheet Rust reads them from; the diary opens today instead. */
export const mainsOf = (
  docs: readonly Filed[],
  rows: readonly Pick<TypeRow, "kind">[],
  ideas?: string | null,
): ReadonlyMap<string, string> => {
  const mains = new Map<string, string>();
  for (const { kind } of rows) {
    if (kind === "diary") continue;
    const own = docs.filter((one) => stands(one) && !one.gone && isOf(one, kind, ideas));
    // The one Rust opens too: the oldest, and none that came from somebody else.
    const oldest = own
      .filter((one) => one.guest === null || one.guest === undefined)
      .reduce<Filed | undefined>((was, one) => (was && was.id < one.id ? was : one), undefined);
    const main = kind === "ideas" ? own.find((one) => one.file === ideas) : oldest;
    if (main) mains.set(kind, main.file);
  }
  return mains;
};

const yearOf = (book: Filed): number => Number(book.title.match(/[0-9]{4}/)?.[0] ?? 0);

const newestYear = (one: Filed, two: Filed): number =>
  yearOf(two) - yearOf(one) || two.title.localeCompare(one.title);

/** Every document of a type that has a row, under the first of its types that has one. */
export const gatheredIn = (
  docs: readonly Filed[],
  rows: readonly TypeRow[],
  mains: ReadonlyMap<string, string>,
): Gathered[] => {
  const ideas = mains.get("ideas");
  const taken = new Set<string>();
  return rows.map((row) => {
    const own = docs.filter(
      (one) => stands(one) && !taken.has(one.id) && isOf(one, row.kind, ideas),
    );
    for (const one of own) taken.add(one.id);
    const main = own.find((one) => one.file === mains.get(row.kind));
    const under = own.filter((one) => one !== main);
    return { row, main, under: row.kind === "diary" ? under.sort(newestYear) : under };
  });
};

export interface Typed {
  readonly gathered: readonly Gathered[];
  /** Whether a row holds it, or may once it is known which plugins are open. */
  readonly holds: (doc: Filed) => boolean;
  readonly opening: boolean;
}

/** `mains` comes from whoever knows every document, when these are only the ones a filter left. */
export const useTyped = (
  docs: readonly Filed[],
  ideas?: string | null,
  mains?: ReadonlyMap<string, string>,
): Typed => {
  const { rows, opening } = useRows();
  return useMemo(() => {
    const gathered = gatheredIn(docs, rows, mains ?? mainsOf(docs, rows, ideas));
    const taken = new Set(
      gathered
        .flatMap(({ main, under }) => [...(main ? [main] : []), ...under])
        .map((one) => one.id),
    );
    const waits = (doc: Filed) =>
      opening && stands(doc) && (doc.diary || doc.file === ideas || Boolean(doc.kinds?.length));
    return { gathered, holds: (doc) => taken.has(doc.id) || waits(doc), opening };
  }, [docs, rows, opening, ideas, mains]);
};
