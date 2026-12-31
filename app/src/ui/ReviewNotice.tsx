import { type CSSProperties, useEffect, useMemo, useState } from "react";
import { createPortal } from "react-dom";
import { onTold } from "../api/events";
import { type CallShown, callWaiting, isCall, takeCall } from "../callSettling";
import { useDeskActsIfAny } from "../desk";
import { fill, perCount, t } from "../locales";
import type { CallAsked, Question } from "../plugins/asking/asking";
import { DOORS } from "../plugins/kept/served";
import { saidPlainly } from "../refusal";
import {
  REVIEWS_CHANGED,
  type ReviewShown,
  type ReviewTold,
  reviewShown,
  reviewsTold,
  settleReview,
} from "../reviewSettling";
import CallAsking from "./CallAsking";
import { UnderTitle } from "./Modal";
import PluginFrom from "./PluginFrom";
import ReviewWindow from "./ReviewWindow";
import { BAR } from "./SaveBars";
import { useSettled } from "./settled";
import { plainToSee } from "./unseen";
import WaitingRow from "./WaitingRow";
import { keepsWords } from "./wordsBack";

interface Props {
  /** The document it is told in; left out, the folder, or none for what goes in no folder. */
  readonly doc?: string;
  readonly folder?: string;
  readonly style?: CSSProperties;
  /** Keeps the words not saved yet, before what waits is read against them. */
  readonly onSettle?: () => Promise<void>;
  readonly onTaken?: () => Promise<void>;
  /** Where trouble is told; left out, right here. */
  readonly onError?: (said: string) => void;
}

const answers = () => "reviews.propose" in DOORS;

function useTold(doc: string | undefined, folder: string | undefined): readonly ReviewTold[] {
  const [told, setTold] = useState<readonly ReviewTold[]>([]);
  useEffect(() => {
    if (!answers()) return;
    let live = true;
    const look = () =>
      void reviewsTold({ ...(doc && { doc }), ...(folder && { folder }) })
        .then((all) => live && setTold(Array.isArray(all) ? all : []))
        .catch(() => live && setTold([]));
    look();
    window.addEventListener(REVIEWS_CHANGED, look);
    const laid = onTold("reviews", look);
    return () => {
      live = false;
      laid.then((off) => off()).catch(() => {});
      window.removeEventListener(REVIEWS_CHANGED, look);
    };
  }, [doc, folder]);
  return told;
}

function Opened({
  shown,
  onTaken,
  onClose,
}: Readonly<{
  shown: ReviewShown;
  onTaken: (() => Promise<void>) | undefined;
  onClose: () => void;
}>) {
  const desk = useDeskActsIfAny();
  const settled = useSettled();
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  return createPortal(
    <ReviewWindow
      shown={shown}
      leaning={null}
      ready={settled && !busy}
      busy={busy}
      trouble={trouble}
      onClose={onClose}
      onSaid={(seen, said) => {
        setBusy(true);
        setTrouble(undefined);
        settleReview(seen, said)
          .then(async () => {
            onClose();
            if (said === "leave") return;
            await onTaken?.();
            desk?.papersChanged();
          })
          .catch((problem) => setTrouble(saidPlainly(problem)))
          .finally(() => setBusy(false));
      }}
    />,
    document.body,
  );
}

function Called({
  call,
  onTaken,
  onClose,
}: Readonly<{
  call: CallShown;
  onTaken: (() => Promise<void>) | undefined;
  onClose: () => void;
}>) {
  const desk = useDeskActsIfAny();
  const asked = useMemo<CallAsked & Pick<Question["asked"], "from">>(
    () => ({
      kind: "call",
      plugin: call.by,
      from: { id: call.plugin, provenance: call.provenance },
      call,
    }),
    [call],
  );
  const question: Question = {
    asked,
    no: onClose,
    yes: async () => {
      await takeCall(call, async () => {
        await onTaken?.();
        desk?.papersChanged();
      });
      onClose();
    },
  };
  return createPortal(
    <UnderTitle value={<PluginFrom from={asked.from} />}>
      <CallAsking asked={asked} question={question} />
    </UnderTitle>,
    document.body,
  );
}

/** One line however many wait, so nobody fills the screen with them: who proposes, and what or how many. */
const saidOf = (told: readonly ReviewTold[], inDoc: boolean): string => {
  const [first] = told;
  const by = new Set(told.map((one) => one.by));
  const name = first && by.size === 1 ? plainToSee(first.by) : null;
  if (told.length > 1) {
    return name
      ? perCount(inDoc ? "reviewChangesBy" : "reviewNewBy", told.length, { name })
      : perCount(inDoc ? "reviewChangesAre" : "reviewNewAre", told.length);
  }
  if (inDoc) return fill("reviewChangeTitle", name ?? "");
  return fill("reviewNewTold", name ?? "", plainToSee(first?.title ?? "") || t("untitledDoc"));
};

/** What plugins proposed here and waits for the person, told by Tisty where they would look for it. */
export default function ReviewNotice({ doc, folder, style, onSettle, onTaken, onError }: Props) {
  const told = useTold(doc, folder);
  const [open, setOpen] = useState<ReviewShown | null>(null);
  const [call, setCall] = useState<CallShown | null>(null);
  const [trouble, setTrouble] = useState<string>();
  const [first] = told;
  const inDoc = doc !== undefined;
  const said = saidOf(told, inDoc);
  const see = (one: ReviewTold) => {
    setTrouble(undefined);
    return Promise.resolve(onSettle?.())
      .then(() =>
        isCall(one.review)
          ? callWaiting(one.review).then(setCall)
          : reviewShown(one.review).then(setOpen),
      )
      .catch((problem) => (onError ?? setTrouble)(saidPlainly(problem)));
  };
  return (
    <>
      {first && (
        <div
          role="status"
          onMouseDown={keepsWords}
          style={style}
          className={inDoc ? BAR : "mt-4 flex flex-wrap items-center gap-x-3 gap-y-1 text-[11.5px]"}
        >
          <WaitingRow
            said={said}
            short
            see={t(
              told.length > 1
                ? "agentsSettingsReview"
                : inDoc
                  ? "agentProposalSee"
                  : "agentDraftSee",
            )}
            onSee={() => see(first)}
          />
        </div>
      )}
      {trouble && (
        <p role="alert" className="mt-2 text-[11.5px] text-urgent">
          {trouble}
        </p>
      )}
      {call && (
        <Called key={call.review} call={call} onTaken={onTaken} onClose={() => setCall(null)} />
      )}
      {open && (
        <Opened key={open.review} shown={open} onTaken={onTaken} onClose={() => setOpen(null)} />
      )}
    </>
  );
}
