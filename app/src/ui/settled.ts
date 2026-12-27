import { useEffect, useState } from "react";

// Long enough to have seen the question: a click or a key meant for what was there before never answers it.
export const SETTLES_MS = 700;

// Counts only while the window is in front, and starts over with every press made before its time, or once `shown` is another.
export function useSettled(shown: unknown = null): boolean {
  const [seen, setSeen] = useState<{ readonly shown: unknown }>();
  const settled = seen !== undefined && seen.shown === shown;
  useEffect(() => {
    if (settled) return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const stop = () => clearTimeout(timer);
    const start = () => {
      stop();
      if (!document.hidden && document.hasFocus())
        timer = setTimeout(() => setSeen({ shown }), SETTLES_MS);
    };
    start();
    window.addEventListener("focus", start);
    window.addEventListener("blur", stop);
    document.addEventListener("visibilitychange", start);
    window.addEventListener("pointerdown", start, true);
    window.addEventListener("keydown", start, true);
    return () => {
      stop();
      window.removeEventListener("focus", start);
      window.removeEventListener("blur", stop);
      document.removeEventListener("visibilitychange", start);
      window.removeEventListener("pointerdown", start, true);
      window.removeEventListener("keydown", start, true);
    };
  }, [settled, shown]);
  return settled;
}
