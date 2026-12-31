import { useEffect, useState } from "react";
import type { Kept } from "../api/pluginKeeping";
import { type PlaceSeen, pluginPlaced } from "../api/pluginPlaces";
import { t } from "../locales";
import PlaceSaid from "./PlaceSaid";
import { placeEndingsSaid, placeStateSaid, placeUsesGiven } from "./placeWords";
import { Group, mild } from "./Rows";

interface Props {
  readonly id: string;
  readonly kept: Kept;
  readonly working: boolean;
  readonly onTake: (place: string) => void;
}

/** The folders and files the person chose for one plugin on this computer, each with its way back. */
export default function PluginPlaced({ id, kept, working, onTake }: Props) {
  const [all, setAll] = useState<readonly PlaceSeen[] | null>([]);
  useEffect(() => {
    let here = true;
    pluginPlaced(id)
      .then((said) => here && setAll(said ?? []))
      .catch(() => here && setAll(null));
    return () => {
      here = false;
    };
  }, [id, kept]);

  if (all === null)
    return (
      <p role="alert" className="mt-3 text-[11.5px] text-urgent">
        {t("pluginPlacedTrouble")}
      </p>
    );
  if (all.length === 0) return null;
  return (
    <>
      <Group as="h4" label={t("pluginPlaced")} />
      <ul data-placed>
        {all.map((one) => {
          const state = placeStateSaid(one.state);
          const endings = placeEndingsSaid(one.endings);
          return (
            <li
              key={one.place}
              className="flex items-start gap-3 border-b border-hair py-2 text-[11.5px]"
            >
              <span className="min-w-0 flex-1">
                <PlaceSaid title={one.title} at={one.at} />
                <span className="block text-soft">{placeUsesGiven(one.uses)}</span>
                {endings && <span className="block text-soft">{endings}</span>}
                {state && <span className="block text-faint">{state}</span>}
              </span>
              <button
                type="button"
                aria-label={`${t("pluginApprovedTake")}: ${one.at}`}
                onClick={() => onTake(one.place)}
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
