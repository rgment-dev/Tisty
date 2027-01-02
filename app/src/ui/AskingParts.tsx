import { type ReactNode, useEffect, useRef, useState } from "react";
import { NotRegistered } from "../changeSettling";
import { fill, t } from "../locales";
import { LeftOut, type Question, type WriteAsked } from "../plugins/asking/asking";
import { troubleOf } from "../plugins/kept/keeping";
import { saidPlainly } from "../refusal";
import ComparedLines from "./ComparedLines";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { mild, strong } from "./Rows";
import { useSeenToEnd } from "./seenToEnd";
import { useSettled } from "./settled";
import WholeScript from "./WholeScript";

export interface Asking<T> {
  readonly asked: T;
  readonly question: Question;
}

// Questions about one change: once it can no longer be done, there is nothing left to say yes to.
const ONE_CHANGE: readonly Question["asked"]["kind"][] = [
  "write",
  "agents",
  "change",
  "mirrors",
  "call",
  "undone",
];

/** Why what the person said of a change was not done, or the part of it that was not. */
export const changeTrouble = (problem: unknown): string =>
  problem instanceof NotRegistered
    ? fill("agentApprovedUnregistered", saidPlainly(problem.why))
    : saidPlainly(problem);

const codeOf = (problem: unknown) => (problem as { code?: unknown } | undefined)?.code;

// A yes to these may be tried again, unless the plugin is no longer what it was.
const MAY_TRY_AGAIN: readonly Question["asked"]["kind"][] = [
  "scripts",
  "places",
  "site",
  "account",
];

const noLonger = (kind: Question["asked"]["kind"], problem: unknown) =>
  MAY_TRY_AGAIN.includes(kind)
    ? codeOf(problem) === "stopped"
    : ONE_CHANGE.includes(kind) && codeOf(problem) !== "notWritten";

// The person's answer to any question: none counts before they could see it, and a yes that fails says why. `shown` is
// what it is about, when that may change with the question still up.
export function useAnswer(question: Question, shown?: unknown) {
  const settled = useSettled(shown);
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const [left, setLeft] = useState<readonly string[]>();
  const [spent, setSpent] = useState(false);
  const yes = (marked: readonly string[]) => {
    setBusy(true);
    setTrouble(undefined);
    question
      .yes(marked)
      .catch((problem) => {
        if (problem instanceof LeftOut) return setLeft(problem.tickets);
        setTrouble(question.asked.kind === "change" ? changeTrouble(problem) : troubleOf(problem));
        setSpent(noLonger(question.asked.kind, problem));
      })
      .finally(() => setBusy(false));
  };
  const no = () => settled && question.no();
  return { ready: settled && !busy, busy, trouble, left, spent, no, yes };
}

export function Trouble({ said, foot }: { said?: string; foot?: boolean }) {
  return said ? (
    <p role="alert" className={`${foot ? "mb-3" : "mt-3"} text-[12.5px] text-urgent`}>
      {said}
    </p>
  ) : null;
}

interface Answering {
  readonly answer: ReturnType<typeof useAnswer>;
  /** Nothing when there is only to close it. */
  readonly yes?: string;
  readonly no?: string;
  /** At the foot of the dialog, always in sight, and not after what it says. */
  readonly foot?: boolean;
  // What keeps the yes waiting: the ids of what is still to be read whole, and whether it is.
  readonly reads?: string;
  readonly unread?: boolean;
  /** What was chosen along with the yes. */
  readonly marked?: readonly string[];
  readonly beside?: ReactNode;
}

export function Answers({
  answer,
  yes,
  no: refusal,
  foot,
  reads,
  unread,
  marked = [],
  beside,
}: Answering) {
  const { ready, busy, spent, no, yes: said } = answer;
  const first = useRef<HTMLButtonElement>(null);
  useEffect(() => {
    if (spent && !busy) first.current?.focus({ preventScroll: true });
  }, [spent, busy]);
  return (
    <div className={`${foot ? "" : "mt-5 "}flex flex-wrap justify-end gap-2`}>
      {beside}
      <button
        ref={first}
        type="button"
        className={spent ? strong : mild}
        disabled={busy}
        onClick={no}
      >
        {spent ? t("close") : (refusal ?? t("pluginWriteNo"))}
      </button>
      {!spent && yes && (
        <button
          type="button"
          className={strong}
          disabled={!ready || unread}
          aria-describedby={reads}
          onClick={() => said(marked)}
        >
          {yes}
        </button>
      )}
    </div>
  );
}

export type Change = Omit<WriteAsked, "kind" | "plugin">;

export const movedIn = (asked: Change) => asked.lines.filter((line) => line.side !== "same").length;

/** Those that change a document of Tisty, whose history keeps what it said. */
export const IN_TISTY: ReadonlySet<Change["does"]> = new Set(["takes", "strikes", "returns"]);

// Questions about a file that already says what the document says: no line of it moves.
export const SAYS_SAME: Partial<
  Record<Change["does"], "pluginWriteAdopts" | "pluginWriteKeeps" | "pluginWriteTheirs">
> = { adopts: "pluginWriteAdopts", keeps: "pluginWriteKeeps", theirs: "pluginWriteTheirs" };

