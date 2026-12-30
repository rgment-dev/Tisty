// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { Outcome } from "./shared";

export interface NetworkAskSiteArgs {
  /** What the plugin wants it for, on one line. The person reads it. */
  readonly why: string;
  /** The address to propose. Left out, the person writes it. */
  readonly address?: string;
}

export interface NetworkFetchArgs extends Before.NetworkFetchArgs {
  /**
   * The account to send it with, as network.signIn named it. With the permission network.signIn
   * alone. Its key goes in authorization, only to the hosts of that account in the manifest, and
   * never beside a secret. Any redirect is the answer.
   */
  readonly account?: string;
}

export interface NetworkSignInArgs {
  /** The name the service gave the author for the plugin. Never a secret. */
  readonly client: string;
  /** Which of the accounts in the manifest: its own signInAt. */
  readonly signInAt: string;
  /** What to ask the service for, in its own words. */
  readonly scopes?: readonly string[];
}

/** The account the person signed in to. */
export interface SignedIn {
  /** Its name for network.fetch, which puts the key by itself, or null when they said no. */
  readonly account: string | null;
  /** How it ended. */
  readonly answer: Outcome;
}

/** The site the person gave. */
export interface SiteGiven {
  /**
   * The address, for network.fetch, or null when they said no. Every page of its site is given with
   * it, on that very port.
   */
  readonly address: string | null;
  /** How it ended. */
  readonly answer: Outcome;
  /** Whether it is this computer or the person's own network. */
  readonly local: boolean;
}
