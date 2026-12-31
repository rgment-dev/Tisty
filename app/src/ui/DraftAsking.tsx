import { useState } from "react";
import { useDeskActsIfAny } from "../desk";
import type { DraftAsked } from "../plugins/asking/asking";
import { saidPlainly } from "../refusal";
import { type Asking, useAnswer } from "./AskingParts";
import DraftWindow from "./DraftWindow";

/** A draft of an assistant that a plugin opened: approving or discarding it here is the only yes there is. */
export default function DraftAsking({ asked, question }: Asking<DraftAsked>) {
  const { draft, leaning, settle } = asked;
  const desk = useDeskActsIfAny();
  const answer = useAnswer(question);
  const [working, setWorking] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const settled = (whom: Parameters<typeof settle>[0]) => {
    setWorking(true);
    setTrouble(undefined);
    settle(whom)
      .then(() => {
        if (whom) desk?.papersChanged();
        answer.yes([]);
      })
      .catch((problem) => setTrouble(saidPlainly(problem)))
      .finally(() => setWorking(false));
  };
  return (
    <DraftWindow
      draft={draft}
      leaning={leaning}
      ready={answer.ready && !working}
      busy={working}
      trouble={trouble ?? answer.trouble}
      onSaid={settled}
      onClose={answer.no}
    />
  );
}
