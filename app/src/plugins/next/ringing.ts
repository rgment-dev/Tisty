import { useEffect, useRef } from "react";
import { onTold } from "../../api/events";
import { type PluginRang, pluginRang } from "../../api/pluginAlarms";
import { BridgeRefusal, CALL_TIMEOUT_MS } from "../bridge";
import type { PluginFrame } from "../frame";
import { reopened } from "../health";
import { openPlugins } from "../host";
import { OPENING_MS } from "../onDemand";
import { tended } from "../tended";
import type { ClockRangArgs } from "./types";

export const RANG_METHOD = "clock.rang";

// Refused by Tisty before the page had it. Anything else it may have heard, and telling it twice is worse than once late.
const unheard = (error: unknown): boolean =>
  error instanceof BridgeRefusal && (error.code === "stopped" || error.code === "busy");

interface Pages {
  readonly hold: (plugin: string) => () => void;
  readonly placed: (plugin: string) => Promise<{ readonly frame: PluginFrame } | undefined>;
}

/** Tells the page of a plugin, opened out of sight when it is not, that a time it asked for came. It is no command. */
export function useRinging({ hold, placed }: Pages) {
  const underWay = useRef(new Map<string, Promise<boolean>>());
  useEffect(() => {
    const rings = async ({ plugin, alarm, at, late }: PluginRang): Promise<boolean> => {
      const here = () => openPlugins().some((one) => one.id === plugin);
      if (!here()) await reopened().catch(() => undefined);
      if (!here()) return false;
      const release = hold(plugin);
      try {
        const bridge = (await placed(plugin))?.frame.bridge;
        if (!bridge || bridge.stopped) return false;
        const told: ClockRangArgs = { alarm, at, late };
        const within = bridge.heard ? CALL_TIMEOUT_MS : OPENING_MS;
        await tended(plugin, bridge.call(RANG_METHOD, told, within));
        return true;
      } catch (error) {
        return !unheard(error);
      } finally {
        release();
      }
    };
    // Told again while its page is still at it, it waits for that same answer.
    const once = (rang: PluginRang): Promise<boolean> => {
      const key = JSON.stringify([rang.plugin, rang.alarm, rang.at]);
      const before = underWay.current.get(key);
      if (before) return before;
      const now = rings(rang).finally(() => underWay.current.delete(key));
      underWay.current.set(key, now);
      return now;
    };
    const heard = onTold("pluginRang", ({ payload }) => {
      void once(payload)
        .then((heard) => pluginRang(payload.ticket, heard))
        .catch(() => undefined);
    });
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, [hold, placed]);
}
