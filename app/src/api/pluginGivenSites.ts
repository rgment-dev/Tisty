import { invoke } from "@tauri-apps/api/core";
import type { SiteGiven } from "../plugins/next/types";

/** What the person is asked: the address a plugin proposes, or none, and what it says it wants it for. */
export interface SiteShown {
  readonly sheet: string;
  readonly address: string;
  readonly why: string;
  /** They gave it before, so there is nothing to ask. */
  readonly had: SiteGiven | null;
  /** Tisty asks for each thing this plugin sends, for it talks or talked with an agent. */
  readonly asks: boolean;
}

/** Where the address they wrote leads. Its ticket is what a yes names. */
export interface SiteLooked {
  readonly ticket: string;
  readonly address: string;
  readonly site: string;
  readonly local: boolean;
  /** Where at home it leads, when the address itself does not say it. */
  readonly leads: readonly string[];
  /** The mark of its certificate, when nobody this computer trusts vouches for it. */
  readonly certificate: string | null;
  readonly silent: boolean;
  /** Others on the way could read what goes there. */
  readonly uncovered: boolean;
}

/** A site the person gave a plugin, as Settings shows it. */
export interface GivenSite {
  readonly site: string;
  readonly local: boolean;
  readonly certificate: string | null;
}

export const pluginSiteLook = (id: string, sheet: string, address: string): Promise<SiteLooked> =>
  invoke("plugin_site_look", { id, sheet, address });

export const pluginSiteYes = (id: string, sheet: string, ticket: string): Promise<SiteGiven> =>
  invoke("plugin_site_yes", { id, sheet, ticket });

export const pluginGivenSites = (id: string): Promise<readonly GivenSite[]> =>
  invoke("plugin_given_sites", { id });

export const pluginGivenSiteForget = (id: string, site: string): Promise<void> =>
  invoke("plugin_given_site_forget", { id, site });
