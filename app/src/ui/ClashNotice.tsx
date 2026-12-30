import { type CSSProperties, useEffect, useState } from "react";
import { createPortal } from "react-dom";
import {
  type ClashShown,
  type ClashTold,
  clashesTold,
  clashSettle,
  clashShown,
} from "../api/clashes";
import { onTold } from "../api/events";
import { fill, perCount, t } from "../locales";
import { DOORS } from "../plugins/served";
import { saidPlainly } from "../refusal";
import ClashWindow from "./ClashWindow";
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

function Opened({
  shown,
  onDone,
  onClose,
}: Readonly<{ shown: ClashShown; onDone: () => void; onClose: () => void }>) {
  const settled = useSettled();
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  return createPortal(
    <ClashWindow
      shown={shown}
      leaning={null}
      ready={settled && !busy}
      busy={busy}
      trouble={trouble}
      onClose={onClose}
      onKeep={(seen, keep) => {
        setBusy(true);
        setTrouble(undefined);
        clashSettle(seen, keep)
          .then(onDone)
          .catch((problem) => setTrouble(saidPlainly(problem)))
          .finally(() => setBusy(false));
      }}
    />,
    document.body,
  );
}

/** A file kept the same as this document says something else, and the person chooses. */
export default function ClashNotice({ doc, style, onSettle, onError }: Props) {
  const { told, again } = useTold(doc);
  const [open, setOpen] = useState<ClashShown | null>(null);
  const [first] = told;
  if (!first && !open) return null;
  const see = (one: ClashTold) =>
    onSettle()
      .then(() => clashShown(one.review))
      .then(setOpen)
      .catch((problem) => {
        onError(saidPlainly(problem));
        again();
      });
  return (
    <>
      {first && (
        <div role="status" onMouseDown={keepsWords} style={style} className={BAR}>
          <WaitingRow
            said={
              told.length > 1
                ? perCount("clashesTold", told.length)
                : fill("clashTold", plainToSee(first.file))
            }
            short
            see={t("clashSee")}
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
