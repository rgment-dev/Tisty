import type { OpenPlugin } from "../../../api/pluginOpened";
import { pluginScriptsYes, type ScriptsSheet } from "../../../api/pluginScripts";
import { askPerson, oneAtATime } from "../../asking/asking";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { type Hand, handless } from "../../kept/gesture";
import type { Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidNoTo, saidYes } from "../../kept/noes";
import { DOORS } from "../../kept/served";
import type { ScriptCalls, ScriptsKept } from "../../kept/types";

export const SCRIPTS_KEEP = "processes.keep";

const DECLINED: ScriptsKept = { answer: "declined", items: [] };

async function askedToKeep(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<ScriptsKept> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const sheet = (await called(plugin.id, SCRIPTS_KEEP, args, signal)) as ScriptsSheet;
  if (sheet.whole) return { answer: "done", items: sheet.items };
  if (saidNoTo(plugin, sheet.print)) return DECLINED;
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  let items: readonly ScriptCalls[] = [];
  const question = {
    kind: "scripts",
    plugin: plugin.name,
    from: plugin,
    scripts: sheet.scripts,
  } as const;
  const keep = async () => {
    items = await pluginScriptsYes(plugin.id, sheet.ticket);
  };
  if (!(await waiting(askPerson(question, keep, signal)))) {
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

export const scripts: Family = (plugin, hand) => {
  const [permission = "", ...beside] = DOORS[SCRIPTS_KEEP]?.any ?? [];
  return {
    [SCRIPTS_KEEP]: {
      permission,
      beside,
      patient: true,
      run: (args, signal, waiting) =>
        oneAtATime(plugin.id, () => askedToKeep(plugin, hand, args, signal, waiting)),
    },
  };
};
