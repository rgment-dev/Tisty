/** Words a page answers with once it is gone, and the ones it said when they were asked for. */
export type Late = { readonly words: string; readonly over: string };

/** Lays late words on the page open now; false when it cannot take them as it stands. */
type Take = (late: Late) => boolean;

const rounds = new Map<string, number>();
const saves = new Map<string, number>();
const takers = new Map<string, Take>();

/** Which showing of a task's page is the last one: whoever wrote on an earlier one knows no newer words. */
export const roundOf = (key: string): number => rounds.get(key) ?? 0;

export const shownAgain = (key: string): void => {
  rounds.set(key, roundOf(key) + 1);
};

/** How many times late words were saved: a page read meanwhile may not say them yet. */
export const lateSaves = (key: string): number => saves.get(key) ?? 0;

export const savedLate = (key: string): void => {
  saves.set(key, lateSaves(key) + 1);
};

export const takesLate = (key: string, take: Take): (() => void) => {
  takers.set(key, take);
  return () => {
    if (takers.get(key) === take) takers.delete(key);
  };
};

export const takenLate = (key: string, late: Late): boolean => takers.get(key)?.(late) ?? false;
