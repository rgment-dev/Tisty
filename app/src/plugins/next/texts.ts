import { openLink } from "../../api/app";
import type { OpenPlugin } from "../../api/pluginOpened";
import { pluginTextLink } from "../../api/plugins";
import { addressedDoc } from "../../markdown";
import { askPerson, oneAtATime } from "../asking";
import { BridgeRefusal, type Waiting } from "../bridge";
import { type Hand, handless } from "../gesture";
import { type Led, ledTo } from "../leading";
import { refused } from "../methods";
import { OPEN_METHOD, openWithin } from "../opening";
import type { Family } from "./family";
import type { Opened } from "./types";

// As the browser takes it, so what the person reads is what opens: a name in other letters shows as it is asked for.
const asOpened = (href: string): string => {
  try {
    return new URL(href).href;
  } catch {
    throw new BridgeRefusal("missing");
  }
};

// An address of Tisty is one more way to name a document, never one to hand to the browser.
const leadsTo = (link: string): Led | undefined => {
  const id = addressedDoc(link);
  return id ? { kind: "doc", id } : ledTo(link);
};

/**
 * The plugin wrote these words, so it did choose where they lead. What is in Tisty opens only when the plugin already
 * reaches it, and an address, which can carry out whatever it was written with, only once the person has read it whole.
 */
async function followed(
  plugin: OpenPlugin,
  hand: Hand,
  here: () => boolean,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<Opened> {
  const [press, question] = await Promise.all([hand.claim(), hand.claimToAsk()]);
  if (!press && !question) throw handless();
  const to = leadsTo(await pluginTextLink(plugin.id, args).catch(refused));
  if (!to) throw new BridgeRefusal("missing");
  if (to.kind !== "web") {
    if (!press?.() || !here()) throw handless();
    await openWithin(plugin.id, to, here);
    return { answer: "done" };
  }
  const address = asOpened(to.href);
  if (!question?.() || !here()) throw handless();
  const asked = { kind: "address", plugin: plugin.name, from: plugin, address } as const;
  if (await waiting(askPerson(asked, () => openLink(address), signal))) return { answer: "done" };
  if (!signal?.aborted) hand.refused();
  return { answer: "declined" };
}

export const texts: Family = (plugin, hand, here) => ({
  "texts.openLink": {
    permission: OPEN_METHOD,
    patient: true,
    run: (args, signal, waiting) =>
      oneAtATime(plugin.id, () => followed(plugin, hand, here, args, signal, waiting)),
  },
});
