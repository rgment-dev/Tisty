import type { OpenPlugin } from "../../../api/pluginOpened";
import { callToken, pluginCancel, pluginTextFollow, pluginTextLink } from "../../../api/plugins";
import { addressedDoc } from "../../../markdown";
import type { Family } from "../../kept/family";
import { type Hand, handless } from "../../kept/gesture";
import { type Led, ledTo } from "../../kept/leading";
import type { Waiting } from "../../kept/method";
import { BridgeRefusal, refused } from "../../kept/refusal";
import type { Thing } from "../../kept/things";
import type { Opened } from "../../kept/types";

/** Opens something of Tisty only when the plugin already reaches it. */
type OpensWithin = (plugin: string, asked: Thing, allowed: () => boolean) => Promise<void>;

// An address of Tisty is one more way to name a document, never one to hand to the browser.
const leadsTo = (link: string): Led | undefined => {
  const id = addressedDoc(link);
  return id ? { kind: "doc", id } : ledTo(link);
};

/**
 * The plugin wrote these words, so it did choose where they lead. What is in Tisty opens only when the plugin already
 * reaches it, and an address, which can carry out whatever it was written with, only as Tisty's own window says.
 */
async function followed(
  openWithin: OpensWithin,
  plugin: OpenPlugin,
  hand: Hand,
  here: () => boolean,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<Opened> {
  const press = await hand.claim();
  if (!press) throw handless();
  const to = leadsTo(await pluginTextLink(plugin.id, args).catch(refused));
  if (!to) throw new BridgeRefusal("missing");
  if (!press() || !here()) throw handless();
  if (to.kind !== "web") {
    await openWithin(plugin.id, to, here);
    return { answer: "done" };
  }
  const call = callToken();
  const stop = () => void pluginCancel(plugin.id, call).catch(() => undefined);
  signal?.addEventListener("abort", stop, { once: true });
  return waiting(pluginTextFollow(plugin.id, args, call).catch(refused)).finally(() =>
    signal?.removeEventListener("abort", stop),
  );
}

export const texts =
  (openWithin: OpensWithin): Family =>
  (plugin, hand, here) => ({
    "texts.openLink": {
      permission: "ui.open",
      patient: true,
      run: (args, signal, waiting) =>
        followed(openWithin, plugin, hand, here, args, signal, waiting),
    },
  });
