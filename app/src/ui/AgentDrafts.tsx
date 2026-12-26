import { useEffect, useState } from "react";
import { AGENTS_CHANGED } from "../agentsSync";
import { useDeskActsIfAny } from "../desk";
import { agentsDrafts, type Drafted, draftApprove, draftDiscard } from "../draftSettling";
import { stamped } from "../format";
import { fill, t } from "../locales";
import { saidPlainly } from "../refusal";
import { sure } from "../sure";
import { useMinute } from "../today";
import Action from "./Action";
import { DraftFacts, draftNamed, draftSaid, useWhom } from "./DraftFacts";
import Glyph from "./Glyph";

export function useDrafts(active: boolean): [Drafted[], () => void] {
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

function DraftCard({ draft, onDone }: { draft: Drafted; onDone: () => void }) {
  const minute = useMinute();
  const desk = useDeskActsIfAny();
  const chosen = useWhom(draft);
  const { whom, may } = chosen;
  const [trouble, setTrouble] = useState<string | null>(null);
  const hook = draft.kind === "hook";
  const failed = (e: unknown) => setTrouble(saidPlainly(e));
  const approve = () => {
    if (!whom) return;
    void sure(t(hook ? "agentDraftApproveSureHook" : "agentDraftApproveSure"))
      .then((yes) =>
        yes
          ? draftApprove(draft, whom).then(() => {
              desk?.papersChanged();
              onDone();
            })
          : undefined,
      )
      .catch(failed);
  };
  const discard = () =>
    void sure(t("agentDraftDiscardSure"))
      .then((yes) => (yes ? draftDiscard(draft).then(onDone) : undefined))
      .catch(failed);
  return (
    <section
      aria-label={draftNamed(draft)}
      className="mt-3 rounded-[10px] bg-hue-purple/10 px-3.5 py-2.5 text-[12.5px] text-ink"
    >
      <p className="flex items-center gap-1.5 font-medium text-hue-purple">
        <Glyph name="pencil" className="h-[14px] w-[14px] shrink-0" />
        {draftSaid(draft)}
        <span className="font-normal text-faint">· {stamped(draft.at, minute)}</span>
      </p>
      <DraftFacts draft={draft} chosen={chosen} />
      {trouble && <p className="mt-1 text-hue-red">{trouble}</p>}
      <div className="mt-2.5 flex flex-wrap gap-2">
        {may && <Action glyph="done" label={t("agentDraftApprove")} onClick={approve} />}
        <Action glyph="close" label={t("agentDiscardChange")} onClick={discard} />
      </div>
    </section>
  );
}

export default function AgentDrafts({ active, off = false }: { active: boolean; off?: boolean }) {
  const [drafts, again] = useDrafts(active);
  if (drafts.length === 0) return null;
  return (
    <section aria-label={fill("agentDraftsTitle", String(drafts.length))} className="mt-4">
      <h2 className="text-[10.5px] font-semibold tracking-[0.05em] text-faint uppercase">
        {fill("agentDraftsTitle", String(drafts.length))}
      </h2>
      {off && <p className="mt-1.5 text-[12.5px] text-soft">{t("agentProposalsOff")}</p>}
      {drafts.map((one) => (
        <DraftCard key={`${one.id}-${one.print}`} draft={one} onDone={again} />
      ))}
    </section>
  );
}
