// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { AgentMade } from "./agentCards";
import type { AgentMethods } from "./agentMethods";
import type { AppMethods } from "./appMethods";
import type {
  AgentsCreateSkillArgs,
  LinkedAskArgs,
  LinkedGetArgs,
  LinkedProposeArgs,
} from "./args";
import type { HistoryMethods } from "./historyMethods";
import type { OutsideMethods } from "./outsideMethods";
import type { BlockHoldArgs, SheetHoldArgs } from "./pageArgs";
import type { PageMethods } from "./pageMethods";
import type { LinkedApproved, LinkedChanged, LinkedText } from "./shapes";
import type { WorkspaceMethods } from "./workspaceMethods";

export type { PluginMethods } from "./pluginMethods";
export type { RefusalData } from "./refusals";

export interface TistyMethods
  extends AgentMethods,
    WorkspaceMethods,
    PageMethods,
    OutsideMethods,
    HistoryMethods,
    AppMethods {}

/** How a plugin calls Tisty: what something newer takes the place of is marked, and keeps working in every Tisty 1. */
export interface TistyCall {
  /** @deprecated Since 1.1: use docs.create, with the header of the skill in its text. */
  (method: "agents.createSkill", args: AgentsCreateSkillArgs): Promise<AgentMade>;
  /** @deprecated Since 1.1: use drafts.hold, with whenClosed as ask, and drafts.drop. */
  (method: "block.hold", args: BlockHoldArgs): Promise<null>;
  /** @deprecated Since 1.1: use places.ask. */
  (method: "linked.ask", args: LinkedAskArgs): Promise<LinkedApproved>;
  /**
   * @deprecated Since 1.1: use files.read, and secrets.pass for the passwords and keys it covers.
   */
  (method: "linked.get", args: LinkedGetArgs): Promise<LinkedText>;
  /** @deprecated Since 1.1: use mirror.set to write, and mirror.drop with remove to take away. */
  (method: "linked.propose", args: LinkedProposeArgs): Promise<LinkedChanged>;
  /** @deprecated Since 1.1: use drafts.hold and drafts.drop. */
  (method: "sheet.hold", args: SheetHoldArgs): Promise<null>;
  <M extends keyof TistyMethods>(
    method: M,
    args: TistyMethods[M]["args"],
  ): Promise<TistyMethods[M]["value"]>;
}
