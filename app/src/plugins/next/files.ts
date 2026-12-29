import type { OpenPlugin } from "../../api/pluginOpened";
import { type PlacesShown, pluginPlacedPick, pluginPlacedYes } from "../../api/pluginPlaces";
import { askPerson, oneAtATime } from "../asking";
import type { Waiting } from "../bridge";
import { type Hand, handless } from "../gesture";
import { called } from "../methods";
import { saidEnough, saidNo, saidYes } from "../noes";
import { choseOnce } from "../placesOnce";
import { DOORS } from "../served";
import type { Family } from "./family";
import type { PlaceCard, PlacesChosen } from "./types";

export const PLACES_ASK = "places.ask";

const DECLINED: PlacesChosen = { answer: "declined", items: [] };

// The plugin learns a name for each place, never where it is nor what else was there to choose.
async function askedOnce(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<PlacesChosen> {
  const claimed = hand.claimToAsk();
  const shown = (await called(plugin.id, PLACES_ASK, args, signal)) as PlacesShown;
  if (shown.had.length > 0 && shown.offers.length === 0)
    return { answer: "done", items: shown.had };
  if (!(await claimed)?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  let chosen: readonly PlaceCard[] = [];
  const marked = await waiting(
    askPerson(
      {
        kind: "places",
        plugin: plugin.name,
        from: plugin,
        shown,
        pick: () => pluginPlacedPick(plugin.id, shown.sheet),
      },
      async (tickets) => {
        chosen = await pluginPlacedYes(plugin.id, shown.sheet, tickets);
      },
      signal,
    ),
  );
  if (!marked) {
    if (!signal?.aborted) {
      saidNo(plugin, []);
      hand.refused();
    }
    return DECLINED;
  }
  saidYes(plugin);
  hand.agreed();
  if (shown.once) choseOnce(plugin.id);
  return { answer: "done", items: [...shown.had, ...chosen] };
}

export const files: Family = (plugin, hand) => {
  const [permission = "", ...beside] = DOORS[PLACES_ASK]?.any ?? [];
  return {
    [PLACES_ASK]: {
      permission,
      beside,
      patient: true,
      run: (args, signal, waiting) =>
        oneAtATime(plugin.id, () => askedOnce(plugin, hand, args, signal, waiting)),
    },
  };
};
