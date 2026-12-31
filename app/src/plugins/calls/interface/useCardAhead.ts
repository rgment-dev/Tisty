import { type ReactNode, useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { keyWrites } from "../../../ui/pageWriter";

// Counted from the click: past it the document is shown with the room its card last took.
export const SHOWN_WITHIN_MS = 150;

interface Asked<C> {
  readonly file: string;
  /** What its card is drawn from, or null for a document with none. */
  readonly read: () => Promise<C | null>;
  /** Whether a page is on screen to lay the card over, unseen, while it is drawn. */
  readonly room: boolean;
}

/**
 * The card of the document on its way, drawn unseen over the one still shown, so both change at once. `stands` is whether
 * that of a document is still drawn since it was last open.
 */
export function useCardAhead<C extends { readonly file: string }>(
  asked: string | undefined,
  open: string | undefined,
  stands: (file: string) => boolean = () => false,
) {
  const standing = useRef(stands);
  standing.current = stands;
  const [ahead, setAhead] = useState<C | null>(null);
  const [preparing, setPreparing] = useState<string | null>(null);
  const clicked = useRef({ file: asked, at: performance.now() });
  if (clicked.current.file !== asked) clicked.current = { file: asked, at: performance.now() };
  const wait = useRef<{ readonly file: string; readonly go: () => void } | null>(null);
  const drawnOne = useRef<string | null>(null);

  const prepared = useCallback(({ file, read, room }: Asked<C>): Promise<void> => {
    const left = clicked.current.at + SHOWN_WITHIN_MS - performance.now();
    if (left <= 0) return Promise.resolve();
    setPreparing(file);
    return new Promise((done) => {
      const go = () => done();
      // The words may take far longer, and what is on screen meanwhile has its own buttons to press.
      setTimeout(() => {
        if (wait.current?.go === go) setPreparing(null);
        done();
      }, left);
      wait.current = { file, go };
      read()
        .then((card) => {
          if (wait.current?.go !== go) return;
          if (!card) return go();
          setAhead(card);
          if (!room || standing.current(file) || drawnOne.current === file) go();
        })
        .catch(go);
    });
  }, []);

  const drawn = useCallback((file: string) => {
    drawnOne.current = file;
    if (wait.current?.file === file) wait.current.go();
  }, []);

  const settled = useCallback(() => {
    wait.current = null;
    setPreparing(null);
  }, []);

  // Another one asked for meanwhile, or this one shown, and nobody waits for it any more.
  useEffect(() => {
    if (wait.current && wait.current.file !== asked) settled();
    if (!ahead || (ahead.file === asked && ahead.file !== open)) return;
    drawnOne.current = null;
    setAhead(null);
  }, [ahead, asked, open, settled]);

  const held = preparing !== null && preparing === asked && preparing !== open;
  return { ahead, held, prepared, drawn, settled };
}

// Only for a page that never comes, as one that broke while it was drawn.
export const WORDS_WITHIN_MS = 1_000;

interface Over<C> {
  readonly placed: ReactNode;
  readonly card: C | null;
}

interface Stands<C> extends Over<C> {
  /** The card of the document just opened, unseen until its words are drawn. */
  readonly next: C | null;
  readonly leaving: boolean;
}

/** What stands over the words of a document stays over them until the page shows those of the next one with a card. */
export function useOverWords<C>(open: string | undefined, left: (card: C) => C) {
  const [page, setPage] = useState<string | null>(null);
  const stood = useRef<{ readonly file: string; readonly over: Over<C> } | null>(null);
  const behind = open !== undefined && page !== null && page !== open;
  useEffect(() => {
    if (!behind) return;
    const never = setTimeout(() => setPage(null), WORDS_WITHIN_MS);
    return () => clearTimeout(never);
  }, [behind]);
  /** `laid` is whether the document is on the sheet, the only place where a card lies over the words. */
  const over = (now: Over<C>, laid: boolean): Stands<C> => {
    const was = stood.current;
    if (laid && behind && now.card && was?.file === page) {
      const { placed, card } = was.over;
      return { placed, card: card && left(card), next: now.card, leaving: true };
    }
    if (!laid || open === undefined) stood.current = null;
    else if (!behind) stood.current = { file: open, over: now };
    return { ...now, next: null, leaving: false };
  };
  const now = useRef({ open, behind });
  now.current = { open, behind };
  // A page made anew on the way goes first and then shows the words it had, still those of the document before.
  const pageShown = useCallback((itsOwn: boolean | null) => {
    if (itsOwn) setPage(now.current.open ?? null);
    else if (itsOwn === null && !now.current.behind) setPage(null);
  }, []);
  return { over, pageShown, behind };
}

/**
 * What lost the keys while its document was held gets them back, unless the person took them elsewhere; those that a page
 * would have written meanwhile are told once as lost.
 */
export function useKeysBack(held: boolean, onLost?: () => void) {
  const told = useRef(onLost);
  told.current = onLost;
  const within = useRef<HTMLElement>(null);
  const had = useRef<Element | null>(null);
  useLayoutEffect(() => {
    if (held) {
      const now = document.activeElement;
      had.current = now && within.current?.contains(now) ? now : null;
      // Whether its keys write is known of the page they were on, not of the one that follows.
      const lostHere = told.current;
      if (!lostHere || !(had.current instanceof HTMLIFrameElement)) return;
      let lost = false;
      const keyed = (event: KeyboardEvent) => {
        if (event.target !== document.body || !keyWrites(event)) return;
        event.preventDefault();
        lost = true;
      };
      window.addEventListener("keydown", keyed, true);
      return () => {
        window.removeEventListener("keydown", keyed, true);
        if (lost) lostHere();
      };
    }
    const was = had.current;
    had.current = null;
    if (was instanceof HTMLElement && was.isConnected && document.activeElement === document.body)
      was.focus({ preventScroll: true });
  }, [held]);
  return within;
}
