import { Refused, saidOf } from "../../sdk/bridge.ts";
import { askGitHub } from "../api/github.ts";
import { addTasks, keepState, markTrouble, readSettings, readState } from "../api/tisty.ts";
import { isDue, type Outcome, stateAfter } from "../core/state.ts";

async function outcome(): Promise<Outcome> {
  try {
    const settings = await readSettings();
    if (!settings) return { trouble: "settings" };
    const answer = await askGitHub(settings);
    if ("trouble" in answer) return answer;
    const hasAll = await addTasks(answer.pulls, settings.list);
    return { found: answer.pulls.length, isPartial: !hasAll };
  } catch (error) {
    const isDenied = error instanceof Refused && error.why === "denied";
    return { trouble: isDenied ? "denied" : "odd", said: saidOf(error) };
  }
}

/** Asks GitHub if it is time, or if the person asked for it, and keeps how it went. */
export async function check(isAsked: boolean): Promise<void> {
  let state = await readState();
  if (isDue(state, Date.now(), isAsked)) {
    const ended = await outcome();
    state = stateAfter(ended, Date.now());
    await keepState(state);
  }
  markTrouble(state !== null && state.trouble !== null);
}
