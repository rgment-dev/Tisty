import { useEffect, useState } from "react";
import { type Kept, pluginConfigure, pluginKept, pluginTurnOn } from "../api/pluginKeeping";
import { t } from "../locales";
import { reopened } from "./health";
import { lackedBy, stoppedNow, troubleOf, turnedOffNow } from "./keeping";

// A wait this short is over before it is worth a word.
export const QUIET_WAIT_MS = 300;

// Told once for the whole opening, so what waits does not start its silence anew when another part takes over.
export function useQuiet(open: boolean): boolean {
  const [quiet, setQuiet] = useState(true);
  useEffect(() => {
    if (!open) return setQuiet(true);
    const timer = setTimeout(() => setQuiet(false), QUIET_WAIT_MS);
    return () => clearTimeout(timer);
  }, [open]);
  return quiet;
}

export interface WayBack {
  readonly label: string;
  readonly go: () => Promise<unknown>;
}

export const wayBack = (plugin: string, { row, paused }: Kept): WayBack => {
  if (stoppedNow(row, paused) || turnedOffNow(row, paused))
    return { label: t("pluginTurnOn"), go: () => pluginTurnOn(plugin).then(reopened) };
  const [lacked] = paused ? [] : lackedBy(row);
  return lacked
    ? { label: t("pluginLacksAsk"), go: () => pluginConfigure(plugin, lacked.id) }
    : { label: t("pluginConfigure"), go: () => pluginConfigure(plugin) };
};

// Turning it on would also lift a switch of theirs, or answer a withdrawal they have not.
const mayReopen = ({ row, paused }: Kept): boolean =>
  stoppedNow(row, paused) && row.turnedOff !== true && !row.withdrawn;

/** Opens it once more for whoever waits for it, but never one the person turned off, nor one the directory withdrew. */
export const backAgain = async (plugin: string): Promise<void> => {
  const kept = await pluginKept(plugin).catch(() => null);
  if (kept && mayReopen(kept)) await pluginTurnOn(plugin);
  await reopened();
};

/** The button of a way back: busy while it goes, and what went wrong once it fails. */
export function useGoingBack() {
  const [trouble, setTrouble] = useState<string | null>(null);
  const [going, setGoing] = useState(false);
  const goes = (go: WayBack["go"]) => {
    setTrouble(null);
    setGoing(true);
    go()
      .catch((why) => setTrouble(troubleOf(why)))
      .finally(() => setGoing(false));
  };
  return { trouble, going, goes };
}
