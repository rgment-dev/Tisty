import { invoke } from "@tauri-apps/api/core";
import type { Answered, BarPlace, Body, DocWritten, Lacks, SaveKind } from "tisty-api";
import type { CaptureEnded, CaptureModes } from "../plugins/kept/captures";
import type { Opened, SaveKind as SaveKindNext, Settled } from "../plugins/kept/types";
import type { Official } from "../plugins/running/went";
import type { Asked } from "./pluginKeeping";
import type { OpenPlugin } from "./pluginOpened";

export interface ProcessRan {
  readonly code: number | null;
  readonly error: Body;
  readonly timedOut: boolean;
  readonly tookMs: number;
}

// `needs` is the kind of script nothing there runs.
export interface HookRan extends ProcessRan {
  readonly needs: string | null;
}

export type { Body, DocCard, DocRead, StepCard, TaskCard, TaskRead } from "tisty-api";

export const pluginsHear = (kinds: readonly string[]): Promise<void> =>
  invoke("plugins_hear", { kinds });

// Unique across windows, which share Rust's count of calls; getRandomValues works outside a secure context too.
export const callToken = (): string =>
  Array.from(crypto.getRandomValues(new Uint8Array(16)), (one) =>
    one.toString(16).padStart(2, "0"),
  ).join("");

/** What the person did right before a write: the type of the sheet they did it in, and the document it had in view. */
export interface HandAt {
  readonly kind: string;
  readonly doc?: string;
}

// Rust holds what each plugin was approved for and answers only within that reach.
// `call` names this one call, so the window can stop it in Rust once it stops waiting.
export const pluginCall = (
  id: string,
  method: string,
  args: unknown,
  call: string = callToken(),
  hand?: HandAt,
  page?: string,
) =>
  invoke<unknown>("plugin_call", {
    id,
    call,
    method,
    args: args ?? null,
    ...(hand && { hand }),
    ...(page && { page }),
  });

/** That page of this window asks nothing more: what Tisty held for it is saved or kept, as the page said. */
export const pluginPageGone = (page: string): Promise<void> => invoke("plugin_page_gone", { page });

/** That page was given all that a document or its entries say, so it no longer goes on from what it saved there. */
export const pluginPageRead = (
  id: string,
  page: string,
  prints: readonly string[],
): Promise<void> => invoke("plugin_page_read", { id, page, prints });

export interface Watched {
  readonly kind: "whole" | "more";
  readonly value: unknown;
}

/** What has to move for a page to be told again of what it watches. */
export const pluginWatch = (
  id: string,
  watch: string,
  method: string,
  args: unknown,
): Promise<string[]> => invoke("plugin_watch", { id, watch, method, args });

/** What it watches as it stands now, or null when it is what it heard last. */
export const pluginWatched = (
  id: string,
  watch: string,
  call: string,
  afresh: boolean,
): Promise<Watched | null> => invoke("plugin_watched", { id, watch, call, afresh });

/** Refused as soon as it may no longer be read, whatever else the plugin is reading. */
export const pluginWatchJudged = (id: string, watch: string): Promise<void> =>
  invoke("plugin_watch_judged", { id, watch });

export const pluginUnwatch = (id: string, watch: string): Promise<void> =>
  invoke("plugin_unwatch", { id, watch });

export const pluginEntryYes = (id: string, args: unknown, hand: HandAt): Promise<DocWritten> =>
  invoke("plugin_entry_yes", { id, args, hand });

/** The person said yes to the version they were shown; `over` names what the document said then. */
export const pluginHistoryYes = (id: string, args: unknown, over: string): Promise<Settled> =>
  invoke("plugin_history_yes", { id, args, over });
/** Whether it may ask to go back on that document. */
export const pluginHistoryReturns = (id: string, doc: string): Promise<boolean> =>
  invoke("plugin_history_returns", { id, doc });

export interface VersionsOf {
  readonly id: string;
  readonly title: string | null;
  readonly versions: number;
  readonly named: number;
  readonly bytes: number;
  readonly each: boolean;
}

/** What one plugin has kept in the history of the documents, against all it may. */
export interface VersionsKept {
  readonly bytes: number;
  readonly most: number;
  readonly days: number;
  readonly docs: readonly VersionsOf[];
}

export const pluginHistoryKept = (id: string): Promise<VersionsKept | null> =>
  invoke("plugin_history_kept", { id });

