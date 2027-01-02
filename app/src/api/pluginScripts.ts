import { invoke } from "@tauri-apps/api/core";
import type { ScriptCalls, ScriptState } from "../plugins/kept/types";

export interface ScriptWhen {
  readonly of: { readonly field: string } | { readonly var: string };
  readonly there: boolean;
}

export type ScriptWords =
  | "as-is"
  | "nothing"
  | {
      readonly text: { readonly text: string; readonly silent: string; readonly trim?: boolean };
    };

export interface ScriptRow {
  readonly on: { readonly code: number } | "any-other" | "late" | "not-run";
  readonly output: ScriptWords;
  readonly errors: ScriptWords;
  readonly code?: number;
  readonly repeat?: {
    readonly times: "once" | "not-twice";
    /** What tells one round of the caller from another. */
    readonly by: readonly string[];
    /** Where the caller itself says whether it had this answer just before. */
    readonly told?: string;
  };
  /** As its plugin says, it stops what the caller was about to do. */
  readonly stops?: boolean;
}

/** What a line answers while some conditions hold. With no rows the script does not run. */
export interface ScriptTable {
  readonly when?: readonly ScriptWhen[];
  readonly rows: readonly ScriptRow[] | null;
}

export interface ScriptLine {
  readonly name: string;
  readonly vars: Readonly<Record<string, string>>;
  readonly answers: readonly ScriptTable[];
  /** The field of what the caller sends in that is kept with each run. */
  readonly about?: string;
}

/** A script as Tisty would keep it, for the person to read before they say yes. */
export interface ScriptShown {
  readonly name: string;
  readonly script: string;
  /** The program that would run it. */
  readonly with: string;
  /** The folder it works in, when it is one of the person's. */
  readonly at: string | null;
  /** Where that leads, when a link is on the way. */
  readonly leads: string | null;
  /** It works in the folder of whoever calls it. */
  readonly caller: boolean;
  readonly distro: string | null;
  /** Whom it runs as in there, which may be root. */
  readonly user: string | null;
  readonly seconds: number;
  /** The variables that load code and that it still takes from its caller. */
  readonly keeps: readonly string[];
  readonly lines: readonly ScriptLine[];
  /** The person approved another one of this name before. */
  readonly again: boolean;
  /** They had it paused, also if its plugin dropped it since. */
  readonly paused: boolean;
  /** Where and when it will be used, in the words of its plugin, which nobody checked. */
  readonly used: string | null;
  /** The name of what it hangs from, and is taken back with. */
  readonly hangs: string | null;
  /** The file it was read from, when its plugin named one. */
  readonly from: string | null;
  /** Its lines end as in Windows, and Tisty changes that to run it. */
  readonly changesLineEnds: boolean;
  /** It holds a password or a key Tisty knows. */
  readonly secret: boolean;
  /** So do the ways to call it. */
  readonly secretInLines: boolean;
}

export interface ScriptsSheet {
  readonly ticket: string;
  /** The same for the same question, so the window knows one the person already said no to. */
  readonly print: string;
  readonly scripts: readonly ScriptShown[];
  /** All of it was approved before. */
  readonly whole: boolean;
  /** All it asks is to resume what the person paused, with nothing new. */
  readonly resumes: boolean;
  readonly items: readonly ScriptCalls[];
}

export const pluginScriptsYes = (id: string, ticket: string): Promise<readonly ScriptCalls[]> =>
  invoke("plugin_scripts_yes", { id, ticket });

/** A script the person approved for a plugin, as Settings shows it. */
export interface ScriptSeen {
  readonly name: string;
  readonly at: string | null;
  readonly distro: string | null;
  readonly state: ScriptState;
  /** The person took back the folder it works in. */
  readonly taken: boolean;
  /** Whether the plugin still has the permissions it runs with. Without them it does not. */
  readonly allowed: boolean;
}

export const pluginScripts = (id: string): Promise<readonly ScriptSeen[]> =>
  invoke("plugin_scripts", { id });

const allowed = async (id: string) =>
  ((await pluginScripts(id)) ?? []).filter((one) => one.allowed);

/** How many other programs can run now or later. One the person paused goes on only when they say so. */
export const pluginScriptsGoing = async (id: string): Promise<number> => {
  const goes = ({ state }: ScriptSeen) => state !== "paused" && state !== "unreadable";
  return (await allowed(id)).filter(goes).length;
};

/** Those other programs can run now: of all of them, or only of those in a distro. */
export const pluginScriptsRunning = async (id: string, of: "all" | "distro"): Promise<number> => {
  const runs = ({ state, distro }: ScriptSeen) => state === "ready" && (of === "all" || distro);
  return (await allowed(id)).filter(runs).length;
};

/** Stops with the plugin all that would go on without it, until it is turned on again. */
export const pluginScriptsOff = (id: string): Promise<void> => invoke("plugin_scripts_off", { id });

export const pluginScriptPause = (id: string, name: string, paused: boolean): Promise<void> =>
  invoke("plugin_script_pause", { id, name, paused });

export const pluginScriptForget = (id: string, name: string): Promise<void> =>
  invoke("plugin_script_forget", { id, name });
