import { useId, useRef } from "react";
import type { ScriptLine, ScriptRow, ScriptShown, ScriptTable } from "../api/pluginScripts";
import { fill, t } from "../locales";
import type { ScriptsAsked } from "../plugins/asking/asking";
import { Answers, type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { hides, inShort, shownLines } from "./scriptWays";
import { useSeenToEnd } from "./seenToEnd";
import { plainToSee } from "./unseen";
import WholeScript from "./WholeScript";

const ENDS = {
  "any-other": "pluginScriptOther",
  late: "pluginScriptLate",
  "not-run": "pluginScriptNotRun",
} as const;

const REPEATS = {
  once: ["pluginScriptOnce", "pluginScriptOnceBlind"],
  "not-twice": ["pluginScriptNotTwice", "pluginScriptNotTwiceBlind"],
} as const;

const endOf = ({ on }: ScriptRow) =>
  typeof on === "string" ? t(ENDS[on]) : fill("pluginScriptCode", String(on.code));

const whenOf = ({ when = [] }: ScriptTable) =>
  when
    .map(({ of, there }) =>
      "field" in of
        ? fill(there ? "pluginScriptField" : "pluginScriptNoField", plainToSee(of.field))
        : fill(there ? "pluginScriptVar" : "pluginScriptNoVar", plainToSee(of.var)),
    )
    .join(" ");

function Said({ text }: Readonly<{ text: string }>) {
  return (
    <pre className="mt-0.5 whitespace-pre-wrap font-mono text-[11.5px] leading-relaxed text-ink [overflow-wrap:anywhere]">
      {text}
    </pre>
  );
}

const WORDS = {
  output: ["pluginScriptAsIs", "pluginScriptOutputNone", "pluginScriptOutput"],
  errors: ["pluginScriptErrorsAsIs", "pluginScriptErrorsNone", "pluginScriptErrors"],
} as const;

function Words({ row, of }: Readonly<{ row: ScriptRow; of: "output" | "errors" }>) {
  const [asIs, none, says] = WORDS[of];
  const said = row[of];
  if (said === "nothing" || (said === "as-is" && row.on === "not-run")) return <p>{t(none)}</p>;
  if (said === "as-is") return <p>{t(asIs)}</p>;
  return (
    <div>
      {t(says)}
      <Said text={shownLines(said.text.text)} />
      {said.text.trim && <p>{t("pluginScriptTrim")}</p>}
      {said.text.silent && (
        <>
          {t("pluginScriptSilent")}
          <Said text={shownLines(said.text.silent)} />
        </>
      )}
    </div>
  );
}

// One that ran out of time, or never ran, has no code of its own.
function codeSaid({ on, code }: ScriptRow): string {
  if (code === undefined && on === "any-other") return t("pluginScriptSameCode");
  const own = typeof on === "string" ? 0 : on.code;
  return fill("pluginScriptAnswers", String(code ?? own));
}

function Repeats({ repeat }: Readonly<{ repeat: NonNullable<ScriptRow["repeat"]> }>) {
  const { times, by, told } = repeat;
  const [often, blind] = REPEATS[times];
  return (
    <>
      <p>
        {t(often)} {fill("pluginScriptRounds", by.map(plainToSee).join(", "))} {t(blind)}
      </p>
      {told && <p>{fill("pluginScriptTold", plainToSee(told))}</p>}
      <p>{t("pluginScriptHeld")}</p>
    </>
  );
}

const ENDINGS = ["any-other", "late", "not-run"] as const;

function Table({ table, first }: Readonly<{ table: ScriptTable; first: boolean }>) {
  const when = whenOf(table) || (first ? "" : t("pluginScriptOtherwise"));
  const { rows } = table;
  const all = ENDINGS.every((end) => rows?.some((row) => row.on === end));
  return (
    <div className="mt-1.5">
      {when && <p className="text-ink">{when}</p>}
      {rows === null && <p>{t("pluginScriptSkips")}</p>}
      {rows?.map((row) => (
        <div key={endOf(row)} className="mt-1 border-l border-hair pl-3">
          <p className="text-ink">{endOf(row)}</p>
          <Words row={row} of="output" />
          <Words row={row} of="errors" />
          <p>{codeSaid(row)}</p>
          {row.stops && <p>{t("pluginScriptStops")}</p>}
          {row.repeat && <Repeats repeat={row.repeat} />}
        </div>
      ))}
      {rows && !all && (
        <p className="mt-1">{t(rows.length > 0 ? "pluginScriptRest" : "pluginScriptWhole")}</p>
      )}
    </div>
  );
}

function Way({ line }: Readonly<{ line: ScriptLine }>) {
  const { answers } = line;
  const covered = answers.some(({ when = [] }) => when.length === 0);
  return (
    <li className="px-3 py-2 text-[12.5px] text-soft">
      <p className="font-medium text-ink">{plainToSee(line.name)}</p>
      {Object.entries(line.vars).map(([name, said]) => (
        <Said key={name} text={plainToSee(`${name}=${said}`)} />
      ))}
      {answers.map((table, at) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the first that fits answers, so its place is what it is
        <Table key={at} table={table} first={at === 0} />
      ))}
      {answers.some(({ rows }) => rows !== null) && (
        <p className="mt-1.5">{t("pluginScriptWaits")}</p>
      )}
      {!covered && answers.length > 0 && (
        <p className="mt-1.5 text-ink">{t("pluginScriptOtherwise")}</p>
      )}
      {!covered && <p>{t("pluginScriptWhole")}</p>}
      {line.about && <p className="mt-1.5">{fill("pluginScriptAbout", plainToSee(line.about))}</p>}
    </li>
  );
}

