import { useState } from "react";
import { useDeskActsIfAny } from "../desk";
import { t } from "../locales";
import type { DraftAsked } from "../plugins/asking";
import { saidPlainly } from "../refusal";
import { type Asking, Trouble, useAnswer } from "./AskingParts";
import { DraftFacts, draftSaid, useWhom } from "./DraftFacts";
import Modal from "./Modal";
import { mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

/** A draft of an assistant that a plugin opened: approving or discarding it here is the only yes there is. */
export default function DraftAsking({ asked, question }: Asking<DraftAsked>) {
  const { draft, leaning, settle } = asked;
  const desk = useDeskActsIfAny();
  const chosen = useWhom(draft);
  const answer = useAnswer(question);
  const [working, setWorking] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const ready = answer.ready && !working;
  const discards = leaning === "discard";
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
    <Modal
      title={plainToSee(draftSaid(draft))}
      wide="page"
      uncalled
      closable
      onClose={() => !working && answer.no()}
    >
      <div className="max-h-[65vh] overflow-auto text-[12.5px] text-ink">
        <DraftFacts draft={draft} chosen={chosen} />
      </div>
      <Trouble said={trouble ?? answer.trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button
          type="button"
          className={discards || !chosen.may ? strong : mild}
          disabled={!ready}
          onClick={() => settled(null)}
        >
          {t("agentDiscardChange")}
        </button>
        {chosen.may && (
          <button
            type="button"
            className={discards ? mild : strong}
            disabled={!ready}
            onClick={() => settled(chosen.whom ?? null)}
          >
            {t("agentDraftApprove")}
          </button>
        )}
      </div>
    </Modal>
  );
}
