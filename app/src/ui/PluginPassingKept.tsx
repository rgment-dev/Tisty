import { useEffect, useState } from "react";
import type { Kept } from "../api/pluginKeeping";
import { type PassingKept, type PassingWord, pluginPassingKept } from "../api/pluginPassing";
import { t, type Word } from "../locales";
import { Group, mild } from "./Rows";
import { plainToSee } from "./unseen";

const SAID: Readonly<Record<PassingWord, Word>> = {
  covered: "pluginPassingKeptCovered",
  leftOut: "pluginPassingKeptLeftOut",
  asIs: "pluginPassingKeptAsIs",
};

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onTake: (place: string) => void;
}

/** What the person said to do with the passwords found in each place one plugin reads, each with its way back. */
export default function PluginPassingKept({ id, kept, working, onTake }: Props) {
  const [all, setAll] = useState<readonly PassingKept[] | null>([]);
  useEffect(() => {
    let here = true;
    pluginPassingKept(id)
      .then((said) => here && setAll(said ?? []))
      .catch(() => here && setAll(null));
    return () => {
      here = false;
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
        {all.map(({ place, title, word }) => {
          const named = title ? plainToSee(title) : t("pluginPassingAttached");
          return (
            <li
              key={place}
              className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
            >
              <span className="min-w-0 flex-1 text-ink [overflow-wrap:anywhere]">
                {named}
                <span className={`block ${word === "asIs" ? "text-hue-amber" : "text-soft"}`}>
                  {t(SAID[word])}
                </span>
              </span>
              <button
                type="button"
                aria-label={`${t("pluginApprovedTake")}: ${named}`}
                onClick={() => onTake(place)}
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
