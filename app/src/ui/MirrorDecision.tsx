import { useState } from "react";
import { asksYes, clashSettle, newFileLeave, type WaitingShown, waitingLet } from "../api/clashes";
import type { ReviewLeaning } from "../plugins/kept/types";
import { saidPlainly } from "../refusal";
import ClashWindow from "./ClashWindow";
import YesWindow from "./YesWindow";

/** The window of what waits in a mirror, whichever it asks, and what the answer writes down. */
export default function MirrorDecision({
  shown,
  leaning,
  ready,
  onDone,
  onClose,
}: Readonly<{
  shown: WaitingShown;
  leaning: ReviewLeaning | null;
  ready: boolean;
  onDone: () => void;
  onClose: () => void;
}>) {
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const settle = (answer: Promise<void>) => {
    setBusy(true);
    setTrouble(undefined);
    answer
      .then(onDone)
      .catch((problem) => setTrouble(saidPlainly(problem)))
      .finally(() => setBusy(false));
  };
  const common = { ready: ready && !busy, busy, trouble, onClose };
  return asksYes(shown) ? (
    <YesWindow
      {...common}
      shown={shown}
      onYes={(seen) => settle(waitingLet(seen))}
      onLeave={(file) => settle(newFileLeave(file))}
    />
  ) : (
    <ClashWindow
      {...common}
      shown={shown}
      leaning={leaning}
      onKeep={(seen, keep) => settle(clashSettle(seen, keep))}
    />
  );
}
