import { type ReactNode, useEffect, useId, useRef, useState } from "react";
import { stamped } from "../format";
import { fill, t, type Word } from "../locales";
import type { ReviewLeaning } from "../plugins/next/types";
import { saidPlainly } from "../refusal";
import {
  type ReviewLeaves,
  type ReviewPick,
  type ReviewSaid,
  type ReviewShown,
  reviewShown,
} from "../reviewSettling";
import { useMinute } from "../today";
import { Trouble } from "./AskingParts";
import ComparedLines from "./ComparedLines";
import Modal, { UnderTitle } from "./Modal";
import PluginFrom from "./PluginFrom";
import { mild, strong } from "./Rows";
import { useSeenToEnd } from "./seenToEnd";
import { MILD } from "./Tidied";
import { plainToSee } from "./unseen";
import WholeScript from "./WholeScript";

interface Props {
  readonly shown: ReviewShown;
  /** What stands out to begin with. The person decides. */
  readonly leaning: ReviewLeaning | null;
  readonly ready: boolean;
  readonly busy: boolean;
  readonly trouble?: string | undefined;
  readonly onSaid: (shown: ReviewShown, said: ReviewSaid) => void;
  readonly onClose: () => void;
}

const TAKEN: Record<NonNullable<ReviewShown["taken"]>, Word> = {
  obeyed: "reviewObeyed",
  run: "reviewRuns",
};
const LEANS: Record<ReviewLeaning, ReviewPick> = { take: "theirs", leave: "mine", merge: "both" };

const PICKS: readonly { pick: ReviewPick; word: Word }[] = [
  { pick: "mine", word: "reviewMine" },
  { pick: "theirs", word: "reviewTheirs" },
  { pick: "both", word: "reviewBoth" },
];

type Looked = ReviewLeaves["looked"];

const calledIn = ({ title }: ReviewShown) => plainToSee(title) || t("untitledDoc");

const placed = (shown: ReviewShown): string => {
  if (!shown.new) return fill("reviewIn", calledIn(shown));
  return shown.folder
    ? fill("reviewInto", calledIn(shown), plainToSee(shown.folder))
    : fill("reviewLoose", calledIn(shown));
};

const LEADS: Partial<Record<ReviewShown["stands"], Word>> = {
  joins: "reviewJoins",
  torn: "reviewTorn",
  there: "reviewThere",
  lost: "reviewLost",
};

function Side({ head, said }: Readonly<{ head: string; said: string }>) {
  return (
    <div className="min-w-0">
      <p className="mb-0.5 text-[11.5px] text-faint">{head}</p>
      <pre className="max-h-40 overflow-auto rounded-md bg-hover px-2.5 py-1.5 font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere]">
        {said || "—"}
      </pre>
    </div>
  );
}

function Picking({
  torn,
  picks,
  busy,
  onPick,
}: Readonly<{
  torn: ReviewShown["torn"];
  picks: readonly (ReviewPick | undefined)[];
  busy: boolean;
  onPick: (at: number, pick: ReviewPick) => void;
}>) {
  return (
    <ul className="mt-3 flex flex-col gap-3">
      {torn.map((one, at) => (
        <li
          // biome-ignore lint/suspicious/noArrayIndexKey: the pieces of one text never move
          key={at}
          className="rounded-[10px] border border-hair px-3 py-2.5"
        >
          {one.was && <Side head={t("riftWas")} said={one.was} />}
          <div className="mt-2 grid gap-2 sm:grid-cols-2">
            <Side head={t("reviewMine")} said={one.mine} />
            <Side head={t("reviewTheirs")} said={one.theirs} />
          </div>
          <fieldset className="mt-2 flex flex-wrap gap-x-4 gap-y-1 text-[12.5px]">
            <legend className="sr-only">{t("reviewPartKeep")}</legend>
            {PICKS.map(({ pick, word }) => (
              <label key={pick} className="flex items-center gap-1.5">
                <input
                  type="radio"
                  name={`review-${at}`}
                  checked={picks[at] === pick}
                  disabled={busy}
                  onChange={() => onPick(at, pick)}
                />
                {t(word)}
              </label>
            ))}
          </fieldset>
        </li>
      ))}
    </ul>
  );
}

