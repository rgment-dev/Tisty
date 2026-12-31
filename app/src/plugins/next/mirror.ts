import { namesOfTypes } from "../../anyDocumentType";
import { type MirrorShown, type MirrorsShown, pluginMirroredYes } from "../../api/pluginMirrors";
import type { OpenPlugin } from "../../api/pluginOpened";
import { askPerson, oneAtATime } from "../asking";
import { BridgeRefusal, type Waiting } from "../bridge";
import { type Hand, handless } from "../gesture";
import { called } from "../methods";
import { saidEnough, saidNo, saidYes } from "../noes";
import { DOORS } from "../served";
import type { Family } from "./family";
import type { MirrorsSet } from "./types";

export const MIRROR_SET = "mirror.set";

const DECLINED: MirrorsSet = { answer: "declined", mirrors: [], changes: [], more: false };

// What stopped a yes, as the plugin hears it.
const STOPPED = {
  mirrorsChanged: "changed",
  mirrorsFull: "full",
  mirrorsHalf: "failed",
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

async function askedOnce(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<MirrorsSet> {
  if (!(await hand.claimToAsk())?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const told = (await called(plugin.id, MIRROR_SET, args, signal)) as MirrorsShown;
  if (told.done) return told.done;
  const shown = { ...told, mirrors: await Promise.all(told.mirrors.map(named)) };
  let set: MirrorsSet = DECLINED;
  let stopped: keyof typeof STOPPED | undefined;
  const marked = await waiting(
    askPerson(
      { kind: "mirrors", plugin: plugin.name, from: plugin, shown },
      async (marked) => {
        try {
          const lands = marked.map((folder) => folder || null);
          set = await pluginMirroredYes(plugin.id, shown.sheet, lands);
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
    return DECLINED;
  }
  saidYes(plugin);
  hand.agreed();
  return set;
}

export const mirror: Family = (plugin, hand) => {
  const [permission = "", ...beside] = DOORS[MIRROR_SET]?.any ?? [];
  return {
    [MIRROR_SET]: {
      permission,
      beside,
      patient: true,
      run: async (args, signal, waiting) => {
        if (onlyTries(args)) {
          const shown = (await called(plugin.id, MIRROR_SET, args, signal)) as MirrorsShown;
          return shown.done;
        }
        return oneAtATime(plugin.id, () => askedOnce(plugin, hand, args, signal, waiting));
      },
    },
  };
};
