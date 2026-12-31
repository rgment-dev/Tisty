import { useState } from "react";
import { useDeskActsIfAny } from "../desk";
import type { ReviewAsked } from "../plugins/asking/asking";
import { saidPlainly } from "../refusal";
import { settleReview } from "../reviewSettling";
import { type Asking, useAnswer } from "./AskingParts";
import ReviewWindow from "./ReviewWindow";

/** What waits, opened from a plugin: it hears that it was opened, and never what the person chose. */
export default function ReviewAsking({ asked, question }: Asking<ReviewAsked>) {
  const desk = useDeskActsIfAny();
  const { ready, no, yes } = useAnswer(question);
  const [working, setWorking] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  return (
    <ReviewWindow
      shown={asked.review}
      leaning={asked.leaning}
      ready={ready && !working}
      busy={working}
      trouble={trouble}
      onClose={no}
      onSaid={(shown, said) => {
        setWorking(true);
        setTrouble(undefined);
        settleReview(shown, said)
          .then(() => {
            if (said !== "leave") desk?.papersChanged();
            yes([]);
          })
          .catch((problem) => setTrouble(saidPlainly(problem)))
          .finally(() => setWorking(false));
      }}
    />
  );
}