function Part({
  head,
  text,
  looked,
  why,
  onSeen,
}: Readonly<{ head: Word; text: string; looked: Looked; why: string; onSeen: () => void }>) {
  const end = useRef<HTMLParagraphElement>(null);
  const seen = useSeenToEnd(end, looked);
  // biome-ignore lint/correctness/useExhaustiveDependencies: told each time its end is reached
  useEffect(() => {
    if (seen) onSeen();
  }, [seen]);
  return (
    <>
      <p className="mt-3 text-[11.5px] text-soft">{t(head)}</p>
      <WholeScript text={text} end={end} why={why} label={head} last="reviewLongEnd" />
    </>
  );
}

/** What changes when it is too much to set side by side: each side whole, told once both were read. */
export function WholeWords({
  looked,
  long,
  why,
  heads,
  onSeen,
}: Readonly<{
  looked: Looked;
  long: NonNullable<Looked["long"]>;
  why: string;
  /** What each is called: what goes, and what comes. */
  heads: readonly [Word, Word];
  onSeen: (looked: Looked) => void;
}>) {
  const parts = (["goes", "comes"] as const).filter((one) => long[one] !== "");
  // What was read of other words says nothing of these.
  const [read, setRead] = useState<{ of: Looked; parts: readonly string[] }>({
    of: looked,
    parts: [],
  });
  const seen = read.of === looked && parts.every((one) => read.parts.includes(one));
  useEffect(() => {
    if (seen) onSeen(looked);
  }, [seen, looked, onSeen]);
  return (
    <>
      <p className="mt-3 text-soft">{t("reviewLong")}</p>
      {parts.map((one) => (
        <Part
          key={one}
          head={heads[one === "goes" ? 0 : 1]}
          text={long[one]}
          looked={looked}
          why={why}
          onSeen={() =>
            setRead((was) => ({
              of: looked,
              parts: was.of === looked ? [...was.parts, one] : [one],
            }))
          }
        />
      ))}
    </>
  );
}

