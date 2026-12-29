import type { Opened, Outcome } from "tisty-api";
import { call, unminded } from "../../sdk/bridge.ts";

// Named by the plugin, so starting it again changes the one there is.
const MIRROR = "folder";

/** The folder of Tisty the person chose in the settings, or null. */
export async function folderChosen(): Promise<string | null> {
  const { folder } = await call("settings.get", {});
  return typeof folder === "string" ? folder : null;
}

export const openSettings = (): void => unminded(call("ui.open", { kind: "settings" }));

/** Has the person choose the folder of the computer, or say where one they had goes on this one. */
export async function choosePlace(again: string | null): Promise<void> {
  const asked = { kind: "folder", uses: ["out"] } as const;
  await call("places.ask", again === null ? asked : { ...asked, place: again });
}

/** Keeps each document of the folder as a file, from now on. Tisty asks the person once, and says how many. */
export async function begin(folder: string, place: string): Promise<Outcome> {
  const mirror = {
    mirror: MIRROR,
    from: { every: { folder } },
    to: [{ place, path: "{title}.md" }],
    way: "out",
  } as const;
  return (await call("mirror.set", { mirrors: [mirror] })).answer;
}

export const runNow = async (): Promise<Outcome> => (await call("mirror.run", {})).answer;

export const pause = (paused: boolean) => call("mirror.pause", { paused });

/** Stops it. The files stay as they are. */
export const stop = () => call("mirror.drop", { mirror: MIRROR });

/** Shows the person what waits for them, and they decide. */
export const decide = (review: string): Promise<Opened> => call("reviews.open", { review });
