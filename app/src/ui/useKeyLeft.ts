import { useCallback, useEffect, useRef, useState } from "react";
import { rekeyLeft, type SealShown } from "../core";

/** Files left with the key before: null until known, `unread` when the cloud could not be asked. */
export type KeyLeft = number | "unread" | null;

// Counting them lists the cloud, so it is asked when the card opens and after a deletion, not at every round.
export const useKeyLeft = (shown: SealShown | null): { keyLeft: KeyLeft; askAgain: () => void } => {
  const [heard, setHeard] = useState<KeyLeft>(null);
  const last = useRef(0);
  const turned = shown?.state === "sealed" ? (shown.turned ?? 0) : 0;
  const cloud = shown?.cloud;
  const wiping = Boolean(shown?.wiping);
  const askAgain = useCallback(() => {
    last.current += 1;
    const mine = last.current;
    const hear = (said: KeyLeft) => {
      if (mine === last.current) setHeard(said);
    };
    rekeyLeft().then(hear, () => hear("unread"));
  }, []);
  useEffect(() => {
    last.current += 1;
    setHeard(null);
  }, [turned, cloud]);
  useEffect(() => {
    if (turned > 0 && !wiping) askAgain();
  }, [turned, cloud, wiping, askAgain]);
  return { keyLeft: turned === 0 ? null : (heard ?? shown?.keyLeft ?? null), askAgain };
};
