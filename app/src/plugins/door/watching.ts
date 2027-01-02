import { WATCH_METHOD, watches } from "../calls/live/live";
import type { Bridge, Wiring } from "../kept/bridge";
import type { Finishes, Methods } from "../kept/method";
import { brought } from "./methods";

type Page = Pick<Bridge, "call" | "stopped">;

/** Only a page that may watch something is told that it moved. */
export const watchesHeld = (plugin: string, wiring: Wiring, page: () => Page) =>
  WATCH_METHOD in wiring.methods ? watches(plugin, wiring, page, brought) : undefined;

// Only whether it moved matters here, and nothing in the lists it reads is left for this window to finish.
const asSaid: Finishes = async (_plugin, _name, value) => value;

/** Watches one call for the window itself, as a plugin would, with no page of its own asking for it. */
export const watchesQuietly = (plugin: string, method: string, page: Page) => {
  const { methods, stop } = watches(
    plugin,
    { methods: { [method]: {} } as unknown as Methods },
    () => page,
    asSaid,
  );
  return { begin: () => methods[WATCH_METHOD].run({ method }), stop };
};
