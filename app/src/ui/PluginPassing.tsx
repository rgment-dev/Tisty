import { type RefObject, useId, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  type PluginPassing as Passing,
  type PassingReader,
  type PassingThing,
  type PassingToward,
  type PassingWay,
  type PassingWord,
  pluginPassing,
  pluginPassingAnswer,
} from "../api/pluginPassing";
import { fill, locale, perCount, t, type Word } from "../locales";
import { useOnScreen } from "../plugins/asking/onScreen";
import { useSending } from "../plugins/asking/sending";
import Modal, { UnderTitle } from "./Modal";
import PluginFrom from "./PluginFrom";
import { risky, strong } from "./Rows";
import { useChromeOver, useRestInert } from "./restInert";
import { useSeenToEnd } from "./seenToEnd";
import { useSettled } from "./settled";
import { plainToSee } from "./unseen";

const WAYS: Readonly<Record<PassingWay, Word>> = {
  talks: "pluginPassingTalks",
  sites: "pluginPassingSites",
  shares: "pluginPassingShares",
  runs: "pluginPassingRuns",
  writes: "pluginPassingWrites",
};
const FROM: Readonly<Record<Passing["from"], Word>> = {
  folder: "pluginPassingFolder",
  attached: "pluginPassingAttached",
  talk: "pluginPassingTalk",
};
const NEXT: Readonly<Record<Passing["from"], Word>> = {
  folder: "pluginPassingNextFolder",
  attached: "pluginPassingNextAttached",
  talk: "pluginPassingNextTalk",
};

const TITLE = {
  read: "pluginPassingTitle",
  in: "pluginPassingInTitle",
  marked: "pluginPassingMarkedTitle",
  showing: "pluginPassingShowingTitle",
  out: "pluginPassingOutTitle",
  shaped: "pluginPassingShapedTitle",
} as const;
const ONCE = {
  read: "pluginPassingOnce",
  in: "pluginPassingInOnce",
  marked: "pluginPassingInOnce",
  showing: "pluginPassingInOnce",
  out: "pluginPassingOnce",
  shaped: "pluginPassingShapedOnce",
} as const;
const BRINGS: Readonly<Record<PassingWord, Word>> = {
  covered: "pluginPassingGoCovered",
  leftOut: "pluginPassingGoLeftOut",
  asIs: "pluginPassingGoAsIs",
};
const COPIES: Readonly<Record<PassingWord, Word>> = {
  covered: "pluginPassingOutGoLeftOut",
  leftOut: "pluginPassingOutGoLeftOut",
  asIs: "pluginPassingOutGoAsIs",
};
const GO: Readonly<Record<PassingToward, Readonly<Record<PassingWord, Word>>>> = {
  read: BRINGS,
  in: BRINGS,
  marked: BRINGS,
  showing: BRINGS,
  out: COPIES,
  shaped: COPIES,
};
/** A file of the person's, whoever makes it. */
const toFile = (toward: PassingToward): boolean => toward === "out" || toward === "shaped";

/** Why some cannot come covered. */
const WHOLE: Partial<Readonly<Record<PassingToward, Word>>> = {
  marked: "pluginPassingMarkedWhy",
  showing: "pluginPassingShowingWhy",
};

const keysIn = (things: readonly PassingThing[]): number =>
  things.reduce((all, { keys, more }) => all + Math.max(1, keys.length + more), 0);

/** Those a file with marks has in sight too. */
const bareIn = (things: readonly PassingThing[]): number =>
  things.reduce((all, { keys, more }) => all + keys.length + more, 0);

const listed = (all: readonly string[]): string =>
  new Intl.ListFormat(locale(), { type: "conjunction" }).format(all);

const waysOf = ({ ways, sites }: PassingReader): string =>
  listed(
    ways.map((way) =>
      way === "sites" && sites.length > 0
        ? fill("pluginPassingSitesNamed", listed(sites.map(plainToSee)))
        : t(WAYS[way]),
    ),
  );

function Thing({ thing, bare }: { thing: PassingThing; bare: Word }) {
  const named = thing.keys.map(({ named, line }) =>
    fill("pluginPassingKey", named ? plainToSee(named) : t("pluginSendKeyBare"), String(line)),
  );
  return (
    <li className="px-3 py-2 text-[12.5px] leading-relaxed [overflow-wrap:anywhere]">
      <p className="text-ink">
        <bdi>{thing.title ? plainToSee(thing.title) : t("pluginPassingPiece")}</bdi>
      </p>
      <p className="text-[11.5px] text-soft">
        {named.length > 0 ? named.join(" · ") : t(bare)}
        {thing.more > 0 && ` · ${perCount("pluginSendKeysMore", thing.more)}`}
      </p>
    </li>
  );
}

