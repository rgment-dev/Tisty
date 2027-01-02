import type { NoticeOpens } from "tisty-api";
import { onTold } from "../../api/events";
import { OPEN_METHOD, opens } from "../door/opening";
import { handOf } from "../kept/gesture";
import { viewOf } from "../kept/offered";
import { openPlugins } from "../kept/opened";

export async function openPressed(
  plugin: string,
  open: NoticeOpens | null,
  show: (plugin: string, view: string) => void,
): Promise<void> {
  const mine = openPlugins().find((one) => one.id === plugin);
  if (!mine || !open || !mine.granted.includes("notices.show")) return;
  if (open.kind === "view") {
    if (viewOf(openPlugins(), plugin, open.id)) show(plugin, open.id);
    return;
  }
  const { [OPEN_METHOD]: method } = opens(
    plugin,
    () => mine.granted.includes(OPEN_METHOD),
    handOf(() => false),
  );
  await method.run({ kind: open.kind, id: open.id });
}

export function onPressed(hear: (plugin: string, open: NoticeOpens | null) => void): () => void {
  const heard = onTold("pluginNotice", ({ payload }) => hear(payload.plugin, payload.open));
  return () => void heard.then((off) => off()).catch(() => undefined);
}
