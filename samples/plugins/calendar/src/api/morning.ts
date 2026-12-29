import { call } from "../../sdk/bridge.ts";

const NAME = "morning";
const HOUR = "09:00";

/** Whether the person asked for the morning notice. */
export const wantsMorning = async (): Promise<boolean> =>
  (await call("store.get", { key: NAME })).value === true;

/** Asks Tisty to wake the plugin each morning, or no longer to. */
export async function setMorning(isWanted: boolean, today: string): Promise<void> {
  const each = { at: `${today}T${HOUR}`, every: { count: 1, unit: "day" } } as const;
  // Remembered first: an alarm the plugin forgot could never be taken back from here.
  await call("store.set", { key: NAME, value: isWanted });
  try {
    await call("clock.set", { alarm: NAME, when: isWanted ? each : null });
  } catch (error) {
    await call("store.set", { key: NAME, value: !isWanted });
    throw error;
  }
}
