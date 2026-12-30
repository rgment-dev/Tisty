import { useLayoutEffect, useSyncExternalStore } from "react";
import { platform } from "tisty-platform";
import { stored, useStored } from "./stored";

export type Breadth = { width: number | null; folded: boolean };

type Sway = "free" | "giving" | "held";

export const RAIL = platform.chrome.rail;
export const NARROWEST = 294;
export const WIDEST = 480;
export const FOLDS_UNDER = NARROWEST;
export const WIDE_WINDOW = 1440;
// Under this a sidebar left open takes close to half the window, so it folds whatever the view asks.
export const NARROW_WINDOW = 880;
const AS_SHIPPED_WIDTH = 304;
const AS_SHIPPED_WIDE = 316;
const LIVE = "--tisty-side-live";

const fitted = (width: number): number => Math.round(Math.min(WIDEST, Math.max(NARROWEST, width)));

const GUTTER = 8;

const kept = stored<Breadth>("tisty.breadth", (said) => ({
  width: typeof said.width === "number" ? fitted(said.width) : null,
  folded: said.folded === true,
}));

const room = { need: 0, soft: false, held: false };
const heard = new Set<() => void>();
const tell = () => {
  for (const one of heard) one();
};

const COMPANION_WIDE = 360;
const COMPANION_NARROW = 320;

let accompanied = false;

/// What a view that stands beside takes of the window. It gives way first, so what it stands beside keeps its room.
const companionRoom = (): number =>
  accompanied
    ? Math.min(COMPANION_WIDE, Math.max(COMPANION_NARROW, window.innerWidth - NARROW_WINDOW))
    : 0;

const shipped = (across: number): number =>
  across >= WIDE_WINDOW ? AS_SHIPPED_WIDE : AS_SHIPPED_WIDTH;

// A sidebar wider than the view can spare narrows before anything on the right goes, and only where that is enough.
const openWidth = (across: number, need: number, width: number | null): number => {
  const open = width ?? shipped(across);
  const spared = across - GUTTER - need;
  return spared >= NARROWEST ? Math.min(open, spared) : open;
};

/// Whether what the view asks for fits past the sidebar the person chose, narrowed if need be.
export const leavesRoom = (across: number, need: number, { width, folded }: Breadth): boolean =>
  across - (folded ? RAIL : openWidth(across, need, width)) - GUTTER >= need;

/// What a soft view asks for goes without its right side instead, so only a narrow window folds the sidebar for it.
export const givesWay = (
  across: number,
  need: number,
  width: number | null,
  soft = false,
): boolean => {
  if (across < NARROW_WINDOW) return true;
  if (!need || soft) return false;
  return (
    !leavesRoom(across, need, { width, folded: false }) &&
    leavesRoom(across, need, { width, folded: true })
  );
};

const needed = () => (room.need ? room.need + companionRoom() : 0);

const crowded = () => givesWay(window.innerWidth, needed(), kept.current().width, room.soft);

const shownWidth = (): number | null => {
  const { width } = kept.current();
  const across = window.innerWidth;
  const open = openWidth(across, needed(), width);
  return open === (width ?? shipped(across)) ? width : open;
};

const sway = (): Sway => (crowded() ? (room.held ? "held" : "giving") : "free");

const settle = () => {
  if (!crowded()) room.held = false;
};

const resized = () => {
  settle();
  tell();
};

const watch = (change: () => void) => {
  if (!heard.size) window.addEventListener("resize", resized);
  heard.add(change);
  return () => {
    heard.delete(change);
    if (!heard.size) window.removeEventListener("resize", resized);
  };
};

const seen = (now: Breadth, how: Sway, width: number | null): Breadth => ({
  width,
  folded: how === "free" ? now.folded : how === "giving",
});

const current = (): Breadth => seen(kept.current(), sway(), shownWidth());

export const useBreadth = (): Breadth => {
  const now = useStored(kept);
  const how = useSyncExternalStore(watch, sway);
  return seen(now, how, useSyncExternalStore(watch, shownWidth));
};

