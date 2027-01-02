import type { AgentsState } from "tisty-api";
import { type TistySkills, tistySkills } from "../../../agentsSync";
import { type Agent, type Wired, watchedAgents, wiringKnown } from "../../../core";
import { needOf } from "../../../wiredHooks";
import { refused } from "../../kept/refusal";
import type { SettingsCheckArgs } from "../../kept/types";

type Own = AgentsState["own"];

const runs = ({ hooks }: Wired) => !!(hooks?.on || hooks?.plugged);

/** How the skills and the hooks of Tisty stand, as one dot says it; null when there are none to speak of. */
export const ownStands = (
  agent: Agent | null,
  agents: readonly Wired[],
  skills: TistySkills | null,
): Own => {
  if (agents.some((one) => !one.place && needOf(one))) return "asks";
  const hooked = agents.filter((one) => one.wired && !one.astray && !one.place && one.hooks);
  const taught = !!skills?.skills.length && (skills.on || skills.landing.length > 0);
  if (!taught && hooked.length === 0) return null;
  const hooksRun = agent?.hooks !== false && hooked.some(runs);
  return (taught && skills.on) || hooksRun ? "on" : "off";
};

type Kept = <T>(asked: Promise<T>, otherwise: T) => Promise<T>;

const softly: Kept = (asked, otherwise) => asked.catch(() => otherwise);

// A plugin asks with nobody looking, so this is the look that never opens the records of an assistant's plugins.
const standsHere = async (kept: Kept): Promise<Own> => {
  const [watched, skills] = await Promise.all([
    kept(watchedAgents(), null),
    kept(tistySkills(), null),
  ]);
  const agents = watched?.seen ?? (await kept(wiringKnown(), []));
  return ownStands(watched?.agent ?? null, agents, skills);
};

export const withOwn = async (value: unknown): Promise<unknown> => ({
  ...(value as AgentsState),
  own: await standsHere(softly),
});

/** What cannot be read is refused, for null says there is nothing to turn on. */
export const withAgents = async (
  value: unknown,
  { section }: SettingsCheckArgs,
): Promise<unknown> =>
  section === "agents" ? { state: await standsHere((asked) => asked).catch(refused) } : value;