/** With no document, of every one. */
export const pluginHistoryLetGo = (id: string, doc: string | null): Promise<void> =>
  invoke("plugin_history_let_go", { id, doc });

/** Where the link of a document a plugin names leads, for the window alone. */
export type Aimed = { readonly to: string } | { readonly widget: string };

export const pluginLink = (id: string, args: unknown): Promise<Aimed> =>
  invoke("plugin_link", { id, args: args ?? null });

/** Opens in the browser the link a plugin names, once the person saw its whole address or if they wrote it. */
export const pluginFollow = (id: string, args: unknown, call: string): Promise<void> =>
  invoke("plugin_follow", { id, args: args ?? null, call });

/** Where a link of a text the plugin drew leads: for this window alone. */
export const pluginTextLink = (id: string, args: unknown): Promise<string> =>
  invoke("plugin_text_link", { id, args: args ?? null });

/** Opens in the browser a link of such a text, once the person saw its whole address, and says whether it did. */
export const pluginTextFollow = (id: string, args: unknown, call: string): Promise<Opened> =>
  invoke("plugin_text_follow", { id, args: args ?? null, call });

/** The sites the person lets that plugin open without asking. */
export const pluginSites = (id: string): Promise<readonly string[]> =>
  invoke("plugin_sites", { id });

export const pluginSiteWithdraw = (id: string, site: string): Promise<void> =>
  invoke("plugin_site_withdraw", { id, site });

/** Whether that plugin still reads a document, and the document still links to that address. */
export const pluginCites = (id: string, doc: string, to: string): Promise<void> =>
  invoke("plugin_cites", { id, doc, to });

export const pluginStanding = (id: string, method: string, path?: string): Promise<Lacks | null> =>
  invoke("plugin_standing", { id, method, path: path ?? null });

/** Whether the person lets assistants in, or null for a plugin that may not know. */
export const pluginAssistants = (id: string): Promise<boolean | null> =>
  invoke("plugin_assistants", { id });

/** One permission of those a manifest asks for more than once, as its row of Settings names it. */
export type WhichPermission = Pick<Asked, "key" | "id" | "reach">;

/** Whether the person gave that very one, of the permissions that open a method; null when they did. */
export const pluginLacksOne = (
  id: string,
  method: string,
  permission: string | undefined,
  reach: unknown,
): Promise<{ readonly lacks: Lacks; readonly which: WhichPermission | null } | null> =>
  invoke("plugin_lacks_one", { id, method, permission: permission ?? null, reach });

/** The person said no to one that came with an update: by the key of its row, or by its id for all of that name. */
export const pluginSaidNo = (id: string, permission: string): Promise<void> =>
  invoke("plugin_said_no", { id, permission });

export interface FolderKept {
  readonly folder: string;
  readonly ask: Lacks["ask"] | null;
}

export const pluginFoldersKept = (
  id: string,
  behind: { readonly method?: string; readonly path?: string } = {},
): Promise<readonly FolderKept[]> =>
  invoke("plugin_folders_kept", {
    id,
    method: behind.method ?? null,
    path: behind.path ?? null,
  });

export const pluginKnock = (id: string, path?: string): Promise<void> =>
  invoke("plugin_knock", { id, path: path ?? null });

export const openFilesSettings = (): Promise<void> => invoke("open_files_settings");

export type SettingValue = boolean | string | number | null;
export type SettingsHeld = Readonly<Record<string, SettingValue>>;

// The person's choices: only the window writes them, and Rust takes only what the plugin's schema takes.
export const pluginSettings = (id: string): Promise<SettingsHeld> =>
  invoke("plugin_settings", { id });

export const pluginSettingSet = (
  id: string,
  setting: string,
  value: SettingValue,
): Promise<SettingsHeld> => invoke("plugin_setting_set", { id, setting, value });

/** Null lets go of it. What comes back says only whether there is one. */
export const pluginSecretSet = (
  id: string,
  setting: string,
  value: string | null,
): Promise<SettingsHeld> => invoke("plugin_secret_set", { id, setting, value });

/** The ids of the lists the plugin reads or writes tasks in. */
export const pluginSettingLists = (id: string): Promise<string[]> =>
  invoke("plugin_setting_lists", { id });

/** Takes back what that ticket stands for: Rust judges whether it still can, and writes nothing else. */
export const pluginUndo = (ticket: string): Promise<void> => invoke("plugin_undo", { ticket });

