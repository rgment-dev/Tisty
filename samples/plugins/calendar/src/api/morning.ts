import { call, Refused } from "../../sdk/bridge.ts";

const ALARM = "morning";
const HOUR = "09:00";

/** Whether the morning notice is on. Without the permission for alarms, it is not. */
export async function hasMorning(): Promise<boolean> {
  try {
    const { items } = await call("clock.list", {});
    return items.some(({ alarm, off }) => alarm === ALARM && !off);
  } catch (error) {
    if (error instanceof Refused && error.why === "denied") return false;
    throw error;
  }
}

/** Asks Tisty to wake the plugin each morning, or no longer to. False when the person turned it off in Settings. */
export async function setMorning(isWanted: boolean, today: string): Promise<boolean> {
  const each = { at: `${today}T${HOUR}`, every: { count: 1, unit: "day" } } as const;
  const asked = { alarm: ALARM, when: isWanted ? each : null };
  return (await call("clock.set", asked)).answer === "done";
}
