import type { Answer } from "tisty-api";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { askPerson, oneAtATime } from "../../asking/asking";
import { called } from "../../kept/called";
import { type Hand, handless } from "../../kept/gesture";
import type { Methods, Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidYes } from "../../kept/noes";
import { looksAgain } from "./agentsSeen";

export const IMPORT_METHOD = "agents.openImport";

interface Ended {
  readonly answer: Answer;
  readonly brought: number;
}

const DECLINED: Ended = { answer: "declined", brought: 0 };

async function imported(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal: AbortSignal | undefined,
  waiting: Waiting,
): Promise<Ended> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  await called(plugin.id, IMPORT_METHOD, args, signal);
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  const again = (args as { again?: boolean | null } | undefined)?.again === true;
  if (again) looksAgain();
  let many = 0;
  let tried = false;
  let nothing = false;
  const asked = {
    kind: "import",
    plugin: plugin.name,
    from: plugin,
    again,
    brought: (more: number) => {
      tried = true;
      many += more;
    },
    nothing: () => {
      nothing = true;
    },
  } as const;
  await waiting(askPerson(asked, async () => undefined, signal));
  // What came in stays in, however the dialog closed.
  if (many > 0) {
    saidYes(plugin);
    hand.agreed();
    return { answer: "done", brought: many };
  }
  // Closing a dialog with nothing to bring is no answer of theirs.
  if (!signal?.aborted && !nothing) {
    saidNo(plugin, []);
    hand.refused();
  }
  return tried ? { ...DECLINED, answer: "failed" } : DECLINED;
}

export const importsAgents = (plugin: OpenPlugin, hand: Hand): Methods => ({
  [IMPORT_METHOD]: {
    permission: "agents.import",
    patient: true,
    run: (args, signal, waiting = (asked) => asked) =>
      oneAtATime(plugin.id, () => imported(plugin, hand, args, signal, waiting)),
  },
});
