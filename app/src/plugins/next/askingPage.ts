import { type Bridge, BridgeRefusal, CALL_TIMEOUT_MS } from "../bridge";
import type { PluginFrame } from "../frame";
import { reopened } from "../health";
import { openPlugins } from "../host";
import { STARTS_WITHIN_MS } from "../starting";
import { tended } from "../tended";

export interface Pages {
  readonly hold: (plugin: string) => () => void;
  readonly placed: (plugin: string) => Promise<{ readonly frame: PluginFrame } | undefined>;
}

/** Asks the page of a plugin, opened out of sight when it is not. With none to ask, it is refused as stopped. */
export async function askingPage(
  { hold, placed }: Pages,
  plugin: string,
  ask: (bridge: Bridge, within: number) => Promise<unknown>,
  within = CALL_TIMEOUT_MS,
): Promise<unknown> {
  const here = () => openPlugins().some((one) => one.id === plugin);
  if (!here()) await reopened().catch(() => undefined);
  if (!here()) throw new BridgeRefusal("stopped");
  const release = hold(plugin);
  try {
    const bridge = (await placed(plugin))?.frame.bridge;
    if (!bridge || bridge.stopped) throw new BridgeRefusal("stopped");
    return await tended(plugin, ask(bridge, bridge.heard ? within : STARTS_WITHIN_MS + within));
  } finally {
    release();
  }
}
