import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";

// Past it the words are shown without their card, which takes its place whenever it comes.
export const CARD_WITHIN_MS = 4_000;
// Out of sight they cost little, and going back to one of these documents waits for nothing.
export const CARDS_KEPT = 4;

/** The cards drawn so far, by the document of each. */
export function useCardsDrawn() {
  const [files, setFiles] = useState<ReadonlySet<string>>(() => new Set());
  const drawn = useCallback(
    (file: string) => setFiles((was) => (was.has(file) ? was : new Set(was).add(file))),
    [],
  );
  const gone = useCallback(
    (file: string) =>
      setFiles((was) => {
        if (!was.has(file)) return was;
        const now = new Set(was);
        now.delete(file);
        return now;
      }),
    [],
  );
  return { files, drawn, gone };
}

interface Opening {
  readonly file: string | undefined;
  /** Whether a card stands over its words, or is to. */
  readonly carded: boolean;
  readonly drawn: boolean;
  /** The page still shows the words of the document before. */
  readonly behind: boolean;
  /** Those words are under their own card, whole. */
  readonly whole: boolean;
}

/** `waits` until a document can be seen whole, its card and its words at once; `late` once that took too long. */
export function useCardWaited({ file, carded, drawn, behind, whole }: Opening) {
  const veiled = useRef<string | null>(null);
  const [late, setLate] = useState<string | null>(null);
  const unseen = behind && (veiled.current === file || !whole);
  const coming = file !== undefined && carded && (!drawn || unseen);
  // Once drawn and not while drawing: a drawing given up halfway knows nothing of the card yet.
  useLayoutEffect(() => {
    veiled.current = coming ? file : null;
  }, [coming, file]);
  useEffect(() => {
    if (!coming) return setLate(null);
    const waited = setTimeout(() => setLate(file), CARD_WITHIN_MS);
    return () => clearTimeout(waited);
  }, [coming, file]);
  const isLate = coming && late === file;
  return { waits: coming && !isLate, late: isLate };
}

/** The last cards that stood over a document, the one that stands now among them. */
export function useCardsKept<C>(
  shown: C | null,
  fileOf: (card: C) => string,
  drawn: ReadonlySet<string>,
): readonly C[] {
  const kept = useRef<readonly C[]>([]);
  const others = kept.current.filter(
    (one) => drawn.has(fileOf(one)) && (!shown || fileOf(one) !== fileOf(shown)),
  );
  const now = shown && drawn.has(fileOf(shown)) ? [shown, ...others] : others;
  kept.current = now.slice(0, CARDS_KEPT + 1);
  return kept.current;
}