interface Reads {
  readonly name: string;
  readonly reader: PassingReader;
  readonly keys: number;
}

function Reader({ name, reader, keys }: Reads) {
  const sends = reader.ways.length > 0;
  return (
    <li className="[overflow-wrap:anywhere]">
      <span className="text-ink">{name}</span>{" "}
      <span className={sends ? "text-hue-amber" : "text-soft"}>
        {sends
          ? perCount("pluginPassingSends", keys, { name: waysOf(reader) })
          : perCount("pluginPassingSendsNot", keys)}
      </span>
    </li>
  );
}

interface AllReads {
  readonly passing: Passing;
  readonly keys: number;
  readonly end: RefObject<HTMLSpanElement | null>;
}

function Readers({ passing, keys, end }: AllReads) {
  const { own, others, agents, travels } = passing.readers;
  const kept = Object.entries(others);
  const { toward } = passing;
  if (toward === "out")
    return (
      <p className="mt-1 text-[11.5px] leading-relaxed text-soft">
        {perCount("pluginPassingOutReaders", keys)}
        <span ref={end} className="block h-px" />
      </p>
    );
  const here = toward === "read" || toFile(toward);
  return (
    // biome-ignore lint/a11y/noNoninteractiveTabindex: the keys scroll a long list, so Tab has to reach it
    <div tabIndex={0} className="mt-1 max-h-[30vh] overflow-auto text-[11.5px] leading-relaxed">
      <p className="text-soft">
        {toward === "marked"
          ? t("pluginPassingMarkedReaders")
          : perCount(here ? "pluginPassingReaders" : "pluginPassingInReaders", keys)}
      </p>
      <ul className="mt-0.5 list-disc space-y-0.5 pl-4">
        <Reader name={plainToSee(own.name)} reader={own} keys={keys} />
      </ul>
      {toward === "shaped" && (
        <p className="mt-1.5 text-soft">{perCount("pluginPassingOutReaders", keys)}</p>
      )}
      {(kept.length > 0 || agents || travels) && (
        <>
          {here && <p className="mt-1.5 text-soft">{perCount("pluginPassingKeeps", keys)}</p>}
          <ul className="mt-0.5 list-disc space-y-0.5 pl-4">
            {kept.map(([id, one]) => (
              <Reader key={id} name={plainToSee(one.name)} reader={one} keys={keys} />
            ))}
            {agents && <li className="text-hue-amber">{t("pluginPassingAgents")}</li>}
            {travels && <li className="text-ink">{t("pluginPassingTravels")}</li>}
          </ul>
        </>
      )}
      <span ref={end} className="block h-px" />
    </div>
  );
}

function Choice({
  word,
  chosen,
  onChoose,
  label,
  children,
}: {
  word: PassingWord;
  chosen: PassingWord;
  onChoose: (word: PassingWord) => void;
  label: string;
  children: React.ReactNode;
}) {
  const id = useId();
  return (
    <div className="flex items-start gap-2.5">
      <input
        id={id}
        type="radio"
        name="passing"
        className="mt-[3px]"
        checked={chosen === word}
        aria-describedby={`${id}-why`}
        onChange={() => onChoose(word)}
      />
      <div className="min-w-0 flex-1 text-[12.5px]">
        <label htmlFor={id} className="block text-ink">
          {label}
        </label>
        <div id={`${id}-why`}>{children}</div>
      </div>
    </div>
  );
}

const leftOutWhy = (toward: PassingToward, name: string): string => {
  if (toward === "read") return fill("pluginPassingLeftOutWhy", name);
  return t(toFile(toward) ? "pluginPassingOutLeftOutWhy" : "pluginPassingInLeftOutWhy");
};

const nextOf = (toward: PassingToward, from: Passing["from"]): Word => {
  if (toward === "shaped") return "pluginPassingNextShaped";
  return toward === "out" ? "pluginPassingNextToFolder" : NEXT[from];
};

