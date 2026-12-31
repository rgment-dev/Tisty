import { useEffect } from "react";
import { onTold } from "../../../api/events";
import { pluginPlacesHeard } from "../../../api/pluginPlaces";
import type { PlacesChangedArgs } from "../../kept/types";
import { type Pages, tells } from "../../next/telling";

export const CHANGED_METHOD = "places.changed";

/** Tells the page of a plugin, opened out of sight when it is not, in which of its folders something changed. */
export function useNoticing({ hold, placed }: Pages) {
  useEffect(() => {
    const heard = onTold("pluginPlaces", ({ payload: { ticket, plugin, places } }) => {
      const each = places.map((place): PlacesChangedArgs => ({ place }));
      void tells({ hold, placed }, plugin, CHANGED_METHOD, each)
        .catch(() => ({ many: 0, silent: false }))
        .then(({ many, silent }) =>
          pluginPlacesHeard(ticket, places.slice(0, many), silent ? places[many] : undefined),
        )
        .catch(() => undefined);
    });
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, [hold, placed]);
}
