import type { ClashAsked } from "../plugins/asking/asking";
import { type Asking, useAnswer } from "./AskingParts";
import MirrorDecision from "./MirrorDecision";

/** Opened from a plugin: it hears that it was opened, and never what the person answered. */
export default function ClashAsking({ asked, question }: Asking<ClashAsked>) {
  const { ready, no, yes } = useAnswer(question);
  return (
    <MirrorDecision
      shown={asked.clash}
      leaning={asked.leaning}
      ready={ready}
      onDone={() => yes([])}
      onClose={no}
    />
  );
}
