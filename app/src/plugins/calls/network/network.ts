import {
  type AccountShown,
  pluginAccountLeave,
  pluginAccountOpen,
} from "../../../api/pluginAccounts";
import { pluginSiteLook, pluginSiteYes, type SiteShown } from "../../../api/pluginGivenSites";
import type { OpenPlugin } from "../../../api/pluginOpened";
import { askPerson, oneAtATime } from "../../asking/asking";
import { DOORS } from "../../kept/api";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { type Hand, handless } from "../../kept/gesture";
import type { Waiting } from "../../kept/method";
import { saidEnough, saidNo, saidYes } from "../../kept/noes";
import { BridgeRefusal, wasStopped } from "../../kept/refusal";
import type { SignedIn, SiteGiven } from "../../kept/types";

export const ASK_SITE = "network.askSite";
export const SIGN_IN = "network.signIn";

const DECLINED: SiteGiven = { answer: "declined", address: null, local: false };
const UNSIGNED: SignedIn = { answer: "declined", account: null };

async function askedSite(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<SiteGiven> {
  const claim = await hand.claimToAsk();
  if (!claim?.()) throw handless();
  if (saidEnough(plugin)) return DECLINED;
  const { sheet, address, why, had, asks } = (await called(
    plugin.id,
    ASK_SITE,
    args,
    signal,
  )) as SiteShown;
  if (had) {
    claim.back();
    return had;
  }
  let given = DECLINED;
  let changed = false;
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
        try {
          given = await pluginSiteYes(plugin.id, sheet, ticket);
        } catch (problem) {
          changed = wasStopped(problem);
          throw problem;
        }
      },
      signal,
    ),
  );
  if (!yes) {
    if (!signal?.aborted) {
      saidNo(plugin, []);
      hand.refused();
    }
    if (changed) throw new BridgeRefusal("changed");
    return DECLINED;
  }
  saidYes(plugin);
  hand.agreed();
  return given;
}

async function askedAccount(
  plugin: OpenPlugin,
  hand: Hand,
  args: unknown,
  signal?: AbortSignal,
  waiting: Waiting = (asked) => asked,
): Promise<SignedIn> {
  if (!(await hand.claimToAsk())?.()) throw handless();
  if (saidEnough(plugin)) return UNSIGNED;
  const { sheet, service, sites, scopes, asks } = (await called(
    plugin.id,
    SIGN_IN,
    args,
    signal,
  )) as AccountShown;
  let signed = UNSIGNED;
  let changed = false;
  const leave = () => pluginAccountLeave(plugin.id, sheet);
  const gone = () => void leave().catch(() => undefined);
  signal?.addEventListener("abort", gone, { once: true });
  const yes = await waiting(
    askPerson(
      {
        kind: "account",
        plugin: plugin.name,
        from: plugin,
        service,
        sites,
        scopes,
        asks,
        leave,
      },
      async () => {
        try {
          signed = await pluginAccountOpen(plugin.id, sheet);
        } catch (problem) {
          changed = wasStopped(problem);
          throw problem;
        }
      },
      signal,
    ),
  ).finally(() => signal?.removeEventListener("abort", gone));
  if (!yes || signed.answer === "declined") {
    if (!signal?.aborted) {
      saidNo(plugin, []);
      hand.refused();
    }
    if (changed) throw new BridgeRefusal("changed");
    return UNSIGNED;
  }
  saidYes(plugin);
  hand.agreed();
  return signed;
}

const opens = (name: string) => {
  const [permission = "", ...beside] = DOORS[name]?.any ?? [];
  return { permission, beside, patient: true as const };
};

export const network: Family = (plugin, hand) => ({
  [ASK_SITE]: {
    ...opens(ASK_SITE),
    run: (args, signal, waiting) =>
      oneAtATime(plugin.id, () => askedSite(plugin, hand, args, signal, waiting)),
  },
  [SIGN_IN]: {
    ...opens(SIGN_IN),
    run: (args, signal, waiting) =>
      oneAtATime(plugin.id, () => askedAccount(plugin, hand, args, signal, waiting)),
  },
});
