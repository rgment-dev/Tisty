import { type CSSProperties, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import { type ClashTold, clashesTold, type WaitingShown, waitingShown } from "../api/clashes";
import { onTold } from "../api/events";
import { fill, perCount, t, type Word } from "../locales";
import { DOORS } from "../plugins/kept/api";
import { saidPlainly } from "../refusal";
import MirrorDecision from "./MirrorDecision";
import { BAR } from "./SaveBars";
import { useSettled } from "./settled";
import { plainToSee } from "./unseen";
import WaitingRow from "./WaitingRow";
import { keepsWords } from "./wordsBack";

interface Props {
  readonly doc: string;
  readonly style?: CSSProperties;
  /** Keeps the words not saved yet, before the file is read against them. */
  readonly onSettle: () => Promise<void>;
  readonly onError: (said: string) => void;
}

const answers = () => "mirror.set" in DOORS;

function useTold(doc: string) {
  const [told, setTold] = useState<readonly ClashTold[]>([]);
  const [turn, setTurn] = useState(0);
  useEffect(() => {
    if (!answers()) return;
    let live = true;
    const look = () =>
      void clashesTold(doc)
        .then((all) => live && setTold(Array.isArray(all) ? all : []))
        .catch(() => live && setTold([]));
    look();
    const heard = onTold("pluginMirrors", look);
    return () => {
      live = false;
      heard.then((off) => off()).catch(() => {});
    };
  }, [doc, turn]);
  return { told, again: () => setTurn((was) => was + 1) };
}

export function Opened({
  shown,
  onDone,
  onClose,
}: Readonly<{ shown: WaitingShown; onDone: () => void; onClose: () => void }>) {
  const ready = useSettled();
  return createPortal(
    <MirrorDecision shown={shown} leaning={null} ready={ready} onDone={onDone} onClose={onClose} />,
    document.body,
  );
}

const TOLD: Record<Exclude<ClashTold["asks"], "covered">, Word> = {
  choose: "clashTold",
  out: "yesTold",
  again: "yesToldAgain",
  in: "yesToldIn",
  keys: "yesToldKeys",
  keysIn: "yesToldKeysIn",
};

/** What came in covered is told once nothing waits, one file after another. */
const toTell = (told: readonly ClashTold[]): readonly ClashTold[] => {
  const waits = told.filter((one) => one.asks !== "covered");
  return waits.length > 0 ? waits : told.slice(0, 1);
};

const saidOf = (told: readonly ClashTold[], first: ClashTold): string => {
  const name = plainToSee(first.file);
  if (first.asks === "covered") return perCount("keysCovered", first.covered, { name });
  if (told.length === 1) return fill(TOLD[first.asks], name);
  const torn = told.every((one) => one.asks === "choose");
  return perCount(torn ? "clashesTold" : "yesesTold", told.length);
};

/** What the mirrors of this document wait for: which of two stays, or a yes. */
export default function ClashNotice({ doc, style, onSettle, onError }: Props) {
  const { told: all, again } = useTold(doc);
  const told = toTell(all);
  const [open, setOpen] = useState<WaitingShown | null>(null);
  const [first] = told;
  if (!first && !open) return null;
  const see = (one: ClashTold) =>
    onSettle()
      .then(() => waitingShown(one.review))
      .then((shown) => (typeof shown === "boolean" ? again() : setOpen(shown)))
      .catch((problem) => {
        onError(saidPlainly(problem));
        again();
      });
  return (
    <>
      {first && (
        <div role="status" onMouseDown={keepsWords} style={style} className={BAR}>
          <WaitingRow
            said={saidOf(told, first)}
            short
            see={t(first.asks === "choose" ? "clashSee" : "pluginWroteSee")}
            onSee={() => see(first)}
          />
        </div>
      )}
      {open && (
        <Opened
          key={open.review}
          shown={open}
          onDone={() => {
            setOpen(null);
            again();
          }}
          onClose={() => setOpen(null)}
        />
      )}
    </>
  );
}
