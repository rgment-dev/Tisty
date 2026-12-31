import type { NoticeOpens } from "tisty-api";
import { onTold } from "../api/events";
import { focused } from "../focusing";
import { called } from "./kept/called";
import { handOf } from "./kept/gesture";
import type { Methods } from "./kept/method";
import { viewOf } from "./kept/offered";
import { openPlugins } from "./kept/opened";
import { OPEN_METHOD, opens } from "./running/opening";

export const NOTICE_METHOD = "notices.show";

export function notices(plugin: string): Methods {
  return {
    [NOTICE_METHOD]: {
      permission: NOTICE_METHOD,
      run: async (args, signal) => {
        if (focused()) return { shown: false };
        await called(plugin, NOTICE_METHOD, args, signal);
        return { shown: true };
      },
    },
  };
}

export async function openPressed(
  plugin: string,
  open: NoticeOpens | null,
  show: (plugin: string, view: string) => void,
): Promise<void> {
  const mine = openPlugins().find((one) => one.id === plugin);
  if (!mine || !open || !mine.granted.includes(NOTICE_METHOD)) return;
  if (open.kind === "view") {
    if (viewOf(openPlugins(), plugin, open.id)) show(plugin, open.id);
    return;
  }
  const { [OPEN_METHOD]: method } = opens(
    plugin,
    () => mine.granted.includes("ui.open"),
    handOf(() => false),
  );
  await method.run({ kind: open.kind, id: open.id });
}

export function onPressed(hear: (plugin: string, open: NoticeOpens | null) => void): () => void {
  const heard = onTold("pluginNotice", ({ payload }) => hear(payload.plugin, payload.open));
  return () => void heard.then((off) => off()).catch(() => undefined);
}