export const pluginUndoForget = (tickets: readonly string[]): Promise<void> =>
  invoke("plugin_undo_forget", { tickets });

export const pluginCancel = (id: string, call: string): Promise<void> =>
  invoke("plugin_cancel", { id, call });

// Only once the person said yes: Rust takes from these names no more than the installed package gives.
export const pluginLinkedApprove = (id: string, patterns: readonly string[]): Promise<void> =>
  invoke("plugin_linked_approve", { id, patterns });

// The yes to the proposal that ticket showed: Rust judges it all again and writes nothing else.
export const pluginLinkedYes = (id: string, ticket: string): Promise<void> =>
  invoke("plugin_linked_yes", { id, ticket });

export const pluginAgentsYes = (id: string, ticket: string): Promise<void> =>
  invoke("plugin_agents_yes", { id, ticket });

// What was made, and the files that were left as they were.
export interface AgentsWritten {
  readonly id: string | null;
  readonly left: readonly string[];
  // Names what the one document it changed says now.
  readonly print?: string;
  // Every document a call over documents made, in the order it asked for them.
  readonly docs?: readonly string[];
}

/** What the person is shown before a call over documents writes any for an assistant. The plugin was only refused. */
export const pluginDocsShown = (id: string, method: string, args: unknown): Promise<unknown> =>
  invoke("plugin_docs_shown", { id, method, args: args ?? null });

export const pluginAgentsWrite = (id: string, ticket: string): Promise<AgentsWritten> =>
  invoke("plugin_agents_write", { id, ticket });

export const pluginAgentsHook = (
  id: string,
  ticket: string,
  back: boolean,
): Promise<AgentsWritten> => invoke("plugin_agents_hook", { id, ticket, back });

export const pluginAgentsEntry = (id: string, ticket: string): Promise<AgentsWritten> =>
  invoke("plugin_agents_entry", { id, ticket });

// The yes to trying the hook that ticket showed; `call` names the run, so the window can stop it.
export const pluginAgentsTry = (
  id: string,
  ticket: string,
  call: string,
  apart: boolean,
): Promise<HookRan> => invoke("plugin_agents_try", { id, ticket, call, apart });

// What the person approved, and where it is on this computer: null when it has no such place now.
export interface LinkedApproval {
  readonly pattern: string;
  readonly at: string | null;
  // Other approved names that reach this one too: taken back alone, the plugin still gets to it.
  readonly inside: readonly string[];
}

export const pluginLinkedApproved = (id: string): Promise<readonly LinkedApproval[]> =>
  invoke("plugin_linked_approved", { id });

export const pluginLinkedWithdraw = (id: string, pattern: string): Promise<void> =>
  invoke("plugin_linked_withdraw", { id, pattern });

export const pluginsInForce = (): Promise<OpenPlugin[]> => invoke("plugins_in_force");

// Whether some plugin keeps the folder of the agents, so Tisty keeps their files up to date.
export const agentsKept = (): Promise<boolean> => invoke("agents_kept");

// The yes to the script that ticket showed, which runs now; `call` names the run, so the window can stop it.
export const pluginProcessYes = (
  id: string,
  ticket: string,
  call: string,
  apart: boolean,
): Promise<ProcessRan> => invoke("plugin_process_yes", { id, ticket, call, apart });

export interface PluginRun {
  readonly run: string;
  readonly plugin: string;
  readonly name: string;
  readonly script: string;
}

export const pluginRuns = (): Promise<readonly PluginRun[]> => invoke("plugin_runs");

export const pluginRunStop = (run: string): Promise<void> => invoke("plugin_run_stop", { run });

export const pluginCopy = (
  id: string,
  content: { readonly text: string } | { readonly png: readonly number[] },
): Promise<null> => invoke("plugin_copy", { id, content });

export const pluginSave = (
  id: string,
  name: string,
  kind: SaveKind,
  bytes: readonly number[],
): Promise<Answered> => invoke("plugin_save", { id, name, kind, bytes });

/**
 * A file as the plugin made it, which Tisty judges before it asks the person where, or the table to write it from.
 * Bytes come in base64, and a table as JSON.
 */
export const pluginSaveMade = (
  id: string,
  name: string,
  kind: SaveKindNext,
  made: { readonly text: string } | { readonly bytes: string } | { readonly table: string },
): Promise<Answered> => invoke("plugin_save_made", { id, name, kind, made });

