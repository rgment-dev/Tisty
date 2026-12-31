import type { AgentLeaning, Answered } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import {
  type AgentChange,
  type ChangeSaid,
  NotRegistered,
  settleChange,
} from "../../changeSettling";
import { called } from "../kept/called";
import { type Hand, handless } from "../kept/gesture";
import type { Methods, Waiting } from "../kept/method";
import { saidEnough, saidNo, saidYes } from "../kept/noes";
import { askPerson, oneAtATime } from "./asking";

export const CHANGE_METHOD = "agents.resolveChange";

const leaningOf = (args: unknown): AgentLeaning | null =>
  (args as { leaning?: AgentLeaning } | null)?.leaning ?? null;

// Rust hands the words to the window alone: the plugin learns whether they were approved, never which button it was.
async function resolved(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal: AbortSignal | undefined,
  waiting: Waiting,
): Promise<Answered> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  if (saidEnough(plugin)) return { answer: "declined" };
  const change = (await called(plugin.id, CHANGE_METHOD, args, signal)) as AgentChange;
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  let approved = false;
  let failed = false;
  const act = async ([said]: readonly string[]) => {
    failed = false;
    try {
      await settleChange(change, said as ChangeSaid);
      approved = said !== "discard";
    } catch (problem) {
      approved = problem instanceof NotRegistered;
      failed = !approved;
      throw problem;
    }
  };
  const asked = { kind: "change", plugin: plugin.name, from: plugin, change } as const;
  const settled = await waiting(askPerson({ ...asked, leaning: leaningOf(args) }, act, signal));
  if (approved) {
    saidYes(plugin);
    hand.agreed();
    return { answer: "done" };
  }
  if (settled) {
    saidYes(plugin);
    return { answer: "declined" };
  }
  if (!signal?.aborted) {
    // Closed for later: the same change opens again the next time they press it.
    saidNo(plugin, []);
    hand.refused();
  }
  return { answer: failed ? "failed" : "declined" };
}

export const settlesChanges = (plugin: OpenPlugin, hand: Hand): Methods => ({
  [CHANGE_METHOD]: {
    permission: "agents.resolve",
    patient: true,
    run: (args, signal, waiting = (asked) => asked) =>
      oneAtATime(plugin.id, () => resolved(plugin, hand, args, signal, waiting)),
  },
});
