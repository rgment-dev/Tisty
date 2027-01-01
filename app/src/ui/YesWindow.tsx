import { useId } from "react";
import type { LeftOut, YesRun, YesShown } from "../api/clashes";
import { fill, t, type Word } from "../locales";
import { Trouble } from "./AskingParts";
import Modal from "./Modal";
import { mild, strong } from "./Rows";
import ScriptsNamed from "./ScriptsNamed";
import { plainToSee } from "./unseen";
import WholeSeen, { SeenSoFar, useWhole } from "./WholeSeen";

interface Props {
  readonly shown: YesShown;
  readonly ready: boolean;
  readonly busy: boolean;
  readonly trouble?: string | undefined;
  readonly onYes: (shown: YesShown) => void;
  readonly onLeave: (file: LeftOut) => void;
  readonly onClose: () => void;
}

const WHY: Record<YesShown["whys"][number], Word> = {
  others: "yesWhyOthers",
  elsewhere: "yesWhyElsewhere",
  first: "yesWhyFirst",
  runs: "yesRuns",
  file: "yesWhyFile",
  alike: "yesWhyAlike",
  asks: "yesWhyAsks",
};

const asksWord = ({ asks, becomes }: YesShown): Word => {
  if (asks === "out") return "yesWhyAsks";
  return becomes ? "yesWhyAsksNew" : "yesWhyAsksIn";
};

const landing = (folder: string | null): string =>
  folder === null ? t("yesNewLoose") : fill("yesNewIn", plainToSee(folder));

const RUNS: Record<YesRun["kind"], Word> = {
  header: "yesRunHeader",
  block: "yesRunBlock",
  line: "yesRunLine",
};

function Runs({ runs }: Readonly<{ runs: readonly YesRun[] }>) {
  return (
    <section className="mt-2 rounded-[10px] border border-hue-amber/40 bg-hue-amber/10 px-3 py-2">
      <p className="font-medium text-hue-amber">{t("yesRuns")}</p>
      {runs.map((run) => (
        <div key={run.at} className="mt-2">
          <p className="text-[11.5px] text-soft">{fill(RUNS[run.kind], String(run.at))}</p>
          <pre className="max-h-40 overflow-auto font-mono text-[11.5px] leading-relaxed whitespace-pre-wrap [overflow-wrap:anywhere]">
            {run.lines.join("\n")}
          </pre>
        </div>
      ))}
    </section>
  );
}

/** What goes out of a document, or comes into it, once the person says yes: all of it, and why it waits. */
export default function YesWindow(props: Props) {
  const { ready, busy, trouble, onYes, onLeave, onClose } = props;
  const whole = useWhole(props.shown);
  const { shown } = whole;
  const out = shown.asks === "out";
  const { becomes } = shown;
  const leaving = useId();
  const by = plainToSee(shown.by);
  const said = trouble ?? whole.unread;
  const foot = (
    <>
      {said && (
        <div className="-mt-3 mb-3">
          <Trouble said={said} />
        </div>
      )}
      <div className="flex flex-wrap items-center justify-end gap-2">
        <SeenSoFar whole={whole} seen="yesLongSeen" unseen="yesLongUnseen" />
        <button type="button" className={mild} disabled={busy} onClick={onClose}>
          {t("agentHookNotNow")}
        </button>
        {becomes && (
          <button
            type="button"
            className={mild}
            disabled={!ready}
            aria-describedby={leaving}
            onClick={() => onLeave(becomes.leaves)}
          >
            {t("yesLeaveOut")}
          </button>
        )}
        {shown.yes.may && (
          <button
            type="button"
            className={strong}
            disabled={!ready || whole.waits}
            aria-describedby={whole.tells}
            onClick={() => onYes(shown)}
          >
            {t(out ? "yesLet" : "yesBring")}
          </button>
        )}
      </div>
    </>
  );
  return (
    <Modal
      title={t(out ? "yesOutTitle" : becomes ? "yesNewTitle" : "yesInTitle")}
      wide="page"
      uncalled
      closable
      onClose={() => !busy && onClose()}
      foot={foot}
    >
      <div className="text-[12.5px] text-ink">
        <p>{fill("clashIn", plainToSee(shown.title) || t("untitledDoc"))}</p>
        {shown.files.length > 1 && <p className="text-soft">{t("yesFiles")}</p>}
        <ul className="text-soft">
          {shown.files.map(({ place, file }) => (
            <li key={`${place}\n${file}`}>
              {fill("clashFile", plainToSee(file), plainToSee(place))}
            </li>
          ))}
        </ul>
        {becomes && <p className="mt-2">{landing(becomes.folder)}</p>}
        {shown.whys
          .filter((why) => why !== "runs")
          .map((why) => (
            <p key={why} className={`mt-2 ${why === "file" ? "text-hue-amber" : "text-soft"}`}>
              {fill(why === "asks" ? asksWord(shown) : WHY[why], by)}
            </p>
          ))}
        {!shown.yes.may && shown.yes.why && <p className="mt-2 text-hue-amber">{shown.yes.why}</p>}
        {shown.scripts.length > 0 && (
          <p className="mt-2">
            <ScriptsNamed scripts={shown.scripts} />
          </p>
        )}
        {shown.runs.length > 0 && <Runs runs={shown.runs} />}
        {shown.same && <p className="mt-3 text-soft">{t("yesSame")}</p>}
        <WholeSeen
          whole={whole}
          heads={["pluginWriteNow", "pluginWriteAfter"]}
          isNew={shown.new || becomes !== null}
          marks={shown.marks}
          veiled="yesVeiled"
          busy={busy}
        />
        {shown.yes.may && (
          <p className="mt-2 text-[11.5px] text-faint">
            {shown.after ? fill("yesAfter", by) : t("yesOnly")}
          </p>
        )}
        {becomes && (
          <p id={leaving} className="mt-1 text-[11.5px] text-faint">
            {fill("yesLeaveOutSaid", by)}
          </p>
        )}
      </div>
    </Modal>
  );
}
