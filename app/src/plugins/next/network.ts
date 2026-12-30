import { pluginSiteLook, pluginSiteYes, type SiteShown } from "../../api/pluginGivenSites";
import type { OpenPlugin } from "../../api/pluginOpened";
import { askPerson, oneAtATime } from "../asking";
import type { Waiting } from "../bridge";
import { type Hand, handless } from "../gesture";
import { called } from "../methods";
import { saidEnough, saidNo, saidYes } from "../noes";
import { DOORS } from "../served";
import type { Family } from "./family";
import type { SiteGiven } from "./types";

export const ASK_SITE = "network.askSite";

const DECLINED: SiteGiven = { answer: "declined", address: null, local: false };

async function askedSite(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<SiteGiven> {
  if (!(await hand.claimToAsk())?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const { sheet, address, why, had, asks } = (await called(
    plugin.id,
    ASK_SITE,
    args,
    signal,
  )) as SiteShown;
  if (had) return had;
  let given = DECLINED;
  const yes = await waiting(
    askPerson(
      {
        kind: "site",
        plugin: plugin.name,
        from: plugin,
        address,
        why,
        asks,
        look: (said) => pluginSiteLook(plugin.id, sheet, said),
      },
      async ([ticket = ""]) => {
        given = await pluginSiteYes(plugin.id, sheet, ticket);
      },
      signal,
    ),
  );
  if (!yes) {
    if (!signal?.aborted) {
      saidNo(plugin, []);
      hand.refused();
    }
    return DECLINED;
  }
  saidYes(plugin);
  hand.agreed();
  return given;
}

export const network: Family = (plugin, hand) => {
  const [permission = "", ...beside] = DOORS[ASK_SITE]?.any ?? [];
  return {
    [ASK_SITE]: {
      permission,
      beside,
      patient: true,
      run: (args, signal, waiting) =>
        oneAtATime(plugin.id, () => askedSite(plugin, hand, args, signal, waiting)),
    },
  };
};