export const useLeavesRoom = (need: number): boolean => {
  const { width, folded } = useStored(kept);
  return useSyncExternalStore(watch, () =>
    leavesRoom(window.innerWidth, need + companionRoom(), { width, folded }),
  );
};

export const useCompanionRoom = (): number => useSyncExternalStore(watch, companionRoom);

export const useAccompanied = (stands: boolean) =>
  useLayoutEffect(() => {
    if (accompanied === stands) return;
    accompanied = stands;
    room.held = false;
    tell();
  }, [stands]);

export const useChosenBreadth = (): Breadth => useStored(kept);

export const useRoomFor = (need: number, soft = false) =>
  useLayoutEffect(() => {
    if (room.need === need && room.soft === soft) return;
    room.need = need;
    room.soft = soft;
    room.held = false;
    tell();
  }, [need, soft]);

// A sidebar the window narrowed shows less than was chosen, and widening it there does not forget the rest.
const chosenOver = (width: number | null): number | null => {
  const was = kept.current().width;
  const shown = shownWidth();
  const narrowed = was !== null && shown !== null && shown < was;
  return narrowed && width !== null && width >= shown ? Math.max(was, width) : width;
};

const put = (asked: number | null, folded: boolean) => {
  const width = chosenOver(asked);
  if (!crowded()) return kept.put({ width, folded });
  room.held = !folded;
  kept.put({ ...kept.current(), width });
  settle();
  tell();
};

export const fold = (folded: boolean) => put(kept.current().width, folded);

export const flipFold = () => fold(!current().folded);

export const unwiden = () => put(null, false);

export const nudge = (from: number, by: number) => {
  if (current().folded) {
    if (by > 0) fold(false);
    return;
  }
  if (by < 0 && from <= NARROWEST) return fold(true);
  put(fitted(from + by), false);
};

export const dragTo = (width: number) =>
  width < FOLDS_UNDER ? fold(true) : put(fitted(width), false);

export const dragging = (width: number) => {
  const root = document.documentElement;
  root.style.setProperty(LIVE, `${fitted(width)}px`);
  root.dataset.resizing = "";
};

export const stopDragging = () => {
  const root = document.documentElement;
  root.style.removeProperty(LIVE);
  delete root.dataset.resizing;
};

export const railed = (breadth: Breadth, keeping: boolean): Breadth =>
  keeping && breadth.folded ? { ...breadth, folded: false } : breadth;

export const sideWidth = (breadth: Breadth, wide: boolean): number => {
  if (breadth.folded) return RAIL;
  return breadth.width ?? (wide ? AS_SHIPPED_WIDE : AS_SHIPPED_WIDTH);
};

export const chosenWidth = (breadth: Breadth): number | null =>
  breadth.folded ? RAIL : breadth.width;

export type Measure = "narrow" | "normal" | "wide" | "full";

export const MEASURES: readonly Measure[] = ["narrow", "normal", "wide", "full"];

// The default is the line that reads in one sweep of the eye, some 60 to 80 letters; who chose another keeps it.
export const SHOWN_MEASURE: Measure = "narrow";

const isMeasure = (said: unknown): said is Measure =>
  typeof said === "string" && (MEASURES as readonly string[]).includes(said);

// Kept by the computer, never in the document: how wide it reads is the reader's, not its words'.
const measured = stored<Record<string, Measure>>("tisty.measure", (said) =>
  Object.fromEntries(
    Object.entries(said).filter((pair): pair is [string, Measure] => isMeasure(pair[1])),
  ),
);

export const measureOf = (doc: string, kept: Record<string, Measure>): Measure =>
  kept[doc] ?? SHOWN_MEASURE;

export const measureNow = (doc: string): Measure => measureOf(doc, measured.current());

export const useMeasure = (doc: string | undefined): Measure => {
  const kept = useStored(measured);
  return doc ? measureOf(doc, kept) : SHOWN_MEASURE;
};

export const measureFor = (doc: string, measure: Measure) => {
  const { [doc]: _was, ...others } = measured.current();
  measured.put(measure === SHOWN_MEASURE ? others : { ...others, [doc]: measure });
};
