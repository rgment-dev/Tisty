import type { OpenPlugin } from "../../../api/pluginOpened";
import { type PlacesShown, pluginPlacedPick, pluginPlacedYes } from "../../../api/pluginPlaces";
import { askPerson, oneAtATime } from "../../asking/asking";
import { passing } from "../../asking/passing";
import { DOORS } from "../../kept/api";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { type Hand, handless } from "../../kept/gesture";
import { LONGEST_BOUNDED_IN_RUST, type Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidYes } from "../../kept/noes";
import { askedForOnce } from "../../kept/placesOnce";
import { BridgeRefusal, wasStopped } from "../../kept/refusal";
import type { FileRead, PlaceCard, PlacesChosen } from "../../kept/types";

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
  const claim = await hand.claimToAsk();
  if (!claim?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const shown = (await called(plugin.id, PLACES_ASK, args, signal)) as PlacesShown;
  if (shown.whole) {
    claim.back();
    return { answer: "done", items: shown.had };
  }
  // From now on its page says when it goes, so that a yes still on its way is kept for no other.
  if (shown.once) askedForOnce(plugin.id);
  let chosen: readonly PlaceCard[] = [];
  let changed = false;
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
        try {
          chosen = await pluginPlacedYes(plugin.id, shown.sheet, tickets);
        } catch (problem) {
          changed = wasStopped(problem);
          throw problem;
        }
      },
      signal,
    ),
  );
  if (!marked) {
    if (!signal?.aborted) {
      saidNo(plugin, []);
      hand.refused();
    }
    if (changed) throw new BridgeRefusal("changed");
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

// A plugin is told that this never runs out of time, and large files are read one after another. It is only an end for
// a disk that never answers.
const READ_WITHIN_MS = 600_000;

type Draws = (read: FileRead) => Promise<FileRead>;

/** `draws` finishes a preview that Rust hands over as the file itself. */
export const files =
  (draws: Draws): Family =>
  (plugin, hand) => {
    // What the person says of a password holds for whoever read it here, and no longer.
    const page = crypto.randomUUID();
    const { time, waited } = passing(plugin, READ_WITHIN_MS);
    return {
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
        ...time,
        run: (args, signal, waiting) =>
          waited(
            called(plugin.id, FILES_READ, args, signal, undefined, page).then((read) =>
              draws(read as FileRead),
            ),
            waiting,
          ),
      },
    };
  };
