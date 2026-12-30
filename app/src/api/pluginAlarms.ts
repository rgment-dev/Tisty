import { invoke } from "@tauri-apps/api/core";

/** A time a plugin asked for, on its way to it. */
export interface PluginRang {
  readonly ticket: string;
  readonly plugin: string;
  readonly alarm: string;
  readonly at: string;
  readonly late: boolean;
}

export interface PluginAlarm {
  readonly alarm: string;
  /** Its name with nothing hidden in it. */
  readonly said: string;
  readonly every: {
    readonly count: number;
    readonly unit: "minute" | "hour" | "day" | "week" | "month";
  } | null;
  /** In the person's own time, as 2026-12-21T09:30. */
  readonly next: string | null;
  readonly off: boolean;
}

export interface PluginAlarmList {
  readonly alarms: readonly PluginAlarm[];
  /** Some could not be read, and will not ring. */
  readonly lost: boolean;
}

/** Whether the plugin's page could hear it. If not, it is told again in a while. */
export const pluginRang = (ticket: string, heard: boolean): Promise<void> =>
  invoke("plugin_rang", { ticket, heard });

export const pluginAlarms = (id: string): Promise<PluginAlarmList> =>
  invoke("plugin_alarms", { id });

export const pluginAlarmTurn = (
  id: string,
  alarm: string,
  off: boolean,
): Promise<PluginAlarmList> => invoke("plugin_alarm_turn", { id, alarm, off });
