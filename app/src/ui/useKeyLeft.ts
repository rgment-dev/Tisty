import { useCallback, useEffect, useState } from "react";
import { rekeyLeft, type SealShown } from "../core";

/** Files left with the key before: null until known, `unread` when the cloud could not be asked. */
export type KeyLeft = number | "unread" | null;

// Counting them lists the cloud, so it is asked when the card opens and after a deletion, not at every round.
export const useKeyLeft = (shown: SealShown | null): { keyLeft: KeyLeft; askAgain: () => void } => {
  const [heard, setHeard] = useState<KeyLeft>(null);
  const turned = shown?.state === "sealed" ? (shown.turned ?? 0) : 0;
  const ask = useCallback(() => {
    if (turned === 0) return () => {};
    let gone = false;
    rekeyLeft()
      .then((left) => gone || setHeard(left))
      .catch(() => gone || setHeard("unread"));
    return () => {
      gone = true;
    };
  }, [turned]);
  useEffect(ask, [ask]);
  return {
    keyLeft: turned === 0 ? null : (heard ?? shown?.keyLeft ?? null),
    askAgain: () => void ask(),
  };
};
