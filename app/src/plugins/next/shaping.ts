import { useEffect } from "react";
import { onTold } from "../../api/events";
import { type PluginShape, pluginShaped, type ShapeEnded } from "../../api/pluginShapes";
import { BridgeRefusal } from "../bridge";
import { notKept } from "../captures";
import { askingPage, type Pages } from "./askingPage";

export const SHAPE_METHOD = "mirror.shape";

const notShaped = (error: unknown): ShapeEnded => {
  const code = error instanceof BridgeRefusal ? error.code : undefined;
  if (code === "stopped") return { how: "off" };
  if (code === "timeout") return { how: "slow" };
  if (code === "too-big") return { how: "tooLong" };
  const ended = notKept(error);
  return ended.how === "refused" ? ended : { how: "failed" };
};

/** Hands each piece to the page of the plugin that turns it, and what it answers back to whoever waits for it. */
export function useShaping({ hold, placed }: Pages) {
  useEffect(() => {
    const shaped = async ({ plugin, within, piece }: PluginShape): Promise<ShapeEnded> => {
      // Rust held the piece to its most, and escaped to be sent it may weigh more than any other message.
      const ask = askingPage(
        { hold, placed },
        plugin,
        (bridge, ms) => bridge.call(SHAPE_METHOD, piece, ms, undefined, Number.POSITIVE_INFINITY),
        within,
      );
      return { how: "shaped", said: (await ask) ?? null };
    };
    const heard = onTold("pluginShape", ({ payload }) => {
      void shaped(payload)
        .catch(notShaped)
        .then((ended) => pluginShaped(payload.plugin, payload.ticket, ended))
        .catch(() => undefined);
    });
    return () => void heard.then((off) => off()).catch(() => undefined);
  }, [hold, placed]);
}
