import { type CSSProperties, type RefObject, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { type AgentChange, type ChangeSaid, changeWaiting, settleChange } from "../changeSettling";
import { useDeskActs } from "../desk";
import { t } from "../locales";
import { useCardFell } from "../plugins/around";
import { drawsProposal, useCardHere } from "../plugins/cards";
import { useHosted } from "../plugins/host";
import { saidPlainly } from "../refusal";
import { changeTrouble } from "./AskingParts";
import ChangeWindow, { proposedBy } from "./ChangeWindow";
import { BAR } from "./SaveBars";
import { useSettled } from "./settled";
import { MILD } from "./Tidied";
import type { CardProps } from "./useProposal";
import { keepsWords } from "./wordsBack";

const useHere = () => {
  const here = useRef(true);
  useEffect(() => {
    here.current = true;
    return () => {
      here.current = false;
    };
  }, []);
  return here;
};

function Waiting({
  change,
  card,
  here,
  onClose,
}: Readonly<{
  change: AgentChange;
  card: CardProps;
  /** Whether its document is still the one open. */
  here: RefObject<boolean>;
  onClose: () => void;
}>) {
  const { papersChanged } = useDeskActs();
  const settled = useSettled();
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const say = (said: ChangeSaid) => {
    setBusy(true);
    settleChange(change, said)
      .then(onClose)
      .catch((problem) => setTrouble(changeTrouble(problem)))
      .then(async () => {
        // Another document may be open by now, and nothing of this one goes over it.
        if (said === "discard" || !here.current) return;
        if (card.editing) card.onEdit(false);
        await card.onTaken();
        papersChanged();
      })
      .catch((problem) => here.current && card.onError(saidPlainly(problem)))
      .finally(() => setBusy(false));
  };
  return createPortal(
    <ChangeWindow
      change={change}
      leaning={null}
      ready={settled && !busy}
      busy={busy}
      spent={trouble !== undefined}
      trouble={trouble}
      onSaid={say}
      onClose={() => !busy && onClose()}
    />,
    document.body,
  );
}

/** Whoever proposed a change to a document, told under it in every view of it, unless its own card says so. */
export default function ProposalBar({
  card,
  carded,
  went,
  style,
}: Readonly<{
  card: CardProps;
  /** Whether the card of the document is drawn over it. */
  carded: boolean;
  /** Agents is off: what was waiting is still the person's to answer. */
  went: boolean;
  style: CSSProperties;
}>) {
  const { file, doc } = card;
  const { mounted, waiting } = useCardHere(file, String(card.locked));
  const { plugins } = useHosted();
  const fell = useCardFell(file);
  const here = useHere();
  const [change, setChange] = useState<AgentChange | null>(null);
  const failed = (problem: unknown) => card.onError(saidPlainly(problem));
  const told = carded && !fell && (waiting || drawsProposal(mounted, plugins));
  // What is not saved yet goes first: the change is read over the words on disk.
  const see = () =>
    card
      .onSettle()
      .then(() => changeWaiting(file, "proposal"))
      .then((found) => {
        if (!found) return card.onTaken();
        // With Agents off nothing of it is written in the files of an assistant, a hook the least.
        setChange(went ? { ...found, registers: null, unregistered: null } : found);
      })
      .catch(failed);
  return (
    <>
      {doc.proposal && !told && (
        <div
          role="status"
          aria-label={t("agentProposalLabel")}
          onMouseDown={keepsWords}
          style={style}
          className={BAR}
        >
          <span className="text-soft">{proposedBy(doc.proposal.via)}</span>
          <button type="button" onClick={see} className={MILD}>
            {t("agentProposalSee")}
          </button>
          {went && <span className="text-faint">{t("agentProposalsOff")}</span>}
        </div>
      )}
      {/* It outlives the notice: approved and not registered here, there is still why to read. */}
      {change && (
        <Waiting change={change} card={card} here={here} onClose={() => setChange(null)} />
      )}
    </>
  );
}
