import { useState } from "react";
import { clashSettle } from "../api/clashes";
import type { ClashAsked } from "../plugins/asking";
import { saidPlainly } from "../refusal";
import { type Asking, useAnswer } from "./AskingParts";
import ClashWindow from "./ClashWindow";

/** Opened from a plugin: it hears that it was opened, and never which side the person kept. */
export default function ClashAsking({ asked, question }: Asking<ClashAsked>) {
  const { ready, no, yes } = useAnswer(question);
  const [working, setWorking] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  return (
    <ClashWindow
      shown={asked.clash}
      leaning={asked.leaning}
      ready={ready && !working}
      busy={working}
      trouble={trouble}
      onClose={no}
      onKeep={(shown, keep) => {
        setWorking(true);
        setTrouble(undefined);
        clashSettle(shown, keep)
          .then(() => yes([]))
          .catch((problem) => setTrouble(saidPlainly(problem)))
          .finally(() => setWorking(false));
      }}
    />
  );
}
