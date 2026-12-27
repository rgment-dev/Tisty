import type { Drafted, DraftWhom } from "../draftSettling";
import { t } from "../locales";
import { Trouble } from "./AskingParts";
import { DraftFacts, draftSaid, useWhom } from "./DraftFacts";
import Modal from "./Modal";
import { mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

interface Props {
  readonly draft: Drafted;
  /** Which answer stands out, where the person came with one in mind. */
  readonly leaning: "approve" | "discard" | null;
  readonly ready: boolean;
  readonly busy: boolean;
  readonly trouble?: string | undefined;
  readonly onSaid: (whom: DraftWhom | null) => void;
  readonly onClose: () => void;
}

/** The only place where what an agent proposed to make is approved or discarded. */
export default function DraftWindow({
  draft,
  leaning,
  ready,
  busy,
  trouble,
  onSaid,
  onClose,
}: Props) {
  const chosen = useWhom(draft);
  const discards = leaning === "discard";
  return (
    <Modal
      title={plainToSee(draftSaid(draft))}
      wide="page"
      uncalled
      closable
      onClose={() => !busy && onClose()}
    >
      <div className="max-h-[65vh] overflow-auto text-[12.5px] text-ink">
        <DraftFacts draft={draft} chosen={chosen} />
      </div>
      <Trouble said={trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button
          type="button"
          className={discards || !chosen.may ? strong : mild}
          disabled={!ready}
          onClick={() => onSaid(null)}
        >
          {t("agentDiscardChange")}
        </button>
        {chosen.may && (
          <button
            type="button"
            className={discards ? mild : strong}
            disabled={!ready}
            onClick={() => onSaid(chosen.whom ?? null)}
          >
            {t("agentDraftApprove")}
          </button>
        )}
      </div>
    </Modal>
  );
}
