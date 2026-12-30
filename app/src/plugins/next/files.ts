import type { OpenPlugin } from "../../api/pluginOpened";
import { type PlacesShown, pluginPlacedPick, pluginPlacedYes } from "../../api/pluginPlaces";
import { askPerson, oneAtATime } from "../asking";
import type { Waiting } from "../bridge";
import { type Hand, handless } from "../gesture";
import { called, LONGEST_BOUNDED_IN_RUST } from "../methods";
import { saidEnough, saidNo, saidYes } from "../noes";
import { choseOnce, pageGone } from "../placesOnce";
import { DOORS } from "../served";
import type { Family } from "./family";
import type { PlaceCard, PlacesChosen } from "./types";

export const PLACES_ASK = "places.ask";
export const FILES_READ = "files.read";

const DECLINED: PlacesChosen = { answer: "declined", items: [] };

// The plugin learns a name for each place, never where it is nor what else was there to choose.
async function askedOnce(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<PlacesChosen> {
  // Before anything is looked at, or how long that took would tell what is on the disk.
  if (!(await hand.claimToAsk())?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const shown = (await called(plugin.id, PLACES_ASK, args, signal)) as PlacesShown;
  if (shown.whole) return { answer: "done", items: shown.had };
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
        if (shown.once) choseOnce(plugin.id);
        // Its page went while this was being kept, and nobody else would let go of it.
        if (signal?.aborted) pageGone(plugin.id);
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
  return { answer: "done", items: [...shown.had, ...chosen] };
}

const openedBy = (name: string) => {
  const [permission = "", ...beside] = DOORS[name]?.any ?? [];
  return { permission, beside };
};

// Turning a large file into words, or a stopped disk waking up, takes longer than a call that only looks.
const READ_WITHIN_MS = 60_000;

export const files: Family = (plugin, hand) => ({
  [PLACES_ASK]: {
    ...openedBy(PLACES_ASK),
    patient: true,
    run: (args, signal, waiting) =>
      oneAtATime(plugin.id, () => askedOnce(plugin, hand, args, signal, waiting)),
  },
  [FILES_READ]: {
    ...openedBy(FILES_READ),
    waits: true,
    longestAnswer: LONGEST_BOUNDED_IN_RUST,
    within: READ_WITHIN_MS,
    run: (args, signal) => called(plugin.id, FILES_READ, args, signal),
  },
});