// `brief` leaves out what the row it sits in already says.
export function Changes({
  asked,
  tall,
  brief,
}: {
  asked: Change;
  tall?: boolean;
  brief?: boolean;
}) {
  const same = SAYS_SAME[asked.does];
  if (same) return <p className="mt-3 text-[12.5px] text-soft">{t(same)}</p>;
  if (asked.onlyEndings)
    return <p className="mt-3 text-[12.5px] text-soft">{t("pluginWriteEndings")}</p>;
  // No file changes, so there is no before and after, nor a copy kept first.
  const file = asked.does !== "forgets";
  return (
    <>
      {file && !brief && !asked.cut && (
        <p className="mt-3 text-[12.5px] text-soft">
          {fill("pluginWriteCount", String(movedIn(asked)))}
          {asked.endings && !IN_TISTY.has(asked.does) && ` ${t("pluginWriteEndingsToo")}`}
        </p>
      )}
      <ComparedLines
        lines={asked.lines}
        gone={file ? t("pluginWriteNow") : undefined}
        came={file ? t("pluginWriteAfter") : undefined}
        tall={tall}
        jumps
      />
      {brief && asked.endings && !IN_TISTY.has(asked.does) && (
        <p className="mt-2 text-[11.5px] text-faint">{t("pluginWriteEndingsToo")}</p>
      )}
      {asked.cut && <p className="mt-2 text-[11.5px] text-hue-amber">{t("pluginWriteCut")}</p>}
      {asked.veiled && <p className="mt-2 text-[11.5px] text-faint">{t("linesVeiled")}</p>}
      {file && !(brief && asked.does === "makes") && (
        <p className="mt-2 text-[11.5px] text-faint">
          {t(IN_TISTY.has(asked.does) ? "pluginWriteKeptDoc" : "pluginWriteKept")}
        </p>
      )}
    </>
  );
}

// All that comes in, for what is too long to compare: `onSeen` tells its last line was reached, and `why` names who says so.
export function WholeChange({
  asked,
  why,
  onSeen,
  flat,
}: {
  asked: Change;
  why: string;
  onSeen: (asked: Change) => void;
  flat?: boolean;
}) {
  const end = useRef<HTMLParagraphElement>(null);
  const seen = useSeenToEnd(end, asked);
  useEffect(() => {
    if (seen) onSeen(asked);
  }, [seen, asked, onSeen]);
  return (
    <>
      <p className="mt-3 text-[12.5px] text-soft">{t("pluginWriteWhole")}</p>
      <WholeScript
        flat={flat}
        text={asked.whole ?? ""}
        end={end}
        why={why}
        label="agentChoiceWhole"
        last="pluginWriteWholeEnd"
      />
      {asked.veiled && <p className="mt-2 text-[11.5px] text-faint">{t("linesVeiled")}</p>}
      <p id={why} role="status" className="mt-2 text-[11.5px] text-faint">
        {t(seen ? "pluginWriteWholeSeen" : "pluginWriteWholeUnseen")}
      </p>
      {asked.does !== "makes" && (
        <p className="mt-2 text-[11.5px] text-faint">
          {t(IN_TISTY.has(asked.does) ? "pluginWriteKeptDoc" : "pluginWriteKept")}
        </p>
      )}
    </>
  );
}

const LINES_AT_ONCE = 1_500;

// Which changes start open: as many as the window draws at once without a wait.
export function openAtOnce(changes: readonly Change[]): ReadonlySet<number> {
  let lines = 0;
  const open = new Set<number>();
  changes.forEach((one, n) => {
    if (lines + one.lines.length > LINES_AT_ONCE) return;
    lines += one.lines.length;
    open.add(n);
  });
  return open;
}

// Which folded changes the person has not opened yet: the yes waits until each was opened once.
export function useFolded<K>(folded: readonly K[]) {
  const [looked, setLooked] = useState<ReadonlySet<K>>(() => new Set());
  return {
    onLook: (one: K) => setLooked((all) => new Set([...all, one])),
    unlooked: folded.some((one) => !looked.has(one)),
  };
}

export function FoldedSaid({ why, unlooked }: { why: string; unlooked: boolean }) {
  return (
    <p id={why} role="status" className="mt-2 text-[11.5px] text-faint">
      {t(unlooked ? "pluginTogetherUnseen" : "pluginTogetherSeen")}
    </p>
  );
}

export function LeftUndone({
  places,
  why,
  onClose,
}: {
  places: readonly string[];
  why: string;
  onClose: () => void;
}) {
  const first = useRef<HTMLButtonElement>(null);
  return (
    <Modal title={t("pluginTogetherLeft")} wide first={first} onClose={onClose}>
      <p role="alert" className="text-[12.5px] text-soft">
        {why}
      </p>
      <ul className="mt-3 max-h-64 overflow-auto rounded-[10px] border border-hair px-3 py-1">
        {places.map((at) => (
          <li key={at} className="py-1 text-[12.5px] text-ink">
            <PathSaid at={at} />
          </li>
        ))}
      </ul>
      <div className="mt-5 flex justify-end">
        <button ref={first} type="button" className={strong} onClick={onClose}>
          {t("pluginTogetherClose")}
        </button>
      </div>
    </Modal>
  );
}