// By document, the plugins its blocks may go to: Rust judges, and the window lends to nobody else but Tisty's own.
export const pluginBlocksLent = (
  files: readonly string[],
): Promise<Readonly<Record<string, readonly string[]>>> => invoke("plugin_blocks_lent", { files });

export const pluginBlockOrder = (): Promise<number> => invoke("plugin_block_order");

export interface PluginStarted {
  readonly source: string;
  readonly fence: string;
  /** What goes over the title, in a document started whole. */
  readonly header?: string;
}

export const pluginStart = (
  plugin: string,
  create: string,
  start: string,
  tongue: string,
): Promise<PluginStarted> => invoke("plugin_start", { plugin, create, start, tongue });

export const pluginsOpen = (): Promise<OpenPlugin[]> => invoke("plugins_open");

// The officials the person turned off or removed, where plugins can run.
export const officialsWent = (): Promise<readonly Official[]> => invoke("officials_went");

// The officials this copy of Tisty carries and the person kept on.
export const officialsCarried = (): Promise<readonly Official[]> => invoke("officials_carried");

// Whether this computer can run any plugin at all.
export const pluginsRun = (): Promise<boolean> => invoke("plugins_run");

// What the plugins the person wants on add to the quick capture, open or not.
export const pluginCaptures = (): Promise<readonly CaptureModes[]> => invoke("plugin_captures");

// Settles once the plugin says it wrote the words; refused, they are still the person's to send again.
export const pluginCapture = (plugin: string, mode: string, text: string): Promise<void> =>
  invoke("plugin_capture", { plugin, mode, text });

/** Whether these words, handed over at that moment, are already where the plugin writes. */
export const pluginCaptureWritten = (
  plugin: string,
  text: string,
  since: number,
): Promise<boolean> => invoke("plugin_capture_written", { plugin, text, since });

// Said by the main window, which runs the plugin, for the capture that waits on it.
export const pluginCaptured = (ticket: string, ended: CaptureEnded): Promise<void> =>
  invoke("plugin_captured", { ticket, ended });

// Rust keeps each plugin's count of failures: it says whether to go on, stop it, or open it again from the installer.
export const pluginFailed = (
  id: string,
  fault: string,
): Promise<"again" | "stopped" | "restored"> => invoke("plugin_failed", { id, fault });

/** Whether it is out for failing or because the directory withdrew it, and not because the person turned it off or removed it. */
export const pluginStoppedByTisty = (id: string): Promise<boolean> =>
  invoke("plugin_stopped_by_tisty", { id });

export const pluginWorked = (id: string): Promise<void> => invoke("plugin_worked", { id });

/** A page that had missed that many pings answers again. */
export const pluginAnswered = (id: string, missed: number): Promise<void> =>
  invoke("plugin_answered", { id, missed });

/** What a plugin changed of one of its own entries; one it left as declared is not listed. */
export interface ItemNow {
  readonly plugin: string;
  readonly kind: "view" | "bar" | "row";
  readonly id: string;
  readonly hidden: boolean;
  readonly disabled: boolean;
  readonly active: boolean;
  readonly count: number;
  /** What the number says, for who asks. */
  readonly countLabel?: string;
}

export interface Lent {
  readonly src: string;
  /** Whether it is the page that plays the file, for a frame, and not the file. */
  readonly framed: boolean;
  readonly wide: number | null;
  readonly tall: number | null;
}

/** Where the frames of that plugin show each file, or null for one that is not shown or that this computer does not hold whole. */
export const pluginMedia = (
  plugin: string,
  names: readonly string[],
): Promise<readonly (Lent | null)[]> => invoke("plugin_media", { plugin, names });

export const pluginItems = (): Promise<ItemNow[]> => invoke("plugin_items");
export const pluginItemsForget = (id: string): Promise<void> =>
  invoke("plugin_items_forget", { id });
/** Lets go of what each number says, leaves the number and answers which plugins showed one. */
export const pluginItemsUnlabel = (): Promise<string[]> => invoke("plugin_items_unlabel");

/** What a menu opens on, with the type each plugin that may read it knows it by; the others are left out. */
export interface Seen {
  readonly locked: boolean;
  readonly archived: boolean;
  readonly by: Readonly<Record<string, string | null>>;
}

export const pluginSees = (at: BarPlace, id: string): Promise<Seen> =>
  invoke("plugin_sees", { at, id });

