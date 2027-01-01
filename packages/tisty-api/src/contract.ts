// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { AgentMethods } from "./agentMethods";
import type { AppMethods } from "./appMethods";
import type { OutsideMethods } from "./outsideMethods";
import type { PageMethods } from "./pageMethods";
import type { WorkspaceMethods } from "./workspaceMethods";

export type { PluginMethods } from "./pluginMethods";
export type { RefusalData } from "./refusals";

export interface TistyMethods
  extends AgentMethods,
    WorkspaceMethods,
    PageMethods,
    OutsideMethods,
    AppMethods {}

/** How a plugin calls Tisty: what goes away in the next major version is marked, with what to use. */
export interface TistyCall {
  <M extends keyof TistyMethods>(
    method: M,
    args: TistyMethods[M]["args"],
  ): Promise<TistyMethods[M]["value"]>;
}
