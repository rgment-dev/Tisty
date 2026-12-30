import type { OpenPlugin } from "../../api/pluginOpened";
import { TalkNotOpened, talkLook, talkYes } from "../../api/talkOpening";
import { askPerson } from "../asking";
import type { Waiting } from "../bridge";
import { type Hand, handless } from "../gesture";
import { refused } from "../methods";
import { saidEnough, saidNo, saidYes } from "../noes";
import type { TalkOpened } from "./types";

const DECLINED: TalkOpened = { answer: "declined", talk: null };

/** The plugin learns that it opened, never where the agent works nor which others the person has. */
export async function opensTalk(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal: AbortSignal | undefined,
  waiting: Waiting,
): Promise<TalkOpened> {
  // Before anything is looked at, or how long that took would tell which programs are here.
  if (!(await hand.claimToAsk())?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const shown = await talkLook(plugin.id, args).catch(refused);
  let opened: TalkOpened | undefined;
  let failed: unknown;
  const said = await waiting(
    askPerson(
      { kind: "talk", plugin: plugin.name, from: plugin, shown },
      async ([agent = "", folder]) => {
        try {
          opened = await talkYes(plugin.id, shown.ticket, agent, folder ?? null);
        } catch (problem) {
          failed = problem instanceof TalkNotOpened ? problem.refusal : problem;
          throw problem;
        }
      },
      signal,
    ),
  );
  if (said && opened) {
    saidYes(plugin);
    hand.agreed();
    return opened;
  }
  if (failed !== undefined) return refused(failed);
  if (!signal?.aborted) {
    saidNo(plugin, []);
    hand.refused();
  }
  return DECLINED;
}
