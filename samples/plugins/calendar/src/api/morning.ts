import type { ClockAlarm } from "tisty-api";
import { call, Refused } from "../../sdk/bridge.ts";

const HOUR = "09:00";

/** The one alarm there may be. Without the permission for alarms, there is none. */
async function alarm(): Promise<ClockAlarm | undefined> {
  try {
    return (await call("clock.list", {})).items[0];
  } catch (error) {
    if (error instanceof Refused && error.why === "denied") return undefined;
    throw error;
  }
}

/** Whether the morning notice is on. */
export async function hasMorning(): Promise<boolean> {
  const now = await alarm();
  return now !== undefined && !now.off;
}

/**
 * Asks Tisty to wake the plugin each morning, or no longer to. False when the person turned it off in Settings, where
 * they read its name: it is in their words, and stays the same if they change the language.
 */
export async function setMorning(isWanted: boolean, today: string, name: string): Promise<boolean> {
  const each = { at: `${today}T${HOUR}`, every: { count: 1, unit: "day" } } as const;
  const asked = { alarm: (await alarm())?.alarm ?? name, when: isWanted ? each : null };
  return (await call("clock.set", asked)).answer === "done";
}
