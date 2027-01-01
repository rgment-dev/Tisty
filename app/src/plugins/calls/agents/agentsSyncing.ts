import type { Answer } from "tisty-api";
import {
  AGENTS_CHANGED,
  type AgentsState,
  agentsBrought,
  agentsLit,
  agentsRound,
  agentsState,
  agentsTurn,
  type Rounded,
} from "../../../agentsSync";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { askPerson, oneAtATime } from "../../asking/asking";
import { called } from "../../kept/called";
import { type Hand, handless } from "../../kept/gesture";
import type { Methods, Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidYes } from "../../kept/noes";
import { BridgeRefusal } from "../../kept/refusal";

export const SYNC_METHOD = "agents.runSync";
export const TURN_METHOD = "agents.setSync";

interface Ended {
  readonly answer: Answer;
}

const DONE: Ended = { answer: "done" };
const DECLINED: Ended = { answer: "declined" };
const FAILED: Ended = { answer: "failed" };

const failed = (): never => {
  throw new BridgeRefusal("failed");
};

const waits = ({ both, loose, unled }: Rounded): boolean =>
  both.length > 0 || (loose ?? []).some((one) => !one.stayed) || (unled ?? []).length > 0;

type Shows = (brought: (made: number) => void) => Promise<unknown>;

async function firstTime(plugin: OpenPlugin, hand: Hand, shows: Shows, signal?: AbortSignal) {
  if (saidEnough(plugin)) return DECLINED;
  let broke = false;
  await shows((made) => {
    broke = made === 0;
  });
  // What they brought stays, however the dialog closed: the sync alone is what was asked for.
  if (agentsLit(await agentsState().catch(failed))) {
    saidYes(plugin);
    hand.agreed();
    return DONE;
  }
  if (!signal?.aborted) {
    saidNo(plugin, []);
    hand.refused();
  }
  return broke ? FAILED : DECLINED;
}

const asks =
  (plugin: OpenPlugin, waiting: Waiting, signal?: AbortSignal): Shows =>
  (brought) => {
    const asked = { kind: "sync", plugin: plugin.name, from: plugin, brought } as const;
    return waiting(askPerson(asked, async () => undefined, signal));
  };

const agreed = ({ folder, consented }: AgentsState): boolean => !!folder && consented;

async function synced(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal: AbortSignal | undefined,
  waiting: Waiting,
): Promise<Ended> {
  const claim = await hand.claimToAsk();
  if (!claim) throw handless();
  await called(plugin.id, SYNC_METHOD, args, signal);
  const state = await agentsState().catch(failed);
  // A command may have ended while Rust looked, or the gesture gone to another call.
  if (!claim()) throw handless();
  const shows = asks(plugin, waiting, signal);
  if (!agreed(state)) return firstTime(plugin, hand, shows, signal);
  const round = await agentsRound().catch(failed);
  agentsBrought();
  // What could be written already is: a dialog that finds no room leaves the rest waiting, as closing it does.
  if (waits(round) && !saidEnough(plugin)) await shows(() => undefined).catch(() => undefined);
  return DONE;
}

async function turned(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal: AbortSignal | undefined,
  waiting: Waiting,
): Promise<Ended> {
  const claim = await hand.claim();
  if (!claim) throw handless();
  await called(plugin.id, TURN_METHOD, args, signal);
  const { on, agent } = args as { on: boolean; agent?: string };
  const isOn = (state: AgentsState) =>
    agent ? state.assistants.find((one) => one.id === agent)?.on : state.allOn;
  const state = await agentsState().catch(failed);
  if (!claim()) throw handless();
  // With what was said unread nobody knows whether it is off, so turning it off is always written down.
  const unsure = !on && state.unread;
  if (!agreed(state) && !unsure) {
    if (!on) return DONE;
    const first = await firstTime(plugin, hand, asks(plugin, waiting, signal), signal);
    if (first !== DONE || isOn(await agentsState().catch(failed))) return first;
  } else if (!unsure && isOn(state) === on && (state.allOn || !agent)) return DONE;
  // With the whole folder paused each assistant reads as off, so the one asked for is written down all the same.
  await agentsTurn(agent ?? null, on).catch(failed);
  if (on) agentsBrought();
  else window.dispatchEvent(new Event(AGENTS_CHANGED));
  return DONE;
}

export const syncsAgents = (plugin: OpenPlugin, hand: Hand): Methods => ({
  [SYNC_METHOD]: {
    permission: "agents.write",
    patient: true,
    run: (args, signal, waiting = (asked) => asked) =>
      oneAtATime(plugin.id, () => synced(plugin, hand, args, signal, waiting)),
  },
  [TURN_METHOD]: {
    permission: "agents.write",
    patient: true,
    run: (args, signal, waiting = (asked) => asked) =>
      oneAtATime(plugin.id, () => turned(plugin, hand, args, signal, waiting)),
  },
});
