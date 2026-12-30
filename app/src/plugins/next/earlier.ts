import { type EarlierSheet, pluginEarlierYes } from "../../api/pluginEarlier";
import type { OpenPlugin } from "../../api/pluginOpened";
import { askPerson, LeftOut, oneAtATime } from "../asking";
import { BridgeRefusal, type Waiting } from "../bridge";
import { type Hand, handless } from "../gesture";
import { called } from "../methods";
import { saidEnough, saidNo, saidNoTo, saidYes } from "../noes";
import { DOORS } from "../served";
import type { Family } from "./family";
import type { EarlierDropped } from "./types";

export const EARLIER_DROP = "processes.dropEarlier";

const DECLINED: EarlierDropped = { answer: "declined", items: [] };

const codeOf = (problem: unknown) => (problem as { code?: unknown } | undefined)?.code;

async function askedToDrop(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<EarlierDropped> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const sheet = (await called(plugin.id, EARLIER_DROP, args, signal)) as EarlierSheet;
  if (saidNoTo(plugin, sheet.print)) return DECLINED;
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  let items: EarlierDropped["items"] | undefined;
  let changed = false;
  const question = {
    kind: "earlier",
    plugin: plugin.name,
    from: plugin,
    replaced: sheet.replaced,
    scripts: sheet.scripts,
  } as const;
  const drop = async () => {
    const done = await pluginEarlierYes(plugin.id, sheet.ticket).catch((problem) => {
      changed = codeOf(problem) === "earlierChanged";
      throw problem;
    });
    items = done.items;
    if (done.left.length > 0) throw new LeftOut(done.left);
  };
  await waiting(askPerson(question, drop, signal));
  if (changed) throw new BridgeRefusal("changed");
  if (!items) {
    if (!signal?.aborted) {
      saidNo(plugin, sheet.print);
      hand.refused();
    }
    return DECLINED;
  }
  saidYes(plugin);
  hand.agreed();
  return { answer: "done", items };
}

export const earlier: Family = (plugin, hand) => {
  const [permission = "", ...beside] = DOORS[EARLIER_DROP]?.any ?? [];
  return {
    [EARLIER_DROP]: {
      permission,
      beside,
      patient: true,
      run: (args, signal, waiting) =>
        oneAtATime(plugin.id, () => askedToDrop(plugin, hand, args, signal, waiting)),
    },
  };
};
