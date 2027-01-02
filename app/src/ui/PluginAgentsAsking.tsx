import { type ReactNode, useCallback, useId, useState } from "react";
import { fill, t } from "../locales";
import type { AgentsAsked, Goes } from "../plugins/asking/asking";
import {
  Answers,
  type Asking,
  type Change,
  Changes,
  FoldedSaid,
  LeftUndone,
  movedIn,
  openAtOnce,
  Trouble,
  useAnswer,
  useFolded,
  WholeChange,
} from "./AskingParts";
import Modal from "./Modal";
import PathSaid from "./PathSaid";
import { plainToSee } from "./unseen";

/** Why no file is listed: nothing applies here, or Tisty keeps no file of an agent here. */
const unchanged = ({ does, elsewhere, savesOnly }: AgentsAsked) => {
  if (elsewhere) return "pluginAgentsNotHere";
  if (!savesOnly) return "pluginAgentsNoFile";
  return GOES.has(does) ? "pluginAgentsMovesOnly" : "pluginAgentsSavesOnly";
};

const means = ({ does, savesOnly, goes }: AgentsAsked, several: boolean) => {
  if (several && does === "founds") return "pluginAgentsFoundsSeveral";
  if (several && does === "foundsHook") return "pluginAgentsFoundsHooks";
  if (does === "goesOut" && savesOnly) return "pluginAgentsGoesOutOnly";
  return does === "words" && goes ? "pluginAgentsWordsToo" : MEANS[does];
};

const titleOfSeveral = (does: AgentsAsked["does"]) => {
  if (FOUNDS.has(does)) return "pluginAgentsFoundsTitleSeveral";
  return GOES.has(does) ? "pluginAgentsGoesTitleSeveral" : "pluginAgentsWordsTitleSeveral";
};

const TITLE = {
  applies: "pluginAgentsAppliesTitle",
  leaves: "pluginAgentsLeavesTitle",
  quits: "pluginAgentsQuitsTitle",
  leads: "pluginAgentsLeadsTitle",
  makes: "pluginAgentsMakesTitle",
  copies: "pluginAgentsCopiesTitle",
  starts: "pluginAgentsStartsTitle",
  moves: "pluginAgentsMovesTitle",
  replaces: "pluginAgentsReplacesTitle",
  heads: "pluginAgentsHeadsTitle",
  retimes: "pluginAgentsRetimesTitle",
  gives: "pluginAgentsGivesTitle",
  words: "pluginAgentsWordsTitle",
  goesHere: "pluginAgentsGoesTitle",
  goesAll: "pluginAgentsGoesTitle",
  goesOut: "pluginAgentsGoesTitle",
  sorts: "pluginAgentsGoesTitle",
  founds: "pluginAgentsFoundsTitle",
  foundsHook: "pluginAgentsFoundsTitle",
  adds: "pluginAgentsAddsTitle",
} as const;

const MEANS = {
  applies: "pluginAgentsApplies",
  leaves: "pluginAgentsLeaves",
  quits: "pluginAgentsQuits",
  leads: "pluginAgentsLeads",
  makes: "pluginAgentsMakes",
  copies: "pluginAgentsCopies",
  starts: "pluginAgentsStarts",
  moves: "pluginAgentsMoves",
  replaces: "pluginAgentsReplaces",
  heads: "skillHeadSaid",
  retimes: "agentHookWhenRunsSaid",
  gives: "pluginAgentsGives",
  words: "pluginAgentsWords",
  goesHere: "pluginAgentsGoesHere",
  goesAll: "pluginAgentsGoesAll",
  goesOut: "pluginAgentsGoesOut",
  sorts: "pluginAgentsSorts",
  founds: "pluginAgentsFounds",
  foundsHook: "pluginAgentsFoundsHook",
  adds: "pluginAgentsAdds",
} as const;

