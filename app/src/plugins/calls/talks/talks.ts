import { t, type Word } from "../../../locales";
import { passing } from "../../asking/passing";
import { called } from "../../kept/called";
import type { Family } from "../../kept/family";
import { handless } from "../../kept/gesture";
import type { Method } from "../../kept/method";

// What Rust knows by a word and only the window says in the person's language.
const NOTICES: Readonly<Record<string, Word>> = {
  "asks-no-more": "pluginTalkAsksNoMore",
  compacted: "pluginTalkCompacted",
  "cut-short": "pluginTalkCutShort",
  declined: "pluginTalkDeclined",
  failed: "pluginTalkFailed",
  "oldest-gone": "pluginTalkOldestGone",
  "signed-out": "pluginTalkSignedOut",
  stopped: "pluginTalkStopped",
};
const STANDINGS: Readonly<Record<string, Word>> = {
  lacking: "pluginTalkLacking",
  "not-started": "pluginTalkNotStarted",
  "signed-out": "pluginTalkSignedOut",
  unsure: "pluginTalkUnsure",
};

type Item = { readonly word?: string } & Readonly<Record<string, unknown>>;

const worded = (value: unknown, words: Readonly<Record<string, Word>>, field: string) => {
  const { items, ...rest } = value as { items: readonly Item[] };
  return {
    ...rest,
    items: items.map(({ word, ...item }) => {
      const said = word === undefined ? undefined : words[word];
      return said ? { ...item, [field]: t(said) } : item;
    }),
  };
};

export const talks: Family = (plugin, hand) => {
  const page = crypto.randomUUID();
  const { time, waited } = passing(plugin);
  const get: Method = {
    permission: "talks.open",
    waits: true,
    ...time,
    run: async (args, signal, waiting) => {
      const read = called(plugin.id, "talks.get", args, signal, undefined, page);
      return worded(await waited(read, waiting), NOTICES, "text");
    },
  };
  // Every agent is started to know, and that takes a while: no clock runs on what the person asked for.
  const check: Method = {
    permission: "talks.open",
    patient: true,
    run: async (args, signal) => {
      const claim = await hand.claimToAsk();
      if (!claim?.()) throw handless();
      return worded(await called(plugin.id, "talks.check", args, signal), STANDINGS, "said");
    },
  };
  return { "talks.get": get, "talks.check": check };
};
