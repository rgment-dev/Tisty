import { useEffect, useState } from "react";
import { onTold, type Told } from "../../api/events";

/** What waits for the person's word, read from Rust each time it says so: nothing a plugin says reaches it. */
export function useOnScreen<T>(word: keyof Told, read: () => Promise<T | null>): T | null {
  const [waits, setWaits] = useState<T | null>(null);
  useEffect(() => {
    let live = true;
    let asked = 0;
    const look = () => {
      asked += 1;
      const mine = asked;
      return read().then(
        (now) => {
          if (live && mine === asked) setWaits(now ?? null);
        },
        () => undefined,
      );
    };
    const heard = onTold(word, () => void look());
    // One may have been waiting since before this window was drawn again.
    void heard.then(look).catch(() => undefined);
    return () => {
      live = false;
      void heard.then((off) => off()).catch(() => undefined);
    };
  }, [word, read]);
  return waits;
}