const whereOf = (one: ScriptShown) => {
  if (one.caller) return t("pluginScriptCaller");
  if (!one.at) return t("pluginScriptEmpty");
  return (
    <>
      <PathSaid at={one.at} />
      {one.leads && (
        <span className="block">
          {t("pluginPlacesLeads")} <PathSaid at={one.leads} />
        </span>
      )}
    </>
  );
};

// Said outside the fold: a program the script uses may run what one of them says, so none waits to be opened.
function Vars({ lines }: Readonly<{ lines: readonly ScriptLine[] }>) {
  const all = lines.flatMap(({ vars }) =>
    Object.entries(vars).map(([name, said]) => `${name}=${said}`),
  );
  if (all.length === 0) return null;
  return (
    <div className="mt-2 text-[12.5px] leading-relaxed text-soft">
      <p>{t("pluginScriptVars")}</p>
      {[...new Set(all)].map((one) => (
        <Said key={one} text={plainToSee(one)} />
      ))}
    </div>
  );
}

function One({ one, plugin }: Readonly<{ one: ScriptShown; plugin: string }>) {
  const { lines, distro } = one;
  // Only what may do harm: the rest is told beside it, with no colour of its own.
  const warns = [
    one.user === "root" && t("pluginScriptRoot"),
    one.secret && t("pluginScriptSecret"),
    one.secretInLines && t("pluginScriptSecretWays"),
    one.keeps.length > 0 && fill("pluginScriptKeeps", one.keeps.join(", ")),
    hides(lines) && t("pluginScriptHides"),
  ].filter((said): said is string => typeof said === "string");
  const asides = [
    one.changesLineEnds && t("pluginScriptLineEnds"),
    distro && t("pluginScriptDistroPath"),
  ].filter((said): said is string => typeof said === "string");
  const beside = asides.map((said) => <p key={said}>{said}</p>);
  return (
    <section aria-label={plainToSee(one.name)} className="mt-4 border-t border-hair pt-3">
      <h3 className="text-[13px] font-medium text-ink">
        <PathSaid at={one.name} />
      </h3>
      <dl className="mt-1 grid grid-cols-[auto_1fr] gap-x-3 gap-y-0.5 text-[12.5px]">
        <dt className="text-faint">{t("pluginRunWith")}</dt>
        <dd className="text-ink">
          <PathSaid at={one.with} />
        </dd>
        {one.from && (
          <>
            <dt className="text-faint">{t("pluginScriptFrom")}</dt>
            <dd className="text-ink">
              <PathSaid at={one.from} />
              <span className="block text-soft">{t("pluginScriptFromWhy")}</span>
            </dd>
          </>
        )}
        {distro && (
          <>
            <dt className="text-faint">{t("pluginScriptDistro")}</dt>
            <dd className="text-ink">{plainToSee(distro)}</dd>
            <dt className="text-faint">{t("pluginScriptUser")}</dt>
            <dd className="text-ink">{plainToSee(one.user ?? "")}</dd>
          </>
        )}
        <dt className="text-faint">{t("pluginScriptWhere")}</dt>
        <dd className="text-ink">{whereOf(one)}</dd>
        <dt className="text-faint">{t("pluginRunSeconds")}</dt>
        <dd className="text-ink">{one.seconds}</dd>
      </dl>
      {one.used && (
        <p className="mt-2 text-[12.5px] leading-relaxed text-soft">
          {fill("pluginScriptUsed", plainToSee(plugin), plainToSee(one.used))}
        </p>
      )}
      {one.hangs !== null && (
        <p className="mt-2 text-[12.5px] leading-relaxed text-soft">
          {one.hangs
            ? fill("pluginScriptHangs", plainToSee(one.hangs))
            : t("pluginScriptHangsUnnamed")}
        </p>
      )}
      {(one.again || one.paused) && (
        <p className="mt-2 text-[12.5px] leading-relaxed text-soft">
          {t(one.paused ? "pluginScriptWasPaused" : "pluginScriptAgain")}
        </p>
      )}
      {warns.map((said) => (
        <p key={said} className="mt-2 text-[12.5px] leading-relaxed text-hue-amber">
          {said}
        </p>
      ))}
      <Vars lines={lines} />
      <WholeScript flat text={one.script} />
      {lines.length === 0 && beside.length > 0 && (
        <div className="mt-2 text-[12.5px] text-soft">{beside}</div>
      )}
      {lines.length > 0 && (
        <details
          open={hides(lines)}
          className="mt-3 rounded-[10px] border border-hair text-[12.5px]"
        >
          <summary className="cursor-pointer px-3 py-2 leading-relaxed text-ink">
            {inShort(lines)}
          </summary>
          <ul className="divide-y divide-hair border-t border-hair">
            {lines.map((line) => (
              <Way key={line.name} line={line} />
            ))}
          </ul>
          {beside.length > 0 && (
            <div className="border-t border-hair px-3 py-2 text-soft">{beside}</div>
          )}
        </details>
      )}
    </section>
  );
}

