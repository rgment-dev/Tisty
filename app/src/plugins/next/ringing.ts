import { useEffect, useRef } from "react";
import { onTold } from "../../api/events";
import { type PluginRang, pluginRang } from "../../api/pluginAlarms";
import type { ClockRangArgs } from "../kept/types";
import { type Pages, tells } from "./telling";

export const RANG_METHOD = "clock.rang";

/** Tells the page of a plugin, opened out of sight when it is not, that a time it asked for came. It is no command. */
export function useRinging({ hold, placed }: Pages) {
  const underWay = useRef(new Map<string, Promise<boolean>>());
  useEffect(() => {
    const rings = async ({ plugin, alarm, at, late }: PluginRang): Promise<boolean> => {
      const told: ClockRangArgs = { alarm, at, late };
      const { many, silent } = await tells({ hold, placed }, plugin, RANG_METHOD, [told]);
      return many === 1 || silent;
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
