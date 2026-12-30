import { BridgeRefusal, CALL_TIMEOUT_MS } from "../bridge";
import type { PluginFrame } from "../frame";
import { faultOf, reopened } from "../health";
import { openPlugins } from "../host";
import { OPENING_MS } from "../onDemand";
import { tended } from "../tended";

export interface Pages {
  readonly hold: (plugin: string) => () => void;
  readonly placed: (plugin: string) => Promise<{ readonly frame: PluginFrame } | undefined>;
}

// Refused by Tisty before the page had it. Anything else it may have heard, and telling it twice is worse than once late.
const unheard = (error: unknown): boolean =>
  error instanceof BridgeRefusal && (error.code === "stopped" || error.code === "busy");

/** Tells the page of a plugin, opened out of sight when it is not, each of these in turn. False when no page could hear it. */
export async function tells(
  { hold, placed }: Pages,
  plugin: string,
  method: string,
  each: readonly object[],
): Promise<boolean> {
  const here = () => openPlugins().some((one) => one.id === plugin);
  if (!here()) await reopened().catch(() => undefined);
  if (!here()) return false;
  const release = hold(plugin);
  try {
    const bridge = (await placed(plugin))?.frame.bridge;
    if (!bridge || bridge.stopped) return false;
    for (const [at, told] of each.entries())
      try {
        const within = bridge.heard ? CALL_TIMEOUT_MS : OPENING_MS;
        await tended(plugin, bridge.call(method, told, within));
      } catch (error) {
        if (unheard(error)) return false;
        // Each silence counts against the plugin, so one slow moment is not asked about again with the next.
        if (faultOf(error) && at < each.length - 1) return false;
      }
    return true;
  } finally {
    release();
  }
}
