import type { OpenPlugin } from "../api/pluginOpened";
import { importsAgents } from "./agentsImporting";
import { marksHooks } from "./agentsMarking";
import { writesAgents, writesHooks } from "./agentsProposing";
import { syncsAgents } from "./agentsSyncing";
import { settlesChanges } from "./changesAsking";
import { settlesDrafts } from "./draftsAsking";
import type { Hand } from "./kept/gesture";
import type { Methods } from "./kept/method";
import { asksTargets } from "./linkedAsking";
import { proposes } from "./linkedProposing";
import { nextMethods } from "./next";
import { notices } from "./noticing";
import { copies, opens } from "./opening";
import { runs } from "./processAsking";
import { rounds } from "./rounds";
import { saves } from "./saving";

/** What a page of a plugin that fills the window may ask for, besides what it reads. */
export const pageMethods = (owner: OpenPlugin, here: () => boolean, hand: Hand): Methods => ({
  ...opens(owner.id, here, hand),
  ...copies(owner.id, here, hand),
  ...saves(owner.id, here, hand, () => owner.name),
  ...asksTargets(owner, hand),
  ...proposes(owner, hand),
  ...settlesChanges(owner, hand),
  ...writesAgents(owner, hand),
  ...writesHooks(owner, hand),
  ...marksHooks(owner, hand),
  ...settlesDrafts(owner, hand),
  ...importsAgents(owner, hand),
  ...syncsAgents(owner, hand),
  ...runs(owner, hand),
  ...rounds(owner.id, here),
  ...notices(owner.id),
  ...nextMethods(owner, hand, here),
});