const YES = {
  applies: "pluginAgentsAppliesYes",
  leaves: "pluginAgentsLeavesYes",
  quits: "agentSkillLeave",
  leads: "pluginAgentsLeadsYes",
  makes: "pluginAgentsMakesYes",
  copies: "pluginAgentsCopiesYes",
  starts: "pluginAgentsStartsYes",
  moves: "pluginAgentsMovesYes",
  replaces: "pluginAgentsReplacesYes",
  heads: "skillHeadKeep",
  retimes: "agentHookWhenRunsKeep",
  gives: "pluginAgentsGivesYes",
  words: "pluginAgentsWordsYes",
  goesHere: "pluginAgentsGoesYes",
  goesAll: "pluginAgentsGoesYes",
  goesOut: "pluginAgentsGoesYes",
  sorts: "pluginAgentsGoesYes",
  founds: "pluginAgentsFoundsYes",
  foundsHook: "pluginAgentsFoundsYes",
  adds: "pluginAgentsAddsYes",
} as const;

const GOES: ReadonlySet<AgentsAsked["does"]> = new Set(["goesHere", "goesAll", "goesOut", "sorts"]);

const ODD = {
  memory: "pluginAgentsOddMemory",
  name: "pluginAgentsOddName",
  about: "pluginAgentsOddAbout",
} as const;

const FOUNDS: ReadonlySet<AgentsAsked["does"]> = new Set(["founds", "foundsHook"]);

const MADE: ReadonlySet<AgentsAsked["does"]> = new Set(["starts", "founds", "foundsHook"]);

const LEFT_FOR = [
  ["asks", "pluginAgentsLeftAsks"],
  ["gone", "pluginAgentsLeftGone"],
  ["paused", "pluginAgentsLeftPaused"],
  ["empty", "pluginAgentsLeftEmpty"],
  ["shut", "pluginAgentsLeftShut"],
  ["changed", "pluginAgentsLeftChanged"],
] as const;

const FILE_DOES = {
  makes: "pluginAgentsFileMakes",
  changes: "pluginAgentsFileChanges",
  removes: "pluginAgentsFileRemoves",
} as const;

type OneFile = AgentsAsked["files"][number];

const saysOf = (one: Pick<OneFile, "lines" | "whole">) => JSON.stringify([one.lines, one.whole]);

const textOf = (one: Change) => one.whole ?? one.lines.map((line) => line.text).join("\n");

// Files that change alike are one change, however many agents read it.
function alike(files: AgentsAsked["files"]): readonly (readonly OneFile[])[] {
  const all = new Map<string, OneFile[]>();
  for (const one of files) {
    const key = JSON.stringify([one.does, one.onlyEndings, one.endings, saysOf(one)]);
    all.set(key, [...(all.get(key) ?? []), one]);
  }
  return [...all.values()];
}

interface Looking {
  readonly open: boolean;
  readonly why: string;
  readonly onSeen: (asked: Change) => void;
  readonly onLook: (asked: Change) => void;
}

function Says({ one, open, why, onSeen, onLook }: { one: Change } & Looking) {
  const [shown, setShown] = useState(open);
  if (one.whole !== undefined)
    return open ? <WholeChange flat asked={one} why={why} onSeen={onSeen} /> : null;
  return (
    <>
      <button
        type="button"
        aria-expanded={shown}
        className="mt-1 text-[11.5px] text-soft underline"
        onClick={() => {
          setShown(!shown);
          onLook(one);
        }}
      >
        {shown ? t("pluginTogetherHide") : fill("pluginTogetherShow", String(movedIn(one)))}
      </button>
      {shown && <Changes asked={one} brief />}
    </>
  );
}

function FileChange({ all, ...looking }: { all: readonly OneFile[] } & Looking) {
  const [one] = all;
  const does = one.does === "makes" || one.does === "removes" ? one.does : "changes";
  return (
    <li className="px-3 py-2.5">
      {all.map(({ at, assistant }) => (
        <p key={at} className="flex flex-wrap items-baseline justify-between gap-x-4 text-[12.5px]">
          <span className="min-w-0 text-ink">
            <PathSaid at={at} />
          </span>
          <span className="text-[11.5px] text-faint">{fill(FILE_DOES[does], assistant)}</span>
        </p>
      ))}
      <Says one={one} {...looking} />
    </li>
  );
}

