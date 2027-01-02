import { type AsideDone, type AsideShown, pluginAsideYes } from "../../../api/pluginAside";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { askPerson, oneAtATime } from "../../asking/asking";
import { DOORS } from "../../kept/api";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { type Hand, handless } from "../../kept/gesture";
import type { Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidNoTo, saidYes } from "../../kept/noes";
import { BridgeRefusal } from "../../kept/refusal";
import type { FileSetAside, Settled } from "../../kept/types";

export const FILES_SET_ASIDE = "files.setAside";
export const FILES_PUT_BACK = "files.putBack";
export const FILES_FORGET_ASIDE = "files.forgetAside";

const KEPT: FileSetAside = { answer: "declined", aside: null };
const LEFT: Settled = { answer: "declined", things: [], print: null, review: null };

const DECLINED = {
  [FILES_SET_ASIDE]: KEPT,
  [FILES_PUT_BACK]: LEFT,
  [FILES_FORGET_ASIDE]: LEFT,
} as const;

// What stopped a yes, as the plugin hears it.
const STOPPED = {
  pieceChanged: "changed",
  pieceFull: "full",
  pieceAway: "missing",
  pieceUnfit: "unfit",
  pieceUnwritten: "failed",
  stopped: "changed",
} as const;

// The contract of letting one go has no `changed` to say that the plugin is no longer what it was.
const stops = (name: keyof typeof DECLINED, code: unknown): code is keyof typeof STOPPED =>
  typeof code === "string" &&
  code in STOPPED &&
  !(name === FILES_FORGET_ASIDE && code === "stopped");

async function askedOnce(
  plugin: OpenPlugin,
  hand: Hand,
  name: keyof typeof DECLINED,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<AsideDone> {
  // Before the file is looked at, or how long that took would tell what it says.
  if (!(await hand.claimToAsk())?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED[name];
  const shown = (await called(plugin.id, name, args, signal)) as AsideShown;
  if (shown.done) return shown.done;
  if (!shown.looked) throw new BridgeRefusal("failed");
  const { print, ...looked } = shown.looked;
  if (saidNoTo(plugin, print)) return DECLINED[name];
  let done: AsideDone = DECLINED[name];
  let stopped: keyof typeof STOPPED | undefined;
  const marked = await waiting(
    askPerson(
      { ...looked, kind: "write", plugin: plugin.name, from: plugin },
      async () => {
        try {
          done = await pluginAsideYes(plugin.id, shown.sheet);
        } catch (problem) {
          const { code } = (problem ?? {}) as { code?: unknown };
          if (stops(name, code)) stopped = code;
          throw problem;
        }
      },
      signal,
    ),
  );
  if (!marked) {
    if (!signal?.aborted) {
      saidNo(plugin, print, stopped !== undefined);
      hand.refused();
    }
    if (stopped) throw new BridgeRefusal(STOPPED[stopped]);
    return DECLINED[name];
  }
  saidYes(plugin);
  hand.agreed();
  return done;
}

export const aside: Family = (plugin, hand) => {
  const asks = (name: keyof typeof DECLINED) => {
    const [permission = "", ...beside] = DOORS[name]?.any ?? [];
    return {
      permission,
      beside,
      patient: true as const,
      run: (args: unknown, signal?: AbortSignal, waiting?: Waiting) =>
        oneAtATime(plugin.id, () => askedOnce(plugin, hand, name, args, signal, waiting)),
    };
  };
  return {
    [FILES_SET_ASIDE]: asks(FILES_SET_ASIDE),
    [FILES_PUT_BACK]: asks(FILES_PUT_BACK),
    [FILES_FORGET_ASIDE]: asks(FILES_FORGET_ASIDE),
  };
};
