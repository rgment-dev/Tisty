import { useSyncExternalStore } from "react";

export type Stored<T> = {
  current: () => T;
  /** False when the browser refused to keep it (its room is full): it lasts only until the window goes. */
  put: (next: T) => boolean;
  subscribe: (change: () => void) => () => void;
};

/** Reads what is kept, and draws again when it changes. A hook by name, so the compiler never caches its call. */
export const useStored = <T>(one: Stored<T>): T => useSyncExternalStore(one.subscribe, one.current);

export const stored = <T>(key: string, read: (said: Record<string, unknown>) => T): Stored<T> => {
  const told = new Set<() => void>();
  let now: { value: T } | null = null;

  const kept = (): T => {
    try {
      const said: unknown = JSON.parse(localStorage.getItem(key) ?? "{}");
      return read(said && typeof said === "object" ? (said as Record<string, unknown>) : {});
    } catch {
      return read({});
    }
  };

  const current = (): T => {
    now ??= { value: kept() };
    return now.value;
  };

  const put = (next: T): boolean => {
    now = { value: next };
    let kept = true;
    try {
      localStorage.setItem(key, JSON.stringify(next));
    } catch {
      kept = false;
    }
    for (const one of told) one();
    return kept;
  };

  // Heard even while nothing on screen uses it, or what another window changes meanwhile would never be read.
  window.addEventListener("storage", (seen) => {
    if (seen.key !== key) return;
    now = null;
    for (const one of told) one();
  });

  const subscribe = (change: () => void) => {
    told.add(change);
    return () => {
      told.delete(change);
    };
  };

  return { current, put, subscribe };
};