/** Whether other programs may run these scripts from now on, each read whole with what it answers. */
export default function ScriptsAsking({ asked, question }: Asking<ScriptsAsked>) {
  const answer = useAnswer(question);
  const end = useRef<HTMLParagraphElement>(null);
  const why = useId();
  const seen = useSeenToEnd(end, asked);
  const { scripts, plugin } = asked;
  return (
    <Modal
      title={
        scripts.length === 1
          ? fill("pluginScriptsTitleOne", plugin)
          : fill("pluginScriptsTitle", plugin, String(scripts.length))
      }
      wide="page"
      uncalled
      onClose={answer.no}
    >
      <section
        aria-label={t("pluginRunScript")}
        aria-describedby={why}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: the keys scroll the scripts, so Tab has to reach them
        tabIndex={0}
        className="max-h-[65vh] overflow-auto"
      >
        <p className="text-[12.5px] leading-relaxed text-soft">{t("pluginScriptsPowers")}</p>
        <p className="mt-2 text-[12.5px] leading-relaxed text-soft">{t("pluginScriptsLeaves")}</p>
        {scripts.map((one) => (
          <One key={one.name} one={one} plugin={plugin} />
        ))}
        <p
          ref={end}
          // biome-ignore lint/a11y/noNoninteractiveTabindex: a screen reader that does not scroll gets to the end by Tab
          tabIndex={0}
          className="mt-3 text-[11.5px] text-faint"
        >
          {t("pluginScriptsEnd")}
        </p>
      </section>
      <p id={why} role="status" className="mt-2 text-[11.5px] text-faint">
        {t(seen ? "pluginScriptsSeen" : "pluginScriptsUnseen")}
      </p>
      <Trouble said={answer.trouble} />
      <Answers
        answer={answer}
        yes={t("pluginScriptsYes")}
        no={t("pluginScriptsNo")}
        reads={why}
        unread={!seen}
      />
    </Modal>
  );
}
