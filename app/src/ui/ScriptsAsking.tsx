import { useId, useRef } from "react";
import type { ScriptLine, ScriptRow, ScriptShown, ScriptTable } from "../api/pluginScripts";
import { fill, t } from "../locales";
import type { ScriptsAsked } from "../plugins/asking";
import { Answers, type Asking, Trouble, useAnswer } from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { useSeenToEnd } from "./seenToEnd";
import { plainToSee } from "./unseen";
import WholeScript from "./WholeScript";

const ENDS = {
  "any-other": "pluginScriptOther",
  late: "pluginScriptLate",
  "not-run": "pluginScriptNotRun",
} as const;

const REPEATS = { once: "pluginScriptOnce", "not-twice": "pluginScriptNotTwice" } as const;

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
      {plainToSee(text)}
    </pre>
  );
}

function Words({ row, of }: Readonly<{ row: ScriptRow; of: "output" | "errors" }>) {
  const said = row[of];
  const output = of === "output";
  if (said === "as-is") return null;
  if (said === "nothing")
    return <p>{t(output ? "pluginScriptOutputNone" : "pluginScriptErrorsNone")}</p>;
  return (
    <div>
      {t(output ? "pluginScriptOutput" : "pluginScriptErrors")}
      <Said text={said.text.text} />
      {said.text.silent && (
        <>
          {t("pluginScriptSilent")}
          <Said text={said.text.silent} />
        </>
      )}
    </div>
  );
}

function Table({ table, first }: Readonly<{ table: ScriptTable; first: boolean }>) {
  const when = whenOf(table) || (first ? "" : t("pluginScriptOtherwise"));
  return (
    <div className="mt-1.5">
      {when && <p className="text-ink">{when}</p>}
      {table.rows === null && <p>{t("pluginScriptSkips")}</p>}
      {table.rows?.length === 0 && <p>{t("pluginScriptAsIs")}</p>}
      {table.rows?.map((row) => (
        <div key={endOf(row)} className="mt-1 border-l border-hair pl-3">
          <p className="text-ink">{endOf(row)}</p>
          <Words row={row} of="output" />
          <Words row={row} of="errors" />
          {row.code !== undefined && <p>{fill("pluginScriptAnswers", String(row.code))}</p>}
          {row.repeat && <p>{t(REPEATS[row.repeat.times])}</p>}
        </div>
      ))}
    </div>
  );
}

function Way({ line }: Readonly<{ line: ScriptLine }>) {
  const vars = Object.entries(line.vars);
  return (
    <li className="px-3 py-2 text-[12.5px] text-soft">
      <p className="font-medium text-ink">{line.name}</p>
      {vars.length > 0 && <Said text={vars.map(([name, said]) => `${name}=${said}`).join("\n")} />}
      {line.answers.length === 0 && <p>{t("pluginScriptAsIs")}</p>}
      {line.answers.map((table, at) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: the first that fits answers, so its place is what it is
        <Table key={at} table={table} first={at === 0} />
      ))}
    </li>
  );
}

const whereOf = (one: ScriptShown) => {
  if (one.caller) return t("pluginScriptCaller");
  return one.at ? <PathSaid at={one.at} /> : t("pluginScriptEmpty");
};

function One({ one }: Readonly<{ one: ScriptShown }>) {
  const warns = [
    one.again && t("pluginScriptAgain"),
    one.keeps.length > 0 && fill("pluginScriptKeeps", one.keeps.join(", ")),
    one.distro && t("pluginScriptDistroPath"),
  ].filter((said): said is string => typeof said === "string");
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
        {one.distro && (
          <>
            <dt className="text-faint">{t("pluginScriptDistro")}</dt>
            <dd className="text-ink">{plainToSee(one.distro)}</dd>
          </>
        )}
        <dt className="text-faint">{t("pluginScriptWhere")}</dt>
        <dd className="text-ink">{whereOf(one)}</dd>
        <dt className="text-faint">{t("pluginRunSeconds")}</dt>
        <dd className="text-ink">{one.seconds}</dd>
      </dl>
      {warns.map((said) => (
        <p key={said} className="mt-2 text-[12.5px] leading-relaxed text-hue-amber">
          {said}
        </p>
      ))}
      <WholeScript flat text={one.script} />
      {one.lines.length > 0 && (
        <>
          <p className="mt-3 text-[12.5px] text-soft">{t("pluginScriptWays")}</p>
          <ul className="mt-1.5 divide-y divide-hair rounded-[10px] border border-hair">
            {one.lines.map((line) => (
              <Way key={line.name} line={line} />
            ))}
          </ul>
        </>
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
          <One key={one.name} one={one} />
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
        no="pluginScriptsNo"
        reads={why}
        unread={!seen}
      />
    </Modal>
  );
}
