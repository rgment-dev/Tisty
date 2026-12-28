import { type ReactNode, useCallback, useEffect, useState } from "react";
import { onTold } from "../api/events";
import { accessGone, notOffered } from "../cloudState";
import { carding, unstuck } from "../coming";
import {
  rekeyBegin,
  type SealShown,
  type SealTurn,
  sealingBegin,
  sealingCancel,
  sealingResume,
  sealingShown,
} from "../core";
import { numbered } from "../format";
import { identityBegin, identityPhrase, identityShown } from "../identity";
import { cloudNamed, fill, t } from "../locales";
import { plainly, saidPlainly } from "../refusal";
import { type RowId, settingAt } from "../settingsRows";
import { sure } from "../sure";
import { lookAgain, useSyncSeen } from "../syncSeen";
import { LetMeIn, LetThemIn } from "./Admitting";
import BackSteps from "./BackSteps";
import Card, { type Run, type Word } from "./Card";
import { useCareful } from "./Careful";
import Entering from "./Entering";
import Phrasing from "./Phrasing";
import { Note, NoteButton } from "./RowNotes";
import { mild, risky, strong } from "./Rows";
import { BeforeRekeying, BeforeSealing } from "./SealBefore";
import SealDamaged from "./SealDamaged";
import SealExits from "./SealExits";
import SealProgress from "./SealProgress";
import { useKeyLeft } from "./useKeyLeft";
import { useReconnect } from "./useReconnect";
import { held as isHeld, type Working } from "./working";

interface Props {
  round?: string | null;
  phrased?: number;
  onPhrased?: () => void;
  busy: Working;
  run: Run;
  tell: (word?: Word) => void;
  fail: (word?: Word) => void;
  onChanged: () => void;
  onSync?: () => void;
  onLocked?: (locked: boolean) => void;
  carry?: () => void;
  clear?: (card: "sealing") => void;
}

type Phrase = { words: string[]; fingerprint: string };

const card = "sealing" as const;

