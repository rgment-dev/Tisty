import { useEffect, useId, useRef, useState } from "react";
import type { AgentLeaning } from "tisty-api";
import type { AgentChange, ChangeSaid } from "../changeSettling";
import { stamped } from "../format";
import { signalSaid, triggerSaid } from "../hookWords";
import { fill, t } from "../locales";
import { saidPlainly } from "../refusal";
import { useMinute } from "../today";
import { Trouble } from "./AskingParts";
import ComparedLines from "./ComparedLines";
import Modal from "./Modal";
import { HookFiles, HookIdles, hookWarnings } from "./PluginHookAsking";
import { mild, strong } from "./Rows";
import { useSeenToEnd } from "./seenToEnd";
import { MILD } from "./Tidied";
import { plainToSee } from "./unseen";

interface Props {
  readonly change: AgentChange;
  readonly leaning: AgentLeaning | null;
  /** Whether the person has had time to see it, and nothing is being done. */
  readonly ready: boolean;
  readonly busy: boolean;
  /** It can no longer be done: only closing is left. */
  readonly spent: boolean;
  readonly trouble?: string;
  readonly onSaid: (said: ChangeSaid) => void;
  readonly onClose: () => void;
}

const HAND_SAID = {
  here: "agentHandHere",
  elsewhere: "agentHandElsewhere",
  agent: "agentHandAgent",
  earlier: "agentHandEarlier",
  outside: "agentHandOutside",
} as const;

export const proposedBy = (via: string | null): string =>
  via ? fill("agentProposalBy", plainToSee(via)) : t("agentProposalSomeone");

const titleOf = ({ kind, via }: AgentChange): string => {
  if (kind === "unagreed") return t("agentUnagreedTitle");
  if (kind === "apart") return t("agentApartTitle");
  return proposedBy(via);
};

const leadOf = ({ kind, against, hand }: AgentChange): string => {
  if (kind === "apart") return t("agentHereApart");
  if (kind === "unagreed")
    return [hand && t(HAND_SAID[hand]), t("agentUnagreedLead")].filter(Boolean).join(" ");
  return t(against ? "agentProposalHookLead" : "agentProposalLead");
};

function warningsOf({ against, via, stale, unfit, locked, approved }: AgentChange): string[] {
  const watched = via
    ? fill("agentProposalHookWatch", plainToSee(via))
    : t("agentProposalHookWatchSomeone");
  return [
    against && watched,
    stale && !unfit && t("agentProposalStale"),
    unfit && t(unfit),
    approved === "never" && t("agentAgreeNever"),
    approved === "elsewhere" && t("agentAgreeElsewhere"),
    locked && t("agentLockedActs"),
  ].filter((said): said is string => typeof said === "string");
}

function Retimed({ retimed }: Readonly<{ retimed: readonly [string, string] }>) {
  const [was, now] = retimed;
  return (
    <div className="mt-2 rounded-md border border-hue-amber/40 bg-hue-amber/10 px-2.5 py-1.5">
      <p className="font-medium text-hue-amber">{t("agentProposalRetimed")}</p>
      <pre className="mt-0.5 font-mono text-[11.5px] whitespace-pre-wrap text-soft line-through">
        {was}
      </pre>
      <pre className="mt-0.5 font-mono text-[11.5px] whitespace-pre-wrap">{now}</pre>
    </div>
  );
}

function Registering({ change, now }: Readonly<{ change: AgentChange; now: Date }>) {
  const { registers, unregistered } = change;
  if (unregistered)
    return (
      <p className="mt-3 text-[12.5px] text-hue-amber">
        {fill("agentUnregisteredHere", saidPlainly(unregistered))}
      </p>
    );
  if (!registers) return null;
  return (
    <section className="mt-3 text-[12.5px]">
      <p className="font-medium text-ink">{t("agentRegistersToo")}</p>
      <p className="mt-1 text-soft">
        {triggerSaid({
          event: registers.event,
          tools: registers.tools,
          timeout: registers.seconds,
          agents: registers.agents,
        })}
      </p>
      {hookWarnings(registers, now).map((said) => (
        <p key={said} className="mt-1 text-hue-amber">
          {said}
        </p>
      ))}
      <HookFiles files={registers.files} />
      <HookIdles idle={registers.idle} />
    </section>
  );
}

