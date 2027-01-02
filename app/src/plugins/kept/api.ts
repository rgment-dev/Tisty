// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Refusal } from "./types";

export const API_VERSION = "1.1";

export const NUMBERS: Readonly<Record<Refusal, number>> = {
  absent: 15,
  "agents-off": 5,
  barred: 14,
  behind: 13,
  busy: 2,
  changed: 11,
  declined: 18,
  denied: 1,
  failed: -32603,
  full: 6,
  invalid: -32602,
  locked: 12,
  malformed: -32600,
  missing: 8,
  "not-running": 16,
  off: 17,
  stopped: 4,
  timeout: 3,
  "too-big": 9,
  unapproved: 7,
  unfit: 10,
  unknown: -32601,
  unreadable: -32700,
};

export const LIMITS = {
  callsAtOnce: 32,
  messageCharacters: 1_000_000,
  messagesASecond: 200,
} as const;

export interface Door {
  readonly any: readonly string[];
  readonly does: "reads" | "writes" | "asks";
}

export const DOORS: Readonly<Record<string, Door>> = {
  // activity
  "activity.get": { any: ["activity.read"], does: "reads" },
  // clock
  "clock.list": { any: ["clock.own"], does: "reads" },
  "clock.set": { any: ["clock.own"], does: "writes" },
  // device
  "device.findPrograms": { any: ["device.programs"], does: "reads" },
  "device.record": { any: ["device.record"], does: "asks" },
  // docs
  "docs.createFolder": { any: ["docs.organize"], does: "writes" },
  "docs.move": { any: ["docs.organize"], does: "writes" },
  "docs.removeEntries": { any: ["docs.write"], does: "writes" },
  "docs.setFields": { any: ["docs.organize"], does: "writes" },
  // drafts
  "drafts.drop": { any: ["docs.add", "docs.write", "blocks.write", "ui.blocks"], does: "writes" },
  "drafts.get": { any: ["docs.add", "docs.write", "blocks.write", "ui.blocks"], does: "reads" },
  "drafts.hold": { any: ["docs.add", "docs.write", "blocks.write", "ui.blocks"], does: "writes" },
  "drafts.save": { any: ["docs.add", "docs.write", "blocks.write"], does: "writes" },
  // files
  "files.add": { any: ["files.add"], does: "writes" },
  "files.forgetAside": { any: ["mirror.obeyed", "mirror.runnable"], does: "asks" },
  "files.list": { any: ["files.pick", "files.attached", "files.read"], does: "reads" },
  "files.listAside": { any: ["mirror.obeyed", "mirror.runnable"], does: "reads" },
  "files.putBack": { any: ["mirror.obeyed", "mirror.runnable"], does: "asks" },
  "files.read": {
    any: ["files.pick", "files.attached", "files.read", "files.attached-content"],
    does: "asks",
  },
  "files.setAside": { any: ["mirror.obeyed", "mirror.runnable"], does: "asks" },
  // history
  "history.compare": { any: [], does: "asks" },
  "history.get": { any: ["history.read"], does: "asks" },
  "history.keep": { any: ["history.keep"], does: "writes" },
  "history.list": { any: ["history.read"], does: "reads" },
  "history.restore": { any: ["history.restore"], does: "asks" },
  // live
  "live.drop": { any: [], does: "reads" },
  "live.watch": { any: [], does: "reads" },
  // mirror
  "mirror.drop": {
    any: ["mirror.in", "mirror.out", "mirror.obeyed", "mirror.runnable"],
    does: "asks",
  },
  "mirror.list": {
    any: ["mirror.in", "mirror.out", "mirror.obeyed", "mirror.runnable"],
    does: "reads",
  },
  "mirror.pause": {
    any: ["mirror.in", "mirror.out", "mirror.obeyed", "mirror.runnable"],
    does: "writes",
  },
  "mirror.run": {
    any: ["mirror.in", "mirror.out", "mirror.obeyed", "mirror.runnable"],
    does: "writes",
  },
  "mirror.set": {
    any: ["mirror.in", "mirror.out", "mirror.obeyed", "mirror.runnable"],
    does: "asks",
  },
  // network
  "network.askSite": { any: ["network.site", "network.local"], does: "asks" },
  "network.signIn": { any: ["network.signIn"], does: "asks" },
  // places
  "places.ask": {
    any: [
      "files.pick",
      "files.read",
      "mirror.in",
      "mirror.out",
      "mirror.obeyed",
      "mirror.runnable",
    ],
    does: "asks",
  },
  "places.list": { any: [], does: "reads" },
  // processes
  "processes.drop": { any: ["processes.keep"], does: "writes" },
  "processes.keep": { any: ["processes.keep"], does: "asks" },
  "processes.list": { any: ["processes.keep"], does: "reads" },
  // reviews
  "reviews.drop": { any: ["reviews.propose"], does: "writes" },
  "reviews.list": { any: ["reviews.propose", "reviews.read"], does: "reads" },
  "reviews.open": {
    any: ["reviews.propose", "reviews.read", "mirror.in", "mirror.out"],
    does: "asks",
  },
  "reviews.outcome": { any: ["reviews.propose"], does: "reads" },
  "reviews.propose": { any: ["reviews.propose"], does: "writes" },
  // settings
  "settings.check": { any: ["settings.state"], does: "reads" },
  // store
  "store.getAll": { any: ["store.own", "store.synced"], does: "reads" },
  // talks
  // tasks
  "tasks.close": { any: ["tasks.close"], does: "writes" },
  "tasks.update": { any: ["tasks.change"], does: "writes" },
  // texts
  "texts.draw": { any: [], does: "reads" },
  "texts.openLink": { any: ["ui.open"], does: "asks" },
  // view
};
