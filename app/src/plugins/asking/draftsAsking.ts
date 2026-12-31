import type { AgentLeaning, AgentMade } from "tisty-api";
import type { OpenPlugin } from "../../api/pluginOpened";
import { pluginSees } from "../../api/plugins";
import { type Drafted, type DraftWhom, draftApprove, draftDiscard } from "../../draftSettling";
import { called } from "../kept/called";
import { type Hand, handless } from "../kept/gesture";
import type { Methods, Waiting } from "../kept/method";
import { saidEnough, saidNo, saidYes } from "../kept/noes";
import { askPerson, oneAtATime } from "./asking";

export const DRAFT_METHOD = "agents.resolveDraft";

const DECLINED: AgentMade = { answer: "declined", id: null };

const leaningOf = (args: unknown): AgentLeaning | null =>
  (args as { leaning?: AgentLeaning } | null)?.leaning ?? null;

const within = (plugin: string, doc: string): Promise<boolean> =>
  pluginSees("doc", doc).then(
    ({ by }) => plugin in by,
    () => false,
  );

// Rust hands the words of the draft to the window alone: the plugin learns how it ended and the id of what was made.
async function resolved(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal: AbortSignal | undefined,
  waiting: Waiting,
): Promise<AgentMade> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const draft = (await called(plugin.id, DRAFT_METHOD, args, signal)) as Drafted;
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  let made: string | null = null;
  let failed = false;
  const settle = async (whom: DraftWhom | null) => {
    failed = false;
    try {
      if (whom) made = (await draftApprove(draft, whom)).id;
      else await draftDiscard(draft);
    } catch (problem) {
      failed = true;
      throw problem;
    }
  };
  const asked = {
    kind: "draft",
    plugin: plugin.name,
    from: plugin,
    draft,
    leaning: leaningOf(args),
    settle,
  } as const;
  const settled = await waiting(askPerson(asked, async () => undefined, signal));
  if (made !== null) {
    saidYes(plugin);
    hand.agreed();
    return { answer: "done", id: (await within(plugin.id, made)) ? made : null };
  }
  if (settled) {
    saidYes(plugin);
    return DECLINED;
  }
  if (!signal?.aborted) {
    // Closed for later: the same draft opens again the next time they press it.
    saidNo(plugin, []);
    hand.refused();
  }
  return failed ? { answer: "failed", id: null } : DECLINED;
}

export const settlesDrafts = (plugin: OpenPlugin, hand: Hand): Methods => ({
  [DRAFT_METHOD]: {
    permission: "agents.write",
    patient: true,
    run: (args, signal, waiting = (asked) => asked) =>
      oneAtATime(plugin.id, () => resolved(plugin, hand, args, signal, waiting)),
  },
});
