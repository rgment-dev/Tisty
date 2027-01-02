import { namesOfTypes } from "../../../anyDocumentType";
import {
  type MirrorShown,
  type MirrorsShown,
  type MirrorUndone,
  pluginMirroredYes,
  pluginUndoneYes,
} from "../../../api/pluginMirrors";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { type Asked, askPerson, oneAtATime } from "../../asking/asking";
import { DOORS } from "../../kept/api";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { type Hand, handless } from "../../kept/gesture";
import type { Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidYes } from "../../kept/noes";
import { BridgeRefusal } from "../../kept/refusal";
import type { MirrorsSet, Settled } from "../../kept/types";

export const MIRROR_SET = "mirror.set";
export const MIRROR_DROP = "mirror.drop";

const DECLINED: MirrorsSet = { answer: "declined", mirrors: [], changes: [], more: false };

const KEPT: Settled = { answer: "declined", things: [], print: null, review: null };

// What stopped a yes, as the plugin hears it.
const STOPPED = {
  mirrorsBusy: "busy",
  mirrorsChanged: "changed",
  undoneChanged: "changed",
  undoneHalf: "failed",
  mirrorsFull: "full",
  mirrorsHalf: "failed",
  stopped: "changed",
  unwritable: "failed",
} as const;

const stops = (code: unknown): code is keyof typeof STOPPED =>
  typeof code === "string" && code in STOPPED;

const onlyTries = (args: unknown) => (args as { try?: unknown } | null)?.try === true;

const codeOf = (problem: unknown) => (problem as { code?: unknown } | undefined)?.code;

const named = async (one: MirrorShown): Promise<MirrorShown> => ({
  ...one,
  of: { ...one.of, kinds: await namesOfTypes(one.of.kinds) },
});

/** One question about the mirrors of a plugin, and how it ends for whoever asked. */
interface Asks<T, S> {
  readonly name: string;
  readonly declined: T;
  /** What the plugin is told with nothing to ask. */
  done(told: S): T | null;
  asked(told: S): Promise<Asked>;
  yes(told: S, marked: readonly string[]): Promise<T>;
}

const setting = (plugin: OpenPlugin): Asks<MirrorsSet, MirrorsShown> => ({
  name: MIRROR_SET,
  declined: DECLINED,
  done: (told) => told.done,
  asked: async (told) => {
    const shown = { ...told, mirrors: await Promise.all(told.mirrors.map(named)) };
    return { kind: "mirrors", plugin: plugin.name, from: plugin, shown };
  },
  yes: (told, marked) =>
    pluginMirroredYes(
      plugin.id,
      told.sheet,
      marked.map((folder) => folder || null),
    ),
});

const undoing = (plugin: OpenPlugin): Asks<Settled, MirrorUndone> => ({
  name: MIRROR_DROP,
  declined: KEPT,
  done: () => null,
  asked: async (shown) => ({ kind: "undone", plugin: plugin.name, from: plugin, shown }),
  yes: (told) => pluginUndoneYes(plugin.id, told.sheet),
});

async function askedOnce<T, S>(
  plugin: OpenPlugin,
  hand: Hand,
  asks: Asks<T, S>,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<T> {
  const claim = await hand.claimToAsk();
  if (!claim?.()) throw handless();
  if (saidEnough(plugin)) return asks.declined;
  const told = (await called(plugin.id, asks.name, args, signal)) as S;
  const done = asks.done(told);
  if (done) {
    claim.back();
    return done;
  }
  const asked = await asks.asked(told);
  let said = asks.declined;
  let stopped: keyof typeof STOPPED | undefined;
  const marked = await waiting(
    askPerson(
      asked,
      async (marked) => {
        try {
          said = await asks.yes(told, marked);
        } catch (problem) {
          const code = codeOf(problem);
          if (stops(code)) stopped = code;
          throw problem;
        }
      },
      signal,
    ),
  );
  if (!marked) {
    if (!signal?.aborted) {
      saidNo(plugin, [], stopped !== undefined);
      hand.refused();
    }
    if (stopped) throw new BridgeRefusal(STOPPED[stopped]);
    return asks.declined;
  }
  saidYes(plugin);
  hand.agreed();
  return said;
}

export const mirror: Family = (plugin, hand) => {
  const opens = (name: string) => {
    const [permission = "", ...beside] = DOORS[name]?.any ?? [];
    return { permission, beside };
  };
  return {
    [MIRROR_DROP]: {
      ...opens(MIRROR_DROP),
      patient: true,
      run: (args, signal, waiting) =>
        oneAtATime(plugin.id, () =>
          askedOnce(plugin, hand, undoing(plugin), args, signal, waiting),
        ),
    },
    [MIRROR_SET]: {
      ...opens(MIRROR_SET),
      patient: true,
      run: async (args, signal, waiting) => {
        if (onlyTries(args)) {
          const shown = (await called(plugin.id, MIRROR_SET, args, signal)) as MirrorsShown;
          return shown.done;
        }
        return oneAtATime(plugin.id, () =>
          askedOnce(plugin, hand, setting(plugin), args, signal, waiting),
        );
      },
    },
  };
};