export default function Sealing({
  round,
  phrased,
  onPhrased,
  busy,
  run,
  tell,
  fail,
  onChanged,
  onSync,
  onLocked,
  carry,
  clear,
}: Props) {
  const held = isHeld(busy, card);
  const { state, status } = useSyncSeen();
  const [lostSaid, setLostSaid] = useState(false);
  const careful = useCareful();
  const [shown, setShown] = useState<SealShown | null>(null);
  const [asking, setAsking] = useState<"sealing" | "rekeying" | null>(null);
  const [starting, setStarting] = useState(false);
  const [wiping, setWiping] = useState(false);
  const [phrase, setPhrase] = useState<Phrase | null>(null);
  const [letting, setLetting] = useState<"me" | "them" | "phrase" | null>(null);
  const failed = useCallback((e: unknown) => fail({ card, text: saidPlainly(e) }), [fail]);

  const [unread, setUnread] = useState(false);
  const look = useCallback(() => {
    setUnread(false);
    sealingShown()
      .then(setShown)
      .catch((e) => {
        setUnread(true);
        fail({
          card,
          text: saidPlainly(e),
          again: () => {
            clear?.(card);
            look();
          },
        });
      });
  }, [fail, clear]);
  // A round that ends, even one refused, may have moved what this card waits on.
  useEffect(look, [look, round, phrased, held]);
  useEffect(() => {
    if (!held) void lookAgain();
  }, [held]);
  const locked = shown?.state === "locked";
  useEffect(() => onLocked?.(locked), [locked, onLocked]);
  const carded = locked ? (status?.last?.code ?? null) : null;
  useEffect(() => {
    carding(carded);
    return () => carding(null);
  }, [carded]);
  const bringing = Boolean(shown?.reading);
  useEffect(() => {
    if (!locked && !bringing) return;
    const again = setInterval(look, bringing ? 5_000 : 15_000);
    return () => clearInterval(again);
  }, [locked, bringing, look]);
  useEffect(() => {
    if (!shown?.wiping || wiping) return;
    const again = setInterval(look, 5_000);
    return () => clearInterval(again);
  }, [shown?.wiping, wiping, look]);
  useEffect(() => {
    const off = onTold("sealing", (told) => {
      setShown((was) => (was ? { ...was, turning: told.payload } : was));
      if (!told.payload || told.payload.step === "done") {
        look();
        onChanged();
      }
    });
    return () => {
      void off.then((stop) => stop());
    };
  }, [look, onChanged]);

  const phraseFor = (made: Promise<string>) => {
    void made
      .then((said) =>
        identityShown().then((who) =>
          setPhrase({ words: said.split(" "), fingerprint: who.fingerprint ?? "" }),
        ),
      )
      .catch(failed);
  };

  const phrasedHere = () => {
    setPhrase(null);
    look();
    onPhrased?.();
  };

  const { keyLeft, askAgain } = useKeyLeft(shown);
  const lookWhole = () => {
    look();
    askAgain();
  };

  const begin = (turn: SealTurn) => {
    setAsking(null);
    run(
      card,
      () => {
        setStarting(true);
        return (turn === "rekey" ? rekeyBegin() : sealingBegin(turn === "on"))
          .then(() => sealingShown())
          .catch((e) => {
            lookWhole();
            throw e;
          })
          .finally(() => setStarting(false));
      },
      setShown,
    );
  };

  const keyed = () => {
    unstuck();
    look();
    onChanged();
    carry?.();
  };

  const { reconnect, form, waiting } = useReconnect({
    card,
    status,
    provider: status?.provider ?? shown?.cloud ?? "google",
    held,
    run,
    fail,
    carry: () => carry?.(),
    onSigned: () => {
      setLostSaid(false);
      void lookAgain();
    },
  });
  const signInAgain = () => {
    setLetting(null);
    setLostSaid(true);
    reconnect();
  };
  const gone = (lostSaid && status?.last?.code !== "ok") || accessGone(status, state?.clouds);
  const barred = !gone && notOffered(status, state?.clouds);

  if (!shown)
    return (
      <Card row="sealing" which={card}>
        {!unread && (
          <p role="status" className="text-[12.5px] text-faint motion-safe:animate-pulse">
            {t("checkingNow")}
          </p>
        )}
      </Card>
    );
  const provider = cloudNamed(shown.cloud);

  const sealedNow = shown.state === "sealed" && !starting;
  const rekeyElsewhere = status?.sealingElsewhere === "rekey";
  const wipingNow = wiping || Boolean(shown.wiping);
  return (
    <>
      {careful.shown}
      <Card row="sealing" which={card}>
        {asking === "sealing" && (
          <BeforeSealing
            shown={shown}
            provider={provider}
            onCreate={() => phraseFor(identityBegin())}
            onConfirm={() => phraseFor(identityPhrase())}
            onClose={() => setAsking(null)}
            onGo={() => begin("on")}
          />
        )}
        {asking === "rekeying" && (
          <BeforeRekeying
            shown={shown}
            provider={provider}
            onCreate={() => phraseFor(identityBegin())}
            onConfirm={() => phraseFor(identityPhrase())}
            onClose={() => setAsking(null)}
            onGo={() => begin("rekey")}
          />
        )}
        {phrase && (
          <Phrasing
            words={phrase.words}
            fingerprint={phrase.fingerprint}
            onClose={phrasedHere}
            onConfirmed={phrasedHere}
          />
        )}
        {letting === "me" && (
          <LetMeIn onClose={() => setLetting(null)} onIn={keyed} onReconnect={signInAgain} />
        )}
        {letting === "them" && <LetThemIn onClose={() => setLetting(null)} />}
        {letting === "phrase" && (
          <Entering onClose={() => setLetting(null)} onIn={keyed} onReconnect={signInAgain} />
        )}
        {locked && (
          <Locked
            gone={gone}
            barred={barred}
            turned={Boolean(shown.turned)}
            joined={shown.joined}
            held={held}
            onReconnect={reconnect}
            onPhrase={() => setLetting("phrase")}
            onAsk={() => setLetting("me")}
          >
            {form}
            {waiting}
          </Locked>
        )}
        {shown.state === "none" && (
          <Note kind="dep" act={onSync && <NoteButton label={t("goToSync")} onPress={onSync} />}>
            {t("sealNoCloud")}
          </Note>
        )}
        {starting && shown.state !== "turning" && (
          <p
            role="status"
            className="text-[12.5px] leading-relaxed text-soft motion-safe:animate-pulse"
          >
            {t("sealStarting")}
          </p>
        )}
        {shown.state === "plain" && !starting && (
          <>
            <p className="text-[12.5px] leading-relaxed text-soft">{fill("sealWhat", provider)}</p>
            <div className="mt-3 flex justify-end">
              <button
                type="button"
                className={strong}
                disabled={held}
                onClick={() => setAsking("sealing")}
              >
                {t("sealStart")}
              </button>
            </div>
          </>
        )}
        {shown.state === "turning" && shown.turning && (
          <SealProgress
            told={shown.turning}
            provider={provider}
            onAgain={() => sealingResume().catch(failed)}
            onCancel={() =>
              sure(t("sealCancelSure"))
                .then((yes) => (yes ? sealingCancel().then(look) : undefined))
                .catch(failed)
            }
          />
        )}
        {sealedNow && (
          <Sealed
            shown={shown}
            provider={provider}
            held={held}
            wiping={wipingNow}
            rekeyWiping={busy.has("rekeyWipe")}
            onLetIn={() => setLetting("them")}
            onRekey={() => setAsking("rekeying")}
            onSync={onSync}
          />
        )}
        <SealDamaged shown={shown} provider={provider} round={round} />
        {shown.state === "elsewhere" && (
          <>
            <p className="text-[12.5px] leading-relaxed text-soft">
              {t(rekeyElsewhere ? "rekeyElsewhere" : "sealElsewhere")}
            </p>
            {rekeyElsewhere && !shown.orphan && (
              <p className="mt-1 text-[12.5px] leading-relaxed text-soft">
                {t("rekeyElsewhereWhy")}
              </p>
            )}
            {shown.orphan && (
              <>
                <p className="mt-1 text-[12.5px] text-urgent">{t("sealOrphan")}</p>
                <div className="mt-3 flex justify-end">
                  <button
                    type="button"
                    className={risky}
                    disabled={held}
                    onClick={() =>
                      sure(t("sealCancelSure"))
                        .then((yes) => (yes ? sealingCancel().then(look) : undefined))
                        .catch(failed)
                    }
                  >
                    {t("sealOrphanCancel")}
                  </button>
                </div>
              </>
            )}
          </>
        )}
      </Card>
      {sealedNow && (
        <SealExits
          shown={shown}
          keyLeft={keyLeft}
          provider={provider}
          held={held}
          wiping={wipingNow}
          setWiping={setWiping}
          run={run}
          tell={tell}
          look={lookWhole}
          onUnseal={() => begin("off")}
          ask={careful.ask}
        />
      )}
    </>
  );
}

