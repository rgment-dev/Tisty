import { useId, useState } from "react";
import { type ClashShown, type ClashSide, clashShown } from "../api/clashes";
import { fill, t, type Word } from "../locales";
import type { ReviewLeaning } from "../plugins/next/types";
import { saidPlainly } from "../refusal";
import { Trouble } from "./AskingParts";
import ComparedLines from "./ComparedLines";
import Modal from "./Modal";
import { WholeWords } from "./ReviewWindow";
import { mild, strong } from "./Rows";
import { MILD } from "./Tidied";
import { plainToSee } from "./unseen";

interface Props {
  readonly shown: ClashShown;
  /** What stands out to begin with. The person decides. */
  readonly leaning: ReviewLeaning | null;
  readonly ready: boolean;
  readonly busy: boolean;
  readonly trouble?: string | undefined;
  readonly onKeep: (shown: ClashShown, keep: ClashSide) => void;
  readonly onClose: () => void;
}

const WHY: Record<ClashShown["why"], Word> = {
  both: "clashBoth",
  stranger: "clashStranger",
  older: "clashOlder",
  emptied: "clashEmptied",
};

const SIDES: readonly { keep: ClashSide; word: Word; shut: Word; leans: ReviewLeaning }[] = [
  { keep: "doc", word: "clashKeepDoc", shut: "clashOnlyIn", leans: "leave" },
  { keep: "file", word: "clashKeepFile", shut: "clashOnlyOut", leans: "take" },
];

const keptOf = (shown: ClashShown, keep: ClashSide) => (keep === "doc" ? shown.doc : shown.outside);

/** Both versions, whole, and which of them stays. */
export default function ClashWindow(props: Props) {
  const { shown: first, leaning, ready, busy, trouble, onKeep, onClose } = props;
  const veil = useId();
  const why = useId();
  const [shown, setShown] = useState(first);
  const [looking, setLooking] = useState(false);
  const [unread, setUnread] = useState<string>();
  const [read, setRead] = useState<ClashShown["looked"]>();
  const { looked, veiled } = shown;
  const bare = () => {
    setLooking(true);
    setUnread(undefined);
    clashShown(shown.review, true)
      .then(setShown)
      .catch((problem) => setUnread(saidPlainly(problem)))
      .finally(() => setLooking(false));
  };
  // Words under a veil, or not read to the end, could be anything.
  const unseen = looked.long !== null && read !== looked;
  const waits = !ready || looking || veiled || unseen;
  const shut = SIDES.filter(({ keep }) => !keptOf(shown, keep).may);
  const foot = (
    <>
      {(trouble || unread) && (
        <div className="-mt-3 mb-3">
          <Trouble said={trouble ?? unread} />
        </div>
      )}
      <div className="flex flex-wrap items-center justify-end gap-2">
        {looked.long && (
          <span id={why} role="status" className="mr-auto text-[11.5px] text-faint">
            {t(unseen ? "clashLongUnseen" : "clashLongSeen")}
          </span>
        )}
        <button type="button" className={mild} disabled={busy} onClick={onClose}>
          {t("agentHookNotNow")}
        </button>
        {SIDES.filter(({ keep }) => keptOf(shown, keep).may).map(({ keep, word, leans }) => (
          <button
            key={keep}
            type="button"
            className={leaning === leans ? strong : mild}
            disabled={waits}
            aria-describedby={veiled ? veil : looked.long ? why : undefined}
            onClick={() => onKeep(shown, keep)}
          >
            {t(word)}
          </button>
        ))}
      </div>
    </>
  );
  return (
    <Modal
      title={t("clashTitle")}
      wide="page"
      uncalled
      closable
      onClose={() => !busy && onClose()}
      foot={foot}
    >
      <div className="text-[12.5px] text-ink">
        <p>{fill("clashIn", plainToSee(shown.title) || t("untitledDoc"))}</p>
        <p className="text-soft">
          {fill("clashFile", plainToSee(shown.file), plainToSee(shown.place))}
        </p>
        <p className="mt-2 text-soft">{t(WHY[shown.why])}</p>
        {shut.map(({ keep, shut: word }) => (
          <p key={keep} className="mt-2 text-hue-amber">
            {keptOf(shown, keep).why ?? t(word)}
          </p>
        ))}
        {shown.warns.map((said) => (
          <p key={said} className="mt-2 text-hue-amber">
            {said}
          </p>
        ))}
        {looked.long && (
          <WholeWords
            looked={looked}
            long={looked.long}
            why={why}
            heads={["clashDoc", "clashOutside"]}
            onSeen={setRead}
          />
        )}
        {looked.onlyEndings && <p className="mt-3 text-soft">{t("pluginWriteEndings")}</p>}
        {!looked.long && !looked.onlyEndings && (
          <ComparedLines
            lines={looked.lines}
            gone={t("clashDoc")}
            came={t("clashOutside")}
            tall
            jumps
          />
        )}
        {looked.endings && <p className="mt-2 text-[11.5px] text-faint">{t("reviewEndingsToo")}</p>}
        {veiled && (
          <p id={veil} className="mt-2 flex flex-wrap items-center gap-2 text-[11.5px] text-soft">
            {t("clashVeiled")}
            <button type="button" className={MILD} disabled={busy || looking} onClick={bare}>
              {t("linesUnveil")}
            </button>
          </p>
        )}
        <p className="mt-2 text-[11.5px] text-faint">{fill("clashKept", plainToSee(shown.by))}</p>
      </div>
    </Modal>
  );
}
