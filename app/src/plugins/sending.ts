import { useEffect, useState } from "react";
import { onTold } from "../api/events";
import { type PluginSend, pluginSend } from "../api/plugins";

/** What waits for the person's word, read from Rust each time it says so: nothing a plugin says reaches it. */
export function useSending(): PluginSend | null {
  const [sending, setSending] = useState<PluginSend | null>(null);
  useEffect(() => {
    let live = true;
    let asked = 0;
    const look = () => {
      asked += 1;
      const mine = asked;
      return pluginSend().then(
        (now) => {
          if (live && mine === asked) setSending(now ?? null);
        },
        () => undefined,
      );
    };
    const heard = onTold("pluginSend", () => void look());
    // One may have been waiting since before this window was drawn again.
    void heard.then(look).catch(() => undefined);
    return () => {
      live = false;
      void heard.then((off) => off()).catch(() => undefined);
    };
  }, []);
  return sending;
}