/** What waits for the person in a document of the agents, whole, and the only yes and no there are to it. */
export default function ChangeWindow(props: Props) {
  const { change, leaning, ready, busy, spent, trouble, onSaid, onClose } = props;
  const minute = useMinute();
  const end = useRef<HTMLSpanElement>(null);
  const why = useId();
  const veil = useId();
  const [bared, setBared] = useState(false);
  const lines = (bared && change.bare) || change.lines;
  const seen = useSeenToEnd(end, lines);
  const words = useRef<HTMLDivElement>(null);
  const close = useRef<HTMLButtonElement>(null);
  // A button that goes away or turns off drops the focus, and Escape with it.
  useEffect(() => {
    if (busy) return;
    if (spent) close.current?.focus({ preventScroll: true });
    else if (document.activeElement === document.body)
      words.current?.focus({ preventScroll: true });
  }, [spent, busy, bared]);
  const proposal = change.kind === "proposal";
  // Words under a veil could be anything, so they are seen before they are approved.
  const covered = change.bare !== null && !bared;
  const approves = !change.locked && !change.unfit && !spent;
  // What will run here is read to its last line first; approving alone runs nothing.
  const registers = approves && change.registers !== null && !change.more;
  const discards = leaning === "discard";
  const approve = {
    proposal: registers ? "agentApproveOnly" : "agentApproveChange",
    unagreed: "agentAgree",
    apart: "agentSettle",
  } as const;
  const warnings = warningsOf(change);
  const foot = (
    <>
      {trouble && (
        <div className="-mt-3 mb-3">
          <Trouble said={trouble} />
        </div>
      )}
      {registers && (
        <p id={why} role="status" className="mb-2 text-[11.5px] text-faint">
          {t(seen ? "agentRegisterSeen" : "agentRegisterUnseen")}
        </p>
      )}
      <div className="flex flex-wrap justify-end gap-2">
        {(spent || !proposal) && (
          <button
            ref={close}
            type="button"
            className={spent ? strong : mild}
            disabled={busy}
            onClick={onClose}
          >
            {t(spent ? "close" : "agentHookNotNow")}
          </button>
        )}
        {proposal && !spent && (
          <button
            type="button"
            className={discards || !approves ? strong : mild}
            disabled={!ready}
            onClick={() => onSaid("discard")}
          >
            {t("agentDiscardChange")}
          </button>
        )}
        {registers && (
          <button
            type="button"
            className={mild}
            disabled={!ready || !seen || covered}
            aria-describedby={why}
            onClick={() => onSaid("register")}
          >
            {t(change.registers?.paused ? "agentApproveResume" : "agentApproveRegister")}
          </button>
        )}
        {approves && (
          <button
            type="button"
            className={discards && proposal ? mild : strong}
            disabled={!ready || covered}
            aria-describedby={covered ? veil : undefined}
            onClick={() => onSaid("approve")}
          >
            {t(approve[change.kind])}
          </button>
        )}
      </div>
    </>
  );
  return (
    <Modal
      title={titleOf(change)}
      wide={change.kind === "apart" ? true : "page"}
      uncalled
      closable={!spent}
      onClose={onClose}
      foot={foot}
    >
      <div ref={words} tabIndex={-1} className="text-[12.5px] text-ink outline-none">
        <p>
          {plainToSee(change.title) || t("untitledDoc")}
          {change.at && <span className="text-faint"> · {stamped(change.at, minute)}</span>}
        </p>
        {warnings.map((said) => (
          <p key={said} className="mt-2 text-hue-amber">
            {said}
          </p>
        ))}
        <p className="mt-2 text-soft">{leadOf(change)}</p>
        {change.retimed && <Retimed retimed={change.retimed} />}
        {change.signals.length > 0 && (
          <div className="mt-2">
            <p className="text-soft">{t("agentProposalSignals")}</p>
            {change.signals.map((one) => (
              <p key={one.kind} className={one.level === "medium" ? undefined : "text-hue-amber"}>
                {signalSaid(one)}
              </p>
            ))}
          </div>
        )}
        {change.kind !== "apart" && (
          <ComparedLines
            lines={lines}
            gone={t(
              change.against === "registered" ? "agentProposalRegistered" : "agentProposalApproved",
            )}
            came={t(proposal ? "agentProposalProposed" : "agentAgreeNow")}
            tall={registers ? "whole" : true}
            jumps={!registers}
            end={registers ? end : undefined}
          />
        )}
        {covered && (
          <p id={veil} className="mt-2 flex flex-wrap items-center gap-2 text-[11.5px] text-soft">
            {t(approves ? "agentChangeVeiled" : "linesVeiled")}
            <button type="button" className={MILD} disabled={busy} onClick={() => setBared(true)}>
              {t("linesUnveil")}
            </button>
          </p>
        )}
        {change.more && <p className="mt-2 text-hue-amber">{t("agentChangeCut")}</p>}
        {approves && <Registering change={change} now={minute} />}
      </div>
    </Modal>
  );
}
