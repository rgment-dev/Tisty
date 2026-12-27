import { useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { AGENTS_CHANGED } from "../agentsSync";
import { useDeskActsIfAny } from "../desk";
import {
  agentsDrafts,
  type Drafted,
  type DraftWhom,
  draftApprove,
  draftDiscard,
} from "../draftSettling";
import { t } from "../locales";
import { saidPlainly } from "../refusal";
import { draftSaid } from "./DraftFacts";
import DraftWindow from "./DraftWindow";
import { useSettled } from "./settled";
import { MILD } from "./Tidied";
import { plainToSee } from "./unseen";

function useDrafts(active: boolean): [Drafted[], () => void] {
  const [drafts, setDrafts] = useState<Drafted[]>([]);
  const [tick, setTick] = useState(0);
  useEffect(() => {
    if (!active) {
      setDrafts([]);
      return;
    }
    let live = true;
    const look = () =>
      void agentsDrafts()
        .then((all) => {
          if (live) setDrafts(Array.isArray(all) ? all : []);
        })
        .catch(() => undefined);
    look();
    window.addEventListener(AGENTS_CHANGED, look);
    return () => {
      live = false;
      window.removeEventListener(AGENTS_CHANGED, look);
    };
  }, [active, tick]);
  return [drafts, () => setTick((one) => one + 1)];
}

function Opened({ draft, onClose }: Readonly<{ draft: Drafted; onClose: () => void }>) {
  const desk = useDeskActsIfAny();
  const settled = useSettled();
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const say = (whom: DraftWhom | null) => {
    setBusy(true);
    setTrouble(undefined);
    const made = whom
      ? draftApprove(draft, whom).then(() => desk?.papersChanged())
      : draftDiscard(draft);
    made
      .then(onClose)
      .catch((problem) => setTrouble(saidPlainly(problem)))
      .finally(() => setBusy(false));
  };
  return createPortal(
    <DraftWindow
      draft={draft}
      leaning={null}
      ready={settled && !busy}
      busy={busy}
      trouble={trouble}
      onSaid={say}
      onClose={onClose}
    />,
    document.body,
  );
}

/** What an agent proposed to make, told in the folder of the agents where no plugin draws its page. */
export default function AgentDrafts({
  active,
  off = false,
}: Readonly<{ active: boolean; off?: boolean }>) {
  const [drafts, again] = useDrafts(active);
  const [open, setOpen] = useState<Drafted | null>(null);
  return (
    <>
      {drafts.length > 0 && (
        <div role="status" className="mt-4 flex flex-col gap-1.5 text-[11.5px]">
          {drafts.map((one) => (
            <div
              key={`${one.id}-${one.print}`}
              className="flex flex-wrap items-center gap-x-3 gap-y-1"
            >
              <span className="text-soft">{plainToSee(draftSaid(one))}</span>
              <button type="button" onClick={() => setOpen(one)} className={MILD}>
                {t("agentDraftSee")}
              </button>
            </div>
          ))}
          {off && <p className="text-faint">{t("agentProposalsOff")}</p>}
        </div>
      )}
      {open && (
        <Opened
          draft={open}
          onClose={() => {
            setOpen(null);
            again();
          }}
        />
      )}
    </>
  );
}