/** The options that wait for what this very document says, or for a folder the person gave the plugin. */
export type BarsMet = Readonly<Record<string, readonly string[]>>;

export const pluginBarsMet = (
  at: BarPlace,
  id: string,
  plugins: readonly string[],
): Promise<BarsMet> => invoke("plugin_bars_met", { at, id, plugins });

export const pluginRound = (id: string): Promise<void> => invoke("plugin_round", { id });
export const pluginRoundHeld = (id: string): Promise<void> => invoke("plugin_round_held", { id });

// Rust holds which block a window opened: from there it only names what to do, and the text to write.
export type BlockAsked =
  | {
      kind: "open";
      paper: { id: string; file: string; title: string; place: string };
      at: number;
      nth: number;
      source: string;
      plugin: string;
      language: string;
    }
  | { kind: "write"; now: string; over?: string }
  | { kind: "accept"; now: string; over?: string }
  | { kind: "unsaved"; unsaved: boolean }
  | { kind: "answers" }
  | { kind: "heard"; round: number };

export const pluginBlock = (asked: BlockAsked): Promise<string | null> =>
  invoke("plugin_block", { asked });

/** Where a script runs when it is not an empty folder of Tisty's, whether its plugin reads what it writes and what it is given. */
export interface RunWorks {
  readonly at?: string | null;
  /** Where that leads, when a link is on the way. */
  readonly leads?: string | null;
  readonly distro?: string | null;
  readonly user?: string | null;
  readonly output?: boolean;
  readonly vars?: Readonly<Record<string, string>>;
}

export type SendTo =
  | {
      readonly kind: "site";
      readonly host: string;
      readonly address: string;
      readonly verb: string;
      readonly from: string | null;
    }
  /** Its host is empty for what has no site, such as a mail to write. */
  | { readonly kind: "browser"; readonly host: string; readonly address: string }
  | ({
      readonly kind: "script";
      readonly name: string;
      readonly with: string;
      readonly seconds: number;
    } & RunWorks)
  | { readonly kind: "folder"; readonly at: string };

export interface SendItem {
  readonly what: "file" | "text" | "headers" | "user" | "script" | "input";
  readonly name: string;
  readonly weighs: number;
  readonly kind: "text" | "picture" | "bytes";
  /** What its first bytes say it is; none when they say nothing known. */
  readonly label: string | null;
  readonly misnamed: boolean;
  readonly lines: number;
  readonly begins: string;
}

export interface SendKey {
  /** None when it is in the address. */
  readonly item: number | null;
  readonly line: number | null;
  readonly named: string;
}

/** What a plugin wants to send off this computer or open in the browser, as Rust holds it. */
export interface PluginSend {
  readonly ticket: string;
  readonly plugin: Required<Pick<OpenPlugin, "id" | "name" | "provenance">>;
  readonly withdrawn: boolean;
  readonly to: SendTo;
  readonly items: readonly SendItem[];
  /** The first ones, and how many more there are. */
  readonly keys: readonly SendKey[];
  readonly keysMore: number;
  readonly withKey: string | null;
  /** Whether it opens a link the person pressed, and the site they may let through from now on. */
  readonly link: boolean;
  /** Whether the plugin gave the words it is in, which no document says. */
  readonly ownWords: boolean;
  readonly site: string | null;
}

export type SendWord = "no" | "yes" | "always";

export interface SendRow {
  readonly line: number;
  readonly goesOn: boolean;
  readonly key: boolean;
  readonly text: string;
}

export interface SendPiece {
  readonly page: number;
  readonly of: number;
  readonly rows: readonly SendRow[];
}

export const pluginSend = (): Promise<PluginSend | null> => invoke("plugin_send");

export const pluginSendAnswer = (ticket: string, word: SendWord): Promise<void> =>
  invoke("plugin_send_answer", { ticket, word });

export const pluginSendPiece = (ticket: string, item: number, page: number): Promise<SendPiece> =>
  invoke("plugin_send_piece", { ticket, item, page });

export const pluginSendFind = (
  ticket: string,
  item: number,
  sought: { readonly line: number } | { readonly words: string; readonly after: number | null },
): Promise<number | null> => invoke("plugin_send_find", { ticket, item, ...sought });

export const pluginSendPicture = (ticket: string, item: number): Promise<string | null> =>
  invoke("plugin_send_picture", { ticket, item });