function Odd({ all }: { all?: AgentsAsked["odd"] }) {
  return all?.map((one) => (
    <p key={one} className="mt-1.5 text-[11.5px] text-hue-amber">
      {t(ODD[one])}
    </p>
  ));
}

function Named({ why, all, paths }: { why: string; all: readonly string[]; paths?: boolean }) {
  if (all.length === 0) return null;
  return (
    <div className="mt-3 text-[12.5px] leading-relaxed text-soft">
      <p>{why}</p>
      <ul className={paths ? "text-[11.5px] text-faint" : "text-ink"}>
        {all.map((one) => (
          <li key={one}>{paths ? <PathSaid at={one} /> : plainToSee(one)}</li>
        ))}
      </ul>
    </div>
  );
}

/** Where each goes, those of one folder together. */
function GoneTo({ all }: { all: readonly Goes[] }) {
  const folders = new Map<string | null, string[]>();
  for (const { title, to } of all) {
    folders.set(to, [...(folders.get(to) ?? []), title || t("untitledDoc")]);
  }
  return [...folders].map(([to, titles]) => (
    <Named
      key={JSON.stringify(to)}
      why={to === null ? t("pluginAgentsGoesNone") : fill("pluginAgentsGoesInto", plainToSee(to))}
      all={titles}
    />
  ));
}

interface More {
  /** Said above what changes. */
  readonly note?: string;
  /** Drawn by the answers, knowing whether a yes is being written. */
  readonly beside?: (writing: boolean) => ReactNode;
  readonly trouble?: string;
  /** Another answer is on its way, so there is no yes meanwhile. */
  readonly held?: boolean;
}