/** What a plugin proposed, whole, and the only yes and no there are to it. */
export default function ReviewWindow({
  shown: first,
  leaning,
  ready,
  busy,
  trouble,
  onSaid,
  onClose,
}: Props) {
  const minute = useMinute();
  const why = useId();
  const veil = useId();
  const [shown, setShown] = useState(first);
  const [bared, setBared] = useState(false);
  const [picks, setPicks] = useState<readonly (ReviewPick | undefined)[]>(() =>
    first.torn.map(() => (leaning ? LEANS[leaning] : undefined)),
  );
  const [looking, setLooking] = useState(false);
  const [unread, setUnread] = useState<string>();
  const [read, setRead] = useState<Looked>();
  const { review } = first;
  const picked = picks.every((one) => one !== undefined) ? (picks as readonly ReviewPick[]) : null;
  const asks = `${bared} ${picked?.join() ?? ""}`;
  const told = useRef(first.torn.length > 0 && picked ? "" : asks);
  // biome-ignore lint/correctness/useExhaustiveDependencies: what is asked is all in `asks`
  useEffect(() => {
    if (told.current === asks) return;
    told.current = asks;
    let live = true;
    setLooking(true);
    setUnread(undefined);
    reviewShown(review, picked ?? [], bared)
      .then((now) => live && setShown(now))
      .catch((problem) => live && setUnread(saidPlainly(problem)))
      .finally(() => live && setLooking(false));
    return () => {
      live = false;
    };
  }, [asks, review]);
  const { leaves, shut, stands } = shown;
  const over = stands === "there" || stands === "lost";
  const long = leaves?.looked.long;
  const may = !over && !shut && !unread;
  const left = picks.filter((one) => one === undefined).length;
  // Words under a veil, or not read to the end, could be anything.
  const waits = !ready || looking || !leaves || shown.veiled || (!!long && read !== leaves?.looked);
  const leads = LEADS[stands];
  const by = plainToSee(shown.by);
  const foot: ReactNode = (
    <>
      {(trouble || unread) && (
        <div className="-mt-3 mb-3">
          <Trouble said={trouble ?? unread} />
        </div>
      )}
      <div className="flex flex-wrap items-center justify-end gap-2">
        {may && left > 0 && (
          <span className="mr-auto text-[11.5px] text-faint">
            {fill("reviewLeft", String(left))}
          </span>
        )}
        {may && long && (
          <span id={why} role="status" className="mr-auto text-[11.5px] text-faint">
            {t(read === leaves?.looked ? "reviewLongSeen" : "reviewLongUnseen")}
          </span>
        )}
        <button
          type="button"
          className={leaning === "leave" || !may ? strong : mild}
          disabled={!ready}
          onClick={() => onSaid(shown, "leave")}
        >
          {t(over ? "reviewClear" : "agentDiscardChange")}
        </button>
        {may && (
          <button
            type="button"
            className={leaning === "leave" ? mild : strong}
            disabled={waits}
            aria-describedby={shown.veiled ? veil : long ? why : undefined}
            onClick={() => leaves && onSaid(shown, { take: leaves, picks: picked ?? [] })}
          >
            {t(shown.new ? "reviewMake" : "reviewTake")}
          </button>
        )}
      </div>
    </>
  );
  // Whoever opened it may not be who proposed it.
  return (
    <UnderTitle value={shown.from && <PluginFrom from={shown.from} />}>
      <Modal
        title={fill(shown.new ? "reviewNewTitle" : "reviewChangeTitle", by)}
        wide={over ? true : "page"}
        uncalled
        closable
        onClose={() => !busy && onClose()}
        foot={foot}
      >
        <div className="text-[12.5px] text-ink">
          <p>
            {placed(shown)}
            <span className="text-faint"> · {stamped(shown.at, minute)}</span>
          </p>
          {shown.why && (
            <p className="mt-1 text-soft">{fill("reviewReason", by, plainToSee(shown.why))}</p>
          )}
          {shown.taken && !over && <p className="mt-2 text-hue-amber">{t(TAKEN[shown.taken])}</p>}
          {shut && !over && <p className="mt-2 text-hue-amber">{saidPlainly(shut)}</p>}
          {leads && <p className="mt-2 text-soft">{t(leads)}</p>}
          {stands === "torn" && (
            <Picking
              torn={shown.torn}
              picks={picks}
              busy={busy}
              onPick={(at, pick) => setPicks((was) => was.map((one, n) => (n === at ? pick : one)))}
            />
          )}
          {leaves?.uneven && <p className="mt-2 text-hue-amber">{t("reviewUneven")}</p>}
          {leaves && long && (
            <WholeWords
              looked={leaves.looked}
              long={long}
              why={why}
              heads={["reviewGoes", "reviewComes"]}
              onSeen={setRead}
            />
          )}
          {leaves?.looked.onlyEndings && (
            <p className="mt-3 text-soft">{t("pluginWriteEndings")}</p>
          )}
          {leaves && !long && !leaves.looked.onlyEndings && (
            <ComparedLines
              lines={leaves.looked.lines}
              {...(!shown.new && { gone: t("pluginWriteNow") })}
              came={t("pluginWriteAfter")}
              tall
              jumps
            />
          )}
          {leaves?.looked.endings && (
            <p className="mt-2 text-[11.5px] text-faint">{t("reviewEndingsToo")}</p>
          )}
          {shown.veiled && (
            <p id={veil} className="mt-2 flex flex-wrap items-center gap-2 text-[11.5px] text-soft">
              {t(may ? "agentChangeVeiled" : "linesVeiled")}
              <button type="button" className={MILD} disabled={busy} onClick={() => setBared(true)}>
                {t("linesUnveil")}
              </button>
            </p>
          )}
          {!over && (
            <p className="mt-2 text-[11.5px] text-faint">
              {t(may && !shown.new ? "reviewHereKept" : "reviewHere")}
            </p>
          )}
        </div>
      </Modal>
    </UnderTitle>
  );
}
