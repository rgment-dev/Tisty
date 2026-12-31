import type { OpenPlugin } from "../../../api/pluginOpened";
import { oneAtATime } from "../../asking/asking";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { type Hand, handless } from "../../kept/gesture";
import type { Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidYes } from "../../kept/noes";
import { DOORS } from "../../kept/served";
import type { Settled } from "../../kept/types";

export const DEVICE_RECORD = "device.record";

const DECLINED: Settled = { answer: "declined", things: [], print: null, review: null };

// Tisty asks in a window of its own, which says who wants it and records nothing until the person presses there.
async function recorded(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<Settled> {
  if (!(await hand.claimToAsk())?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const settled = (await waiting(called(plugin.id, DEVICE_RECORD, args, signal))) as Settled;
  if (settled.answer === "declined") {
    saidNo(plugin, []);
    hand.refused();
    return settled;
  }
  saidYes(plugin);
  hand.agreed();
  return settled;
}

export const device: Family = (plugin, hand) => {
  const [permission = "", ...beside] = DOORS[DEVICE_RECORD]?.any ?? [];
  return {
    [DEVICE_RECORD]: {
      permission,
      beside,
      patient: true,
      run: (args, signal, waiting) =>
        oneAtATime(plugin.id, () => recorded(plugin, hand, args, signal, waiting)),
    },
  };
};
