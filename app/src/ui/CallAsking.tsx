import { useState } from "react";
import { leaveCall } from "../callSettling";
import { fill, t } from "../locales";
import type { CallAsked } from "../plugins/asking/asking";
import { troubleOf } from "../plugins/kept/keeping";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PluginAgentsAsking from "./PluginAgentsAsking";
import { mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

/** A call that waited, asked as it would be now. Closing it leaves it for later; only the person takes it out. */
export default function CallAsking({ asked, question }: Asking<CallAsked>) {
  const { call } = asked;
  const { ready } = useAnswer(question);
  const [leaving, setLeaving] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const leave = () => {
    setLeaving(true);
    setTrouble(undefined);
    leaveCall(call)
      .then(question.no)
      .catch((problem) => {
        setTrouble(troubleOf(problem));
        setLeaving(false);
      });
  };
  const discard = (writing: boolean) => (
    <button
      type="button"
      className={call.question ? `${mild} mr-auto` : strong}
      disabled={!ready || leaving || writing}
      onClick={leave}
    >
      {t("agentDiscardChange")}
    </button>
  );
  const by = plainToSee(call.by);
  if (call.question)
    return (
      <PluginAgentsAsking
        asked={{ ...call.question, kind: "agents", plugin: by }}
        question={question}
        note={call.stale ? t("reviewCallMoved") : undefined}
        beside={discard}
        trouble={trouble}
        held={leaving}
      />
    );
  return (
    <Modal title={fill("reviewChangeTitle", by)} wide uncalled onClose={question.no}>
      <p className="text-[12.5px] text-ink">{plainToSee(call.title) || t("untitledDoc")}</p>
      <Trouble said={trouble ?? (call.shut ? troubleOf(call.shut) : t("reviewUnfit"))} />
      <div className="mt-5 flex justify-end gap-2">{discard(false)}</div>
    </Modal>
  );
}
