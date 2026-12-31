import { useId, useState } from "react";
import { asksYes, clashShown, type WaitingShown } from "../api/clashes";
import { t, type Word } from "../locales";
import { saidPlainly } from "../refusal";
import ComparedLines from "./ComparedLines";
import { WholeWords } from "./ReviewWindow";
import { MILD } from "./Tidied";

type Looked = WaitingShown["looked"];

/** What waits in a mirror, and whether the person has all of it in front: until then no answer counts. */
export function useWhole<T extends WaitingShown>(first: T) {
  const veil = useId();
  const why = useId();
  const [shown, setShown] = useState(first);
  const [looking, setLooking] = useState(false);
  const [unread, setUnread] = useState<string>();
  const [read, setRead] = useState<Looked>();
  const { looked, veiled } = shown;
  const bare = () => {
    setLooking(true);
    setUnread(undefined);
    clashShown(shown.review, true)
      .then((one) => {
        // It waits for something else by now, which is another window.
        if (asksYes(one) !== asksYes(shown)) return setUnread(t("reviewChanged"));
        setShown(one as T);
      })
      .catch((problem) => setUnread(saidPlainly(problem)))
      .finally(() => setLooking(false));
  };
  // Words under a veil, or not read to the end, could be anything.
  const unseen = looked.long !== null && read !== looked;
  return {
    shown,
    looking,
    unread,
    unseen,
    bare,
    setRead,
    veil,
    why,
    waits: looking || veiled || unseen,
    tells: veiled ? veil : looked.long ? why : undefined,
  };
}

export function SeenSoFar({
  whole,
  seen,
  unseen,
}: Readonly<{ whole: ReturnType<typeof useWhole>; seen: Word; unseen: Word }>) {
  if (!whole.shown.looked.long) return null;
  return (
    <span id={whole.why} role="status" className="mr-auto text-[11.5px] text-faint">
      {t(whole.unseen ? unseen : seen)}
    </span>
  );
}

/** Both sides of it, compared or each whole. */
export default function WholeSeen({
  whole,
  heads,
  isNew,
  marks,
  veiled,
  busy,
}: Readonly<{
  whole: ReturnType<typeof useWhole>;
  /** What each side is called: what goes, and what comes. */
  heads: readonly [Word, Word];
  isNew?: boolean;
  marks?: readonly number[];
  /** What is said while something is covered. */
  veiled: Word;
  busy: boolean;
}>) {
  const { looked, veiled: covered } = whole.shown;
  return (
    <>
      {looked.long && (
        <WholeWords
          looked={looked}
          long={looked.long}
          why={whole.why}
          heads={heads}
          onSeen={whole.setRead}
        />
      )}
      {looked.onlyEndings && <p className="mt-3 text-soft">{t("pluginWriteEndings")}</p>}
      {!looked.long && looked.lines.length > 0 && (
        <ComparedLines
          lines={looked.lines}
          {...(!isNew && { gone: t(heads[0]) })}
          came={t(heads[1])}
          {...(marks && { marks })}
          tall
          jumps
        />
      )}
      {looked.endings && <p className="mt-2 text-[11.5px] text-faint">{t("reviewEndingsToo")}</p>}
      {covered && (
        <p
          id={whole.veil}
          className="mt-2 flex flex-wrap items-center gap-2 text-[11.5px] text-soft"
        >
          {t(veiled)}
          <button
            type="button"
            className={MILD}
            disabled={busy || whole.looking}
            onClick={whole.bare}
          >
            {t("linesUnveil")}
          </button>
        </p>
      )}
    </>
  );
}