export default function PluginAgentsAsking({
  asked,
  question,
  note,
  beside,
  trouble: also,
  held,
}: Asking<AgentsAsked> & More) {
  const answer = useAnswer(question);
  const { trouble, left, no } = answer;
  const [changes] = useState(() => alike(asked.files));
  const [seen, setSeen] = useState<ReadonlySet<Change>>(() => new Set());
  const onSeen = useCallback((one: Change) => setSeen((all) => new Set([...all, one])), []);
  const why = useId();
  const whom = asked.to ?? t("pluginAgentsAll");
  const docs = asked.docs ?? [];
  const founds = FOUNDS.has(asked.does);
  const news = founds ? docs : [];
  const looks: readonly Change[] = [...news, ...changes.map(([one]) => one)];
  const [opened] = useState(() => {
    const at = openAtOnce(looks);
    return new Set(looks.filter((_, n) => at.has(n)));
  });
  const compares = asked.rule !== null || asked.files.length > 0 || docs.length > 0;
  const goes = GOES.has(asked.does);
  const sorted = asked.goes ?? [];
  const to = asked.title !== null && sorted.length === 1 ? sorted[0].to : goes && asked.to;
  const several = founds
    ? news.length > 0
    : (asked.does === "words" || goes) && asked.title === null;
  // A file that says what the rule or a new document above it says is read there.
  const asAbove = (one: Change) =>
    (asked.rule !== null && saysOf(asked.rule) === saysOf(one)) ||
    (one.at !== "" &&
      one.does === "makes" &&
      news.some((doc) => textOf(doc).endsWith(textOf(one))));
  const whyOf = (one: Change) => `${why}-${looks.indexOf(one) + 1}`;
  const folded = looks.filter(
    (one) => one.whole === undefined && !opened.has(one) && !asAbove(one),
  );
  const { unlooked, onLook } = useFolded(folded);
  if (left) return <LeftUndone places={left} why={t("pluginAgentsLeftWhy")} onClose={no} />;
  const named = asked.title ? plainToSee(asked.title) : t("untitledDoc");
  const toRead = [asked.rule, ...looks.map((one) => (asAbove(one) ? null : one))].flatMap(
    (one, n) => (one?.whole === undefined ? [] : [{ one, why: `${why}-${n}` }]),
  );
  const unread = toRead.some(({ one }) => !seen.has(one));
  const waits = [...toRead.map((one) => one.why), ...(folded.length > 0 ? [`${why}-folded`] : [])];
  return (
    <Modal
      title={
        several
          ? fill(titleOfSeveral(asked.does), asked.plugin, String(docs.length))
          : fill(TITLE[asked.does], asked.plugin, asked.does === "makes" ? whom : named)
      }
      wide={compares ? "page" : true}
      uncalled
      onClose={no}
    >
      <p className="text-[13px] leading-relaxed text-soft">
        {to && `${fill("pluginAgentsGoesTo", plainToSee(to))} `}
        {fill(means(asked, several), whom)}
        {asked.everywhere &&
          ` ${t(founds && several ? "pluginAgentsFoundsEverywhere" : "pluginAgentsEverywhere")}`}
        {MADE.has(asked.does) && !asked.everywhere && ` ${t("skillNewHere")}`}
      </p>
      {note && <p className="mt-1.5 text-[11.5px] text-hue-amber">{note}</p>}
      {asked.talks && (
        <p className="mt-1.5 text-[11.5px] text-hue-amber">{t("pluginAgentsTalks")}</p>
      )}
      <Odd all={asked.odd} />
      {asked.does === "copies" && (
        <p className="mt-1.5 text-[11.5px] text-soft">{t("agentCopyAgainNote")}</p>
      )}
      <div className="max-h-[60vh] overflow-auto">
        <Named
          why={t(goes ? "pluginAgentsGoesThese" : "pluginAgentsGivesThese")}
          all={asked.titles.map((one) => one || t("untitledDoc"))}
        />
        {!to && <GoneTo all={sorted} />}
        <Named why={t("pluginAgentsLoses")} all={asked.loses} />
        {LEFT_FOR.map(([why, word]) => (
          <Named
            key={why}
            paths
            why={t(word)}
            all={asked.untouched.filter((one) => one.why === why).map((one) => one.at)}
          />
        ))}
        <Named paths why={t("pluginAgentsLoose")} all={asked.loose} />
        {asked.rule &&
          (asked.rule.whole === undefined ? (
            <Changes asked={asked.rule} brief />
          ) : (
            <WholeChange flat asked={asked.rule} why={`${why}-0`} onSeen={onSeen} />
          ))}
        {docs.map((one, n) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: two may be called the same, and none comes or goes
          <section key={n}>
            {several && (
              <h3 className="mt-3 text-[12.5px] text-ink">
                {one.title ? plainToSee(one.title) : t("untitledDoc")}
              </h3>
            )}
            <Odd all={one.odd} />
            {founds ? (
              <Says
                one={one}
                open={opened.has(one)}
                why={whyOf(one)}
                onSeen={onSeen}
                onLook={onLook}
              />
            ) : (
              <Changes asked={one} brief />
            )}
          </section>
        ))}
        {changes.length > 0 ? (
          <>
            <p className="mt-3 text-[12.5px] text-soft">
              {fill("pluginAgentsFiles", String(asked.files.length))}
            </p>
            <ul className="mt-1.5 divide-y divide-hair rounded-[10px] border border-hair">
              {changes.map((all) => (
                <FileChange
                  key={all[0].at}
                  all={all}
                  why={whyOf(all[0])}
                  onSeen={onSeen}
                  onLook={onLook}
                  open={opened.has(all[0]) && !asAbove(all[0])}
                />
              ))}
            </ul>
          </>
        ) : (
          <p className="mt-2.5 text-[12.5px] text-soft">{t(unchanged(asked))}</p>
        )}
      </div>
      {folded.length > 0 && <FoldedSaid why={`${why}-folded`} unlooked={unlooked} />}
      <Trouble said={trouble ?? also} />
      <Answers
        beside={beside?.(answer.busy)}
        answer={answer}
        yes={t(YES[asked.does])}
        reads={waits.join(" ") || undefined}
        unread={unread || unlooked || held}
      />
    </Modal>
  );
}
