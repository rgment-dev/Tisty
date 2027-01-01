import { useState } from "react";
import type { Kept } from "../api/pluginKeeping";
import { pluginMirrorNotHere, pluginMirrorPlace } from "../api/pluginMirrors";
import { type PlacesShown, pluginPlacedPick, pluginPlacedYes } from "../api/pluginPlaces";
import { t } from "../locales";
import { saidPlainly } from "../refusal";
import PlacesAsking from "./PlacesAsking";
import { mild } from "./Rows";

interface Props {
  readonly id: string;
  readonly from: Kept["row"];
  readonly mirror: string;
  readonly place: string;
  readonly notHere: boolean;
  /** What to do instead, when the folder cannot be chosen from here. */
  readonly instead: string | null;
  readonly working: boolean;
  readonly onAnswered: () => void;
}

/** Where a mirror goes on this computer, while its folder is not chosen: the person chooses it, or says not here. */
export default function PluginMirrorPlace(props: Props) {
  const { id, from, mirror, place, notHere, instead, working, onAnswered } = props;
  const [shown, setShown] = useState<PlacesShown | null>(null);
  const [busy, setBusy] = useState(false);
  const [trouble, setTrouble] = useState<string>();
  const doing = <T,>(work: Promise<T>, then: (came: T) => void) => {
    setBusy(true);
    setTrouble(undefined);
    work
      .then(then)
      .catch((problem) => setTrouble(saidPlainly(problem)))
      .finally(() => setBusy(false));
  };
  const asked = shown && {
    kind: "places" as const,
    plugin: from.name,
    from,
    shown,
    pick: () => pluginPlacedPick(id, shown.sheet),
  };
  return (
    <>
      <span className={`block ${notHere ? "text-soft" : "text-ink"}`}>
        {t(notHere ? "pluginMirrorsNotHere" : "pluginMirrorsWhere")}
      </span>
      {instead && <span className="block text-soft">{instead}</span>}
      <span className="my-1 flex flex-wrap gap-2">
        {!instead && (
          <button
            type="button"
            className={mild}
            disabled={working || busy}
            onClick={() => doing(pluginMirrorPlace(id, mirror, place), setShown)}
          >
            {t("pluginMirrorsChoose")}
          </button>
        )}
        {!notHere && (
          <button
            type="button"
            className={mild}
            disabled={working || busy}
            onClick={() => doing(pluginMirrorNotHere(id, mirror, place), onAnswered)}
          >
            {t("pluginMirrorsLeaveOut")}
          </button>
        )}
      </span>
      {trouble && (
        <span role="alert" className="block text-urgent">
          {trouble}
        </span>
      )}
      {asked && (
        <PlacesAsking
          asked={asked}
          question={{
            asked,
            no: () => setShown(null),
            yes: async (tickets) => {
              await pluginPlacedYes(id, asked.shown.sheet, tickets);
              setShown(null);
              onAnswered();
            },
          }}
        />
      )}
    </>
  );
}
