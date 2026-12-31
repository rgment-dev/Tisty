import type { ChangeAsked } from "../plugins/asking/asking";
import { type Asking, useAnswer } from "./AskingParts";
import ChangeWindow from "./ChangeWindow";

/** What waits in a document, opened from a plugin: it is told whether it was approved, and no more. */
export default function ChangeAsking({ asked, question }: Asking<ChangeAsked>) {
  const { ready, busy, trouble, spent, no, yes } = useAnswer(question);
  return (
    <ChangeWindow
      change={asked.change}
      leaning={asked.leaning}
      ready={ready}
      busy={busy}
      spent={spent}
      trouble={trouble}
      onClose={no}
      onSaid={(said) => yes([said])}
    />
  );
}