function Locked({
  gone,
  barred,
  turned,
  joined,
  held,
  onReconnect,
  onPhrase,
  onAsk,
  children,
}: Readonly<{
  gone: boolean;
  barred: boolean;
  turned: boolean;
  joined: boolean;
  held: boolean;
  onReconnect: () => void;
  onPhrase: () => void;
  onAsk: () => void;
  children: ReactNode;
}>) {
  if (barred)
    return (
      <p className="text-[12.5px] leading-relaxed text-soft">
        {plainly({ code: "cloudNotOffered" })}
      </p>
    );
  const lockedSaid = turned && joined ? "rekeyLocked" : "sealLocked";
  return (
    <>
      <p className="text-[13px] font-semibold">{t(gone ? "stateReconnect" : lockedSaid)}</p>
      {gone && (
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-soft">{t("stateReconnectWhy")}</p>
      )}
      <BackSteps
        gone={gone}
        locked
        joined={joined}
        held={held}
        onReconnect={onReconnect}
        onPhrase={onPhrase}
      />
      {children}
      {!gone && joined && (
        <p role="status" className="mt-2 text-[12.5px] text-faint motion-safe:animate-pulse">
          {t("sealAskingKey")}
        </p>
      )}
      {!gone && !joined && (
        <div className="mt-3 flex justify-end">
          <button type="button" className={mild} disabled={held} onClick={onAsk}>
            {t("admitAskButton")}
          </button>
        </div>
      )}
    </>
  );
}

function Sealed({
  shown,
  provider,
  held,
  wiping,
  rekeyWiping,
  onLetIn,
  onRekey,
  onSync,
}: Readonly<{
  shown: SealShown;
  provider: string;
  held: boolean;
  wiping: boolean;
  rekeyWiping: boolean;
  onLetIn: () => void;
  onRekey: () => void;
  onSync?: () => void;
}>) {
  const { reading, plainLeft } = shown;
  const rekeyOffered = Boolean(shown.rekey) && shown.held && shown.confirmed;
  const turned = Boolean(shown.turned);
  const wipingKey = rekeyWiping || (turned && !plainLeft);
  return (
    <>
      <p className="text-[13px] font-semibold">{t("sealSealed")}</p>
      {turned && (
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-soft">{t("rekeyTurned")}</p>
      )}
      {plainLeft && (
        <p className="mt-0.5 text-[12.5px] leading-relaxed text-soft">
          {fill("sealOldCopy", provider)}
        </p>
      )}
      {reading && (
        <p role="status" className="mt-2 text-[12.5px] text-soft motion-safe:animate-pulse">
          {fill("sealBringing", numbered(reading.done), numbered(reading.whole))}
        </p>
      )}
      {wiping && (
        <p role="status" className="mt-2 text-[12.5px] text-soft motion-safe:animate-pulse">
          {fill(wipingKey ? "rekeyWiping" : "sealWiping", provider)}
        </p>
      )}
      <div className="mt-3 flex flex-wrap justify-end gap-2">
        <button type="button" className={mild} disabled={held || wiping} onClick={onLetIn}>
          {t("admitLetInButton")}
        </button>
      </div>
      {rekeyOffered && !turned && (
        <Offered title={t("rekeyTitle")} why={fill("rekeyWhy", provider)}>
          <button type="button" className={mild} disabled={held || wiping} onClick={onRekey}>
            {t("rekeyStart")}
          </button>
        </Offered>
      )}
      {turned && (
        <Offered row="sealOff" title={t("sealOff")} why={t("rekeyOffWhy")}>
          <button type="button" className={mild} onClick={onSync}>
            {t("goToSync")}
          </button>
        </Offered>
      )}
    </>
  );
}

function Offered({
  row,
  title,
  why,
  children,
}: Readonly<{ row?: RowId; title: string; why: string; children: ReactNode }>) {
  return (
    <div
      {...(row && settingAt(row))}
      className="mt-3 flex items-center gap-4 border-t border-hair pt-3"
    >
      <span className="min-w-0 flex-1">
        <span className="block text-[13px] font-medium">{title}</span>
        <span className="mt-px block text-[12.5px] leading-snug text-faint">{why}</span>
      </span>
      <span className="shrink-0">{children}</span>
    </div>
  );
}
