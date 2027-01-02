import { invoke } from "@tauri-apps/api/core";
import type { TreeRow } from "tisty-api";
import type { Stands } from "../plugins/kept/stands";

export type Apart = "unread" | "strange" | "full";

/** The rows a plugin last said for a folder it shows, left with what it may read now. */
export interface TreeStanding {
  readonly plugin: string;
  readonly tree: string;
  readonly root: Stands;
  /** The folder of the person's they are of, or none for the one of the agents. */
  readonly folder?: string;
  readonly rows: readonly TreeRow[];
  readonly unsure: readonly string[];
  /** Whether some of its rows ask Tisty for documents. */
  readonly asks?: boolean;
  /** The files its rows ask for that go after them, and why. */
  readonly apart?: Readonly<Record<string, Apart>>;
}

export const pluginTrees = (): Promise<TreeStanding[]> => invoke("plugin_trees");