function Asked({ passing }: { passing: Passing }) {
  const { ticket, plugin, things, more, toward, words, from, fromTitle, lasts } = passing;
  const settled = useSettled(ticket);
  const [word, setWord] = useState<PassingWord>(words[0] ?? "leftOut");
  const [lasting, setLasting] = useState(false);
  const [busy, setBusy] = useState(false);
  const name = plainToSee(plugin.name);
  const once = word === "asIs" && !lasts;
  const keys = keysIn(things) + more;
  const whole = WHOLE[toward];
  const bared = toward === "marked" ? bareIn(things) : 0;
  const bare = toward === "marked" ? "pluginPassingMarkedKeys" : "pluginSendKeyBare";
  const why = useId();
  const end = useRef<HTMLSpanElement>(null);
  const toEnd = useSeenToEnd(end, passing);
  const unread = word === "asIs" && !toEnd;

  const answer = (said: PassingWord | null, holds: boolean) => {
    if (!settled || busy) return;
    setBusy(true);
    void pluginPassingAnswer(ticket, said, holds)
      .catch(() => undefined)
      .finally(() => setBusy(false));
  };

  return (
    <Modal
      title={perCount(TITLE[toward], toward === "marked" ? things.length + more : keys, { name })}
      wide
      uncalled
      onClose={() => answer(null, false)}
      foot={
        <div className="flex items-center justify-end gap-2">
          <p id={why} role="status" className="min-w-0 flex-1 text-[11.5px] text-faint">
            {unread && t("pluginPassingUnread")}
          </p>
          <button
            type="button"
            className={word === "asIs" ? risky : strong}
            disabled={!settled || busy || unread}
            aria-describedby={why}
            onClick={() => answer(word, lasting && !once)}
          >
            {t(GO[toward][word])}
          </button>
        </div>
      }
    >
      <h3 className="text-[11.5px] text-faint [overflow-wrap:anywhere]">
        {from === "attached"
          ? t(FROM[from])
          : fill(toFile(toward) ? "pluginPassingToFolder" : FROM[from], plainToSee(fromTitle))}
      </h3>
      <ul
        data-passing-things
        className="mt-1 max-h-[26vh] divide-y divide-hair overflow-auto rounded-[10px] border border-hair"
      >
        {things.map((one, n) => (
          // biome-ignore lint/suspicious/noArrayIndexKey: the question is frozen, and two things may share a name
          <Thing key={n} thing={one} bare={bare} />
        ))}
      </ul>
      {more > 0 && (
        <p className="mt-1 text-[11.5px] text-soft">{perCount("pluginSendKeysMore", more)}</p>
      )}
      <p className="mt-1.5 text-[11.5px] text-soft">{t(whole ?? "pluginSendKeysWhy")}</p>
      {bared > 0 && (
        <p className="mt-1.5 text-[11.5px] text-hue-amber">
          {perCount("pluginPassingMarkedBare", bared)}
        </p>
      )}
      <fieldset className="mt-4 space-y-3">
        <legend className="sr-only">{t("pluginPassingWhat")}</legend>
        {words.includes("covered") && (
          <Choice
            word="covered"
            chosen={word}
            onChoose={setWord}
            label={perCount("pluginPassingCovered", keys)}
          >
            <p className="text-[11.5px] text-soft">
              {t(toward === "in" ? "pluginPassingInCoveredWhy" : "pluginPassingCoveredWhy")}
            </p>
          </Choice>
        )}
        <Choice
          word="leftOut"
          chosen={word}
          onChoose={setWord}
          label={t(toFile(toward) ? "pluginPassingOutLeftOut" : "pluginPassingLeftOut")}
        >
          <p className="text-[11.5px] text-soft">{leftOutWhy(toward, name)}</p>
        </Choice>
        {words.includes("asIs") && (
          <Choice
            word="asIs"
            chosen={word}
            onChoose={setWord}
            label={t(toFile(toward) ? "pluginPassingOutAsIs" : "pluginPassingAsIs")}
          >
            <Readers passing={passing} keys={keys} end={end} />
          </Choice>
        )}
      </fieldset>
      {whole && !words.includes("asIs") && (
        <p className="mt-3 text-[11.5px] text-soft">
          {fill("pluginPassingNeeds", name, t("pluginCanSecretsPass"))}
        </p>
      )}
      <label
        className={`mt-4 flex items-start gap-2 text-[12.5px] leading-relaxed ${once ? "text-faint" : "text-ink"}`}
      >
        <input
          type="checkbox"
          className="mt-[3px]"
          checked={lasting && !once}
          disabled={once}
          onChange={(event) => setLasting(event.target.checked)}
        />
        <span>
          {t(nextOf(toward, from))}
          {once && <span className="block text-[11.5px]">{perCount(ONCE[toward], keys)}</span>}
        </span>
      </label>
    </Modal>
  );
}

const OWN = "[data-plugin-passing], [data-plugin-sending]";

// Tisty's own, over whatever a plugin shows. No call opens it, closes it, answers it or changes it.
export default function PluginPassing() {
  const passing = useOnScreen("pluginPassing", pluginPassing);
  // One question at a time: what is about to leave goes first.
  const sending = useSending();
  const shown = passing !== null && sending === null;
  useRestInert(shown, OWN, true);
  useChromeOver(shown, "passing");
  if (!shown) return null;
  return createPortal(
    <div data-plugin-passing className="tisty-own relative z-[90]">
      <UnderTitle value={<PluginFrom from={passing.plugin} />}>
        <Asked key={passing.ticket} passing={passing} />
      </UnderTitle>
    </div>,
    document.body,
  );
}
