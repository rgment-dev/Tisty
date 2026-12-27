import { invoke } from "@tauri-apps/api/core";
import { heed } from "../chime";
import type { Priority } from "./tasks";

export type Holds = "everywhere" | "mine" | "shared";

export type Theme = "light" | "dark";

export interface Settings {
  quiet: string[];
  urgent?: boolean;
  locale?: string;
  theme?: Theme;
  translucent?: boolean;
  holds: Holds;
  shares: boolean;
  onlySharedAbove: number;
  onClose?: "hide" | "quit";
  calendar?: "google" | "outlook" | "outlook-work" | "apple";
  quickKeys?: string;
  /** By `plugin/mode`, what the person picked for each mode of the quick capture. */
  modeKeys?: Readonly<Record<string, string>>;
  historyDays: number;
}

export const settings = (): Promise<Settings> => invoke("settings");

export const keepSettings = (settings: Settings): Promise<Settings> =>
  invoke<Settings>("keep_settings", { settings }).then((kept) => {
    if (Array.isArray(kept?.quiet)) heed(kept.quiet);
    return kept;
  });

export interface Waking {
  offered: boolean;
  wakes: boolean;
  theirs: boolean;
}

export const waking = (): Promise<Waking> => invoke("waking");

export const wakeFor = (wanted: boolean): Promise<Waking> => invoke("wake_for", { wanted });

export type Door = "task" | `plugin:${string}/${string}`;

/** What the quick window was last opened for, if it ever was. */
export const quickAsked = (): Promise<{ door: string; priority: Priority | null } | null> =>
  invoke("quick_asked");

/** The quick window can take what is typed, so it may be shown. */
export const quickReady = (): Promise<void> => invoke("quick_ready");

export const shortcut = (door: Door = "task"): Promise<string | null> =>
  invoke("shortcut", { door });

export const shortcutsOffered = (door: Door = "task"): Promise<string[]> =>
  invoke("shortcuts_offered", { door });

export const keepShortcut = (keys: string, door: Door = "task"): Promise<string | null> =>
  invoke("keep_shortcut", { keys, door });

export const keepLocale = (locale?: string): Promise<string | null> =>
  invoke("keep_locale", { locale });

export const keepTheme = (theme?: Theme): Promise<Theme | null> => invoke("keep_theme", { theme });

export const keepTranslucent = (on: boolean): Promise<boolean> =>
  invoke("keep_translucent", { on });

export const keepClosing = (how: "hide" | "quit" | "ask"): Promise<void> =>
  invoke("keep_closing", { how });
