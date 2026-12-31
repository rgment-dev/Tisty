import type { HandAt } from "../../api/plugins";
import type { Gesture } from "../gesture";
import type { Method } from "./method";
import { DRAFTS, HOLD_METHOD } from "./methodPermissions";
import { BridgeRefusal } from "./refusal";

export const PRESSED = "pressed";

/** Whether the same write is to come again: Tisty was busy, or the document they type in moved on under their words. */
export const triesAgain = (error: unknown, kind?: string): boolean =>
  error instanceof BridgeRefusal &&
  (error.code === "busy" || (kind !== PRESSED && error.code === "changed"));

export const handAt = ({ kind, doc }: HandAt): HandAt =>
  doc === undefined ? { kind } : { kind, doc };

/** In a sheet, the writes of its page say what the person did there right before each. */
export function typedIn(methods: Record<string, Method>, at: HandAt, gesture: Gesture): void {
  const hand = async () => {
    const press = await gesture.press();
    return press && { ...press, ...at };
  };
  // What is held is saved with no other press, so each hold spends the one it stands for.
  for (const name of [...Object.keys(DRAFTS), HOLD_METHOD, "docs.removeEntries"])
    if (name in methods) methods[name] = { ...methods[name], hand };
}
