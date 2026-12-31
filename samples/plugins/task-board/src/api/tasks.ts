import { call, unminded } from "../../sdk/bridge.ts";
import type { Step } from "../core/steps.ts";

/** Does each step in turn. Tisty tells the person what changed, and lets them undo it. */
export async function take(steps: readonly Step[]): Promise<void> {
  for (const step of steps) {
    if (step.does === "move") await call("tasks.update", { id: step.id, list: step.list });
    else await call("tasks.close", { id: step.id, reopen: step.does === "reopen" });
  }
}

export const openTask = (id: string): void => unminded(call("ui.open", { kind: "task", id }));
