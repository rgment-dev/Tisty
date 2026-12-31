import { type Bridge, CALL_TIMEOUT_MS } from "../kept/bridge";
import type { PluginFrame } from "../kept/frame";
import { openPlugins } from "../kept/opened";
import { BridgeRefusal } from "../kept/refusal";
import { OPENING_MS } from "../kept/waits";
import { faultOf, reopened } from "../running/health";
import { tended } from "../running/tended";

export interface Pages {
  readonly hold: (plugin: string) => () => void;
  readonly placed: (plugin: string) => Promise<{ readonly frame: PluginFrame } | undefined>;
}

// Refused by Tisty before the page had it. Anything else it may have heard, and telling it twice is worse than once late.
const unheard = (error: unknown): boolean =>
  error instanceof BridgeRefusal && (error.code === "stopped" || error.code === "busy");

/** How many of them the page heard, one after the other, and whether the next one went without an answer. */
export interface Heard {
  readonly many: number;
  readonly silent: boolean;
}

const NONE: Heard = { many: 0, silent: false };

/** The page of a plugin, opened out of sight when it is not, and held while it is asked. With no page, `none`. */
export async function onPage<T>(
  { hold, placed }: Pages,
  plugin: string,
  ask: (bridge: Bridge) => Promise<T>,
  none: () => T,
): Promise<T> {
  const here = () => openPlugins().some((one) => one.id === plugin);
  if (!here()) await reopened().catch(() => undefined);
  if (!here()) return none();
  const release = hold(plugin);
  try {
    const bridge = (await placed(plugin))?.frame.bridge;
    return !bridge || bridge.stopped ? none() : await ask(bridge);
  } finally {
    release();
  }
}

/** Tells the page of a plugin each of these in turn, until one is not heard. */
export const tells = (
  pages: Pages,
  plugin: string,
  method: string,
  each: readonly object[],
): Promise<Heard> =>
  onPage(
    pages,
    plugin,
    async (bridge) => {
      for (const [many, told] of each.entries())
        try {
          const within = bridge.heard ? CALL_TIMEOUT_MS : OPENING_MS;
          await tended(plugin, bridge.call(method, told, within));
        } catch (error) {
          if (unheard(error)) return { many, silent: false };
          // Each silence counts against the plugin, so one slow moment is not asked about again with the next.
          if (faultOf(error)) return { many, silent: true };
        }
      return { many: each.length, silent: false };
    },
    () => NONE,
  );
