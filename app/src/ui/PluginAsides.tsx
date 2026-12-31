import { useCallback, useEffect, useRef, useState } from "react";
import {
  type AsideKept,
  type AsideLooked,
  pluginAsideBack,
  pluginAsideLook,
  pluginAsides,
} from "../api/pluginAside";
import { fill, t } from "../locales";
import { changedSaid } from "../plugins/calls/files/filesSaid";
import { troubleOf } from "../plugins/kept/keeping";
import { Changes, Trouble } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { Group, mild, strong } from "./Rows";
import { plainToSee } from "./unseen";

interface Props {
  /** One plugin, or nothing for those whose plugin is not here any more. */
  readonly id: string | null;
  /** Whatever moves when the list may have changed. */
  readonly from?: unknown;
}

interface Asked {
  readonly one: AsideKept;
  readonly looked: AsideLooked;
}

const LONGEST = 160;

const brief = (said: string) => {
  const plain = plainToSee(said.replace(/\s+/g, " "));
  return plain.length > LONGEST ? `${plain.slice(0, LONGEST)}…` : plain;
};

function GivingBack({ asked, onDone }: { readonly asked: Asked; readonly onDone: () => void }) {
  const { one, looked } = asked;
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const cancel = useRef<HTMLButtonElement>(null);
  const give = () => {
    setBusy(true);
    setTrouble(undefined);
    pluginAsideBack(one.aside, looked.print)
      .then(onDone)
      .catch((problem) => {
        setTrouble(troubleOf(problem));
        setBusy(false);
      });
  };
  return (
    <Modal title={t("asidesBackTitle")} wide="page" first={cancel} onClose={onDone}>
      <p className="text-[12.5px] text-ink">
        <PathSaid at={one.at} />
      </p>
      {looked.does === "givesElsewhere" && (
        <p className="mt-1 text-[12.5px] text-soft">{t("pluginWriteGivesElsewhere")}</p>
      )}
      <Changes asked={looked} tall />
      <Trouble said={trouble} />
      <div className="mt-5 flex justify-end gap-2">
        <button ref={cancel} type="button" className={mild} disabled={busy} onClick={onDone}>
          {t("cancel")}
        </button>
        <button type="button" className={strong} disabled={busy || !!trouble} onClick={give}>
          {t("pluginWriteYesGives")}
        </button>
      </div>
    </Modal>
  );
}

/** What was taken out of the files of the person and is kept here, each with its way back. */
export default function PluginAsides({ id, from }: Props) {
  const [all, setAll] = useState<readonly AsideKept[] | null>([]);
  const [asked, setAsked] = useState<Asked | null>(null);
  const [working, setWorking] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const turn = useRef(0);
  const look = useCallback(() => {
    turn.current += 1;
    const mine = turn.current;
    pluginAsides(id)
      .then((said) => mine === turn.current && setAll(said ?? []))
      .catch(() => mine === turn.current && setAll(null));
  }, [id]);
  // biome-ignore lint/correctness/useExhaustiveDependencies: what moved outside is looked at again
  useEffect(() => {
    look();
    return () => {
      turn.current += 1;
    };
  }, [look, from]);

  const open = (one: AsideKept) => {
    setWorking(true);
    setTrouble(undefined);
    pluginAsideLook(one.aside)
      .then((looked) => (looked ? setAsked({ one, looked }) : look()))
      .catch((problem) => setTrouble(troubleOf(problem)))
      .finally(() => setWorking(false));
  };

  if (all === null)
    return (
      <p role="alert" className="mt-3 text-[11.5px] text-urgent">
        {t("asidesTrouble")}
      </p>
    );
  if (all.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t(id === null ? "asidesGone" : "asides")} />
      <p className="text-[11.5px] leading-relaxed text-faint">{t("asidesWhy")}</p>
      <ul data-asides>
        {all.map((one) => (
          <li
            key={one.aside}
            className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
          >
            <span className="min-w-0 flex-1">
              <PathSaid at={one.at} />
              {one.says && (
                <span className="block font-mono text-soft [overflow-wrap:anywhere]">
                  {brief(one.says)}
                </span>
              )}
              <span className="block text-faint">
                {fill("asidesWhen", changedSaid(one.asideAt))}
              </span>
            </span>
            <button
              type="button"
              aria-label={`${t("pluginWriteYesGives")}: ${one.at}`}
              onClick={() => open(one)}
              disabled={working}
              className={mild}
            >
              {t("pluginWriteYesGives")}
            </button>
          </li>
        ))}
      </ul>
      <Trouble said={trouble} />
      {asked && (
        <GivingBack
          asked={asked}
          onDone={() => {
            setAsked(null);
            look();
          }}
        />
      )}
    </>
  );
}
