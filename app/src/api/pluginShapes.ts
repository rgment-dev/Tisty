import { invoke } from "@tauri-apps/api/core";
import type { MirrorShapeArgs } from "../plugins/kept/types";

/** A piece of a file, on its way to the one plugin that turns it into something else. */
export interface PluginShape {
  readonly ticket: string;
  readonly plugin: string;
  /** How long its page has once it is open, in milliseconds. */
  readonly within: number;
  readonly piece: MirrorShapeArgs;
}

export type ShapeEnded =
  // As the plugin said it: Rust looks at every word of it.
  | { readonly how: "shaped"; readonly said: unknown }
  | { readonly how: "refused"; readonly said: string }
  | { readonly how: "tooLong" }
  | { readonly how: "off" }
  | { readonly how: "slow" }
  | { readonly how: "failed" };

export const pluginShaped = (plugin: string, ticket: string, ended: ShapeEnded): Promise<void> =>
  invoke("plugin_shaped", { plugin, ticket, ended });
