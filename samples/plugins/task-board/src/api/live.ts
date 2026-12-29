import type { LiveKind, TistyMethods } from "tisty-api";
import { call, onAsked } from "../../sdk/bridge.ts";

type Watched = "tasks.list" | "tasks.listLists";
type Hear = (kind: LiveKind, value: unknown) => void;

const hearing = new Map<string, Hear>();

onAsked("live.changed", ({ watch, kind, value }) => hearing.get(watch)?.(kind, value));

/** Reads something now and each time it changes, until the page closes. */
export async function watch<M extends Watched>(
  method: M,
  args: TistyMethods[M]["args"],
  hear: (kind: LiveKind, value: TistyMethods[M]["value"]) => void,
): Promise<void> {
  const { watch: name } = await call("live.watch", { method, args: { ...args } });
  hearing.set(name, hear as Hear);
}
