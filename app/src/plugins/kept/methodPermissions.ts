import type { OpenPlugin } from "../../api/pluginOpened";
import { DOORS } from "../served";

export const READS = {
  "tasks.list": "tasks.read",
  "tasks.get": "tasks.read",
  "tasks.listLists": "tasks.read",
  "docs.list": "docs.read",
  "docs.listFolders": "docs.read",
  "docs.get": "docs.read",
  "docs.listEntries": "docs.read",
  "docs.draw": "docs.read",
  "tasks.search": "tasks.read",
  "docs.search": "docs.read",
  "docs.listBlocks": "docs.read",
  "links.getNetwork": "links.read",
  "links.getCard": "links.read",
  "links.getFile": "links.read",
  "links.getPreview": "links.read",
  "platform.listWsl": "platform.wsl",
  "sync.check": "sync.read",
  "settings.get": "settings.own",
  "linked.list": "linked.read",
  "linked.get": "linked.read",
  "tasks.listRecords": "tasks.journal",
  "tasks.listNotes": "tasks.journal",
  "agents.listSessions": "agents.sessions",
  "agents.check": "agents.read",
  "agents.list": "agents.read",
  "agents.listDrafts": "agents.read",
  "agents.getWaiting": "agents.read",
  "agents.getReaders": "agents.read",
  "agents.planSkill": "agents.read",
  "agents.getMeters": "agents.read",
  "agents.get": "agents.read",
  "agents.getDiff": "agents.resolve",
  "agents.getChanges": "agents.resolve",
  "agents.getCopy": "agents.resolve",
  "agents.listHooks": "agents.hooks",
  "agents.getHook": "agents.hooks",
} as const;

export const DRAWS = "docs.draw";
export const DRAWS_TEXT = "texts.draw";
export const HOLD_METHOD = "drafts.hold";

// The plugin's own store: written by Tisty in Rust, so these too are only passed along.
export const KEEPS = {
  "store.get": "store.own",
  "store.set": "store.own",
  "store.delete": "store.own",
  "store.list": "store.own",
} as const;

// Sent by Tisty in Rust, only to the hosts approved and the sites the person gave: no plugin's frame reaches the network itself.
export const SENDS = {
  "network.fetch": "network.fetch",
} as const;

// Written by Tisty in Rust as this computer's agent, held to its door; the person is told of each.
export const WRITES = {
  "tasks.create": "tasks.write",
  "tasks.addNote": "tasks.write",
} as const;

export const LINKED = ["linked.status", "linked.read", "linked.write", "linked.resolve"] as const;

export const linkedOf = ({ granted, off }: Pick<OpenPlugin, "granted" | "off">) =>
  LINKED.find((one) => granted.includes(one)) ??
  LINKED.find((one) => off?.some(({ id }) => id === one)) ??
  LINKED[0];

export const DRAFTS = {
  "docs.update": "docs.write",
  "docs.append": "docs.write",
  "docs.addEntry": "docs.write",
  "docs.create": "docs.write",
  "docs.unflag": "docs.write",
  "docs.moveEntry": "docs.write",
  "docs.updateEntry": "docs.write",
} as const;

// What a plugin shows of its own entries, held by Tisty in Rust and drawn by the window.
export const SHOWS = {
  "ui.setItems": "ui.bars",
  "tree.show": "ui.trees",
} as const;

const KEPT_BY_HAND: readonly string[] = ["store.set", "store.delete"];

export const writes = (name: string): boolean =>
  name in WRITES || name in DRAFTS || KEPT_BY_HAND.includes(name) || DOORS[name]?.does === "writes";
