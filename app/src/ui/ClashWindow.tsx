import type { ClashShown, ClashSide } from "../api/clashes";
import { fill, t, type Word } from "../locales";
import type { ReviewLeaning } from "../plugins/kept/types";
import { Trouble } from "./AskingParts";
import Modal from "./Modal";
import { mild, strong } from "./Rows";
import { plainToSee } from "./unseen";
import WholeSeen, { SeenSoFar, useWhole } from "./WholeSeen";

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
  const { leaning, ready, busy, trouble, onKeep, onClose } = props;
  const whole = useWhole(props.shown);
  const { shown, unread, waits } = whole;
  const shut = SIDES.filter(({ keep }) => !keptOf(shown, keep).may);
  const foot = (
    <>
      {(trouble || unread) && (
        <div className="-mt-3 mb-3">
          <Trouble said={trouble ?? unread} />
        </div>
      )}
      <div className="flex flex-wrap items-center justify-end gap-2">
        <SeenSoFar whole={whole} seen="clashLongSeen" unseen="clashLongUnseen" />
        <button type="button" className={mild} disabled={busy} onClick={onClose}>
          {t("agentHookNotNow")}
        </button>
        {SIDES.filter(({ keep }) => keptOf(shown, keep).may).map(({ keep, word, leans }) => (
          <button
            key={keep}
            type="button"
            className={leaning === leans ? strong : mild}
            disabled={!ready || waits}
            aria-describedby={whole.tells}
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
        <WholeSeen
          whole={whole}
          heads={["clashDoc", "clashOutside"]}
          veiled="clashVeiled"
          busy={busy}
        />
        <p className="mt-2 text-[11.5px] text-faint">{fill("clashKept", plainToSee(shown.by))}</p>
      </div>
    </Modal>
  );
}
