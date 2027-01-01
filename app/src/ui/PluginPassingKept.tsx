import { useEffect, useState } from "react";
import { onTold } from "../api/events";
import type { Kept } from "../api/pluginKeeping";
import {
  type PassingKept,
  type PassingToward,
  type PassingWord,
  pluginPassingKept,
} from "../api/pluginPassing";
import { perCount, t, type Word } from "../locales";
import { Group, mild } from "./Rows";
import { plainToSee } from "./unseen";

const SAID: Readonly<Record<PassingToward, Readonly<Record<PassingWord, Word>>>> = {
  read: {
    covered: "pluginPassingKeptCovered",
    leftOut: "pluginPassingKeptLeftOut",
    asIs: "pluginPassingKeptAsIs",
  },
  in: {
    covered: "pluginPassingInKeptCovered",
    leftOut: "pluginPassingInKeptLeftOut",
    asIs: "pluginPassingInKeptAsIs",
  },
  marked: {
    covered: "pluginPassingMarkedKeptLeftOut",
    leftOut: "pluginPassingMarkedKeptLeftOut",
    asIs: "pluginPassingMarkedKeptAsIs",
  },
  showing: {
    covered: "pluginPassingShowingKeptLeftOut",
    leftOut: "pluginPassingShowingKeptLeftOut",
    asIs: "pluginPassingShowingKeptAsIs",
  },
  out: {
    covered: "pluginPassingOutKeptLeftOut",
    leftOut: "pluginPassingOutKeptLeftOut",
    asIs: "pluginPassingOutKeptAsIs",
  },
  shaped: {
    covered: "pluginPassingShapedKeptLeftOut",
    leftOut: "pluginPassingShapedKeptLeftOut",
    asIs: "pluginPassingShapedKeptAsIs",
  },
};
const FILES = {
  read: "pluginPassingInFiles",
  in: "pluginPassingInFiles",
  marked: "pluginPassingInFiles",
  showing: "pluginPassingInFiles",
  out: "pluginPassingOutFiles",
  shaped: "pluginPassingShapedFiles",
} as const;

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onTake: (toward: PassingToward, place: string) => void;
}

/** What the person said to do with the passwords found in each place one plugin reads, each with its way back. */
export default function PluginPassingKept({ id, kept, working, onTake }: Props) {
  const [all, setAll] = useState<readonly PassingKept[] | null>([]);
  useEffect(() => {
    let here = true;
    const look = () =>
      void pluginPassingKept(id)
        .then((said) => here && setAll(said ?? []))
        .catch(() => here && setAll(null));
    look();
    // What waits in its mirrors is asked about in another window.
    const heard = onTold("pluginMirrors", look);
    return () => {
      here = false;
      void heard.then((off) => off()).catch(() => undefined);
    };
  }, [id, kept]);

  if (all === null)
    return (
      <p role="alert" className="mt-3 text-[11.5px] text-urgent">
        {t("pluginPassingKeptTrouble")}
      </p>
    );
  if (all.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t("pluginPassingKept")} />
      <ul data-passing-kept>
        {all.map(({ toward, place, title, word, files }) => {
          const named = title ? plainToSee(title) : t("pluginPassingAttached");
          return (
            <li
              key={`${toward} ${place}`}
              className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
            >
              <span className="min-w-0 flex-1 text-ink [overflow-wrap:anywhere]">
                {named}
                {word && (
                  <span className={`block ${word === "asIs" ? "text-hue-amber" : "text-soft"}`}>
                    {t(SAID[toward][word])}
                  </span>
                )}
                {files > 0 && (
                  <span className="block text-soft">{perCount(FILES[toward], files)}</span>
                )}
              </span>
              <button
                type="button"
                aria-label={`${t("pluginApprovedTake")}: ${named}`}
                onClick={() => onTake(toward, place)}
                disabled={working}
                className={mild}
              >
                {t("pluginApprovedTake")}
              </button>
            </li>
          );
        })}
      </ul>
    </>
  );
}
