import { useEffect, useSyncExternalStore } from "react";

// One that never got to open is let go, so its versions do not come up the next time the document is.
const WAITS_MS = 10_000;

let asked: { readonly doc: string; readonly at: number } | null = null;
const told = new Set<() => void>();

const set = (next: typeof asked) => {
  asked = next;
  for (const one of told) one();
};

/** The earlier versions of a document are asked for from outside it, and shown once it is open. */
export const askHistory = (doc: string) => set({ doc, at: performance.now() });

const subscribe = (change: () => void) => {
  told.add(change);
  return () => {
    told.delete(change);
  };
};

export const useHistoryAsked = (open: string | undefined, show: (doc: string) => void) => {
  const now = useSyncExternalStore(subscribe, () => asked);
  useEffect(() => {
    if (!now || now.doc !== open) return;
    set(null);
    if (performance.now() - now.at < WAITS_MS) show(now.doc);
  }, [now, open, show]);
};
