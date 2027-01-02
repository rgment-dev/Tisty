import type { AgentsState } from "tisty-api";
import { type TistySkills, tistySkills } from "../../../agentsSync";
import { type Agent, agentState, type Wired, wiringKnown } from "../../../core";
import { needOf } from "../../../wiredHooks";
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

const standsHere = async (): Promise<Own> => {
  const [agent, agents, skills] = await Promise.all([
    agentState().catch(() => null),
    wiringKnown().catch((): Wired[] => []),
    tistySkills().catch(() => null),
  ]);
  return ownStands(agent, agents, skills);
};

export const withOwn = async (value: unknown): Promise<unknown> => ({
  ...(value as AgentsState),
  own: await standsHere(),
});

export const withAgents = async (
  value: unknown,
  { section }: SettingsCheckArgs,
): Promise<unknown> => (section === "agents" ? { state: await standsHere() } : value);
