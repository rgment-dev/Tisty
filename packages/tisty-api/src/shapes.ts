// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
/**
 * What comes with something that is not here: what Tisty lacks, or when a plugin can share again.
 */
export interface AbsentData {
  /** What Tisty lacks, when it is Tisty that refuses. */
  readonly lacks?: Lacks;
  /** The instant to try again, as 2026-12-21T18:08:00Z, when it is the plugin that refuses. */
  readonly untilAt?: string;
}

/** How what Tisty asked the person ended. */
export type Answer =
  /** The person said yes, and it was done. */
  | "done"
  /** The person said no, which is no error. */
  | "declined"
  /** The person said yes, and it could not be done. Tisty has already told them why. */
  | "failed";

/** How a question to the person ended. */
export interface Answered {
  /**
   * Done when they said yes and it was done, declined when they said no, and failed when they said
   * yes and it could not be done.
   */
  readonly answer: Answer;
}

/** Whether it can still be given. */
export type Ask =
  /** Tisty can still ask for it. A gesture, the person gives by pressing something. */
  | "now"
  /** It was said no to, and changes only in Tisty's settings or in the system's own. */
  | "settings"
  /** Nothing the person is asked would give it. */
  | "never";

/** What became of a task or a document, by how it stood and how it stands. */
export type Became =
  /** A task or a document the plugin may read is there now. */
  | "created"
  /** Something of it changed: read it again. */
  | "changed"
  /** It was closed as done. */
  | "closed"
  /** It is open again. */
  | "reopened"
  /** It was deleted, hidden or dropped, or left what the plugin may read; never which. */
  | "removed";

/** Words that may be cut. */
export interface Body {
  /** Whether there was more than fits. */
  readonly cut: boolean;
  /** The words, up to 200,000 characters. */
  readonly text: string;
}

/** Whose yes is missing. */
export type By =
  /** The person did not give the plugin this permission. */
  | "person"
  /** The system does not let Tisty through. */
  | "system"
  /** This system has no such thing. */
  | "nowhere";

/** How a round of sync ended. */
export type Carried =
  /** What another computer wrote arrived. */
  | "came"
  /** What this one wrote went out. */
  | "sent"
  /** Both. */
  | "both"
  /** There was nothing to carry. */
  | "same"
  /** A round was under way already, so this one did not set out. */
  | "busy"
  /** This computer syncs through nothing. */
  | "off"
  /**
   * Tisty does not sync right now: it is paused or offline, a choice or a limit waits, or the round
   * could not finish.
   */
  | "held";

/** Why what a call names does not admit it. */
export type Cause =
  /** Its text holds a password or a key Tisty knows. */
  | "secret"
  /** A link lies on the way to the file. */
  | "link"
  /** The file is not UTF-8 text. */
  | "not-text"
  /**
   * By what it is, or as it stands, it does not take it. Of a file outside Tisty that the plugin
   * may not read, nothing else is told.
   */
  | "change"
  /**
   * The person has saved no secret there, or saved it for another host. Tell them, and offer to
   * open the plugin's settings.
   */
  | "unset";

/** What comes with a call Tisty finds unfit. */
export interface CauseData {
  /** Which of them it is. */
  readonly cause: Cause;
}

/** What comes with a write on a document that says something else by now. */
export interface ChangedData {
  /** Names what the document says now. */
  readonly print: string;
}

/** An alarm of the plugin. */
export interface ClockAlarm {
  /** Which one, as clock.set named it. */
  readonly alarm: string;
  /** How often it wakes the plugin, or null for once. */
  readonly every: ClockEvery | null;
  /** When it wakes it next, in the person's own time, as 2026-12-21T09:30. Null while it is off. */
  readonly next: string | null;
  /** Whether the person turned it off in Settings. Only they turn it on again. */
  readonly off: boolean;
}

/** How often to wake. */
export interface ClockEvery {
  /** How many of them go by each time. */
  readonly count: number;
  /** Of what. */
  readonly unit: ClockUnit;
}

/** A length of time. */
export type ClockUnit =
  /** A minute. */
  | "minute"
  /** An hour. */
  | "hour"
  /** A day, whatever the clocks do that night. */
  | "day"
  /** A week. */
  | "week"
  /** A month. One with no such day takes its last. */
  | "month";

/** When to wake. */
export interface ClockWhen {
  /** When, in the person's own time, as 2026-12-21T09:30. A day alone is its first minute. */
  readonly at: string;
  /** How often from then on. Left out, once. */
  readonly every?: ClockEvery;
}

/** How a header says whose computer its document is for. */
export interface ComputerMark {
  /** How it says it, with {computer} where it names the computer, as on-{computer}. */
  readonly as: string;
  /** The field that says it. */
  readonly field: string;
}

/** Whose computer a folder is for. */
export type ComputerOf =
  /** This one. */
  | "this"
  /** None in particular. */
  | "everyone";

/** Whether a name was let go. */
export interface Deleted {
  /** False when there was nothing under that name. */
  readonly deleted: boolean;
}

/** A program the plugin asked about. */
export interface DeviceProgram {
  /** Whether it is on this computer. */
  readonly found: boolean;
  /** Its name, as the plugin said it. */
  readonly name: string;
}

/** What a plugin may hear of. */
export type EventKind =
  /** Tasks, their steps, notes and records, and the lists. */
  | "tasks"
  /** Documents and folders. */
  | "docs"
  /** What links what. */
  | "links"
  /**
   * A round of the sync brought something, or the person let AI assistants in Tisty or shut them
   * out, as doorOpen tells in agents.check.
   */
  | "sync"
  /** What mirror.list answers the plugin. Since 1.1. */
  | "mirrors"
  /** What reviews.list answers the plugin. Since 1.1. */
  | "reviews";

/** What a header says, by the name of each field, as docs.setFields takes it. */
export type FieldsRead = Readonly<Record<string, string | number | boolean | readonly string[]>>;

/** Which documents: those that meet all of what it says. */
export interface Filter {
  /**
   * What else a field may say, by its name, beside what fields asks of it: words or patterns, up to
   * 20, or none. A document where it says anything else is held, neither in nor out, as a later
   * version may write what this one does not know. So is one where it says two things that fit what
   * fields or marked ask of it.
   */
  readonly beside?: Readonly<Record<string, readonly string[]>>;
  /** Whose computer its folder is for, any of these. Left out, any computer. */
  readonly computers?: readonly ComputerOf[];
  /**
   * What its fields say, each the very same words or words with named parts, as {who}/notes/{name}.
   * A part takes no /, and only the last one, as {name...}, takes the rest. Several are any of
   * them, with the same parts.
   */
  readonly fields?: Readonly<Record<string, string | readonly string[]>>;
  /** The id of a folder, for what is in it and in those below it. */
  readonly folder?: string;
  /**
   * The fields that tell which document goes before the others of its group in a tree. It leaves
   * none out, and changes nothing in docs.list, docs.search or links.getNetwork.
   */
  readonly head?: Readonly<Record<string, string | readonly string[]>>;
  /**
   * Any of these types: one of Tisty, one that a plugin writes, or doc for what docs.get tells doc
   * as its kind: a document of none, or of a type only other plugins write.
   */
  readonly kinds?: readonly string[];
  /** Whether only those first kept in Tisty on this computer, wherever they are now. */
  readonly madeHere?: boolean;
  /**
   * What in its header also says whose computer it is for. One that has that field goes only where
   * its folder says the same computer, or none when the field names none. One without it goes as
   * its folder. It counts only with computers.
   */
  readonly marked?: ComputerMark;
  /** The id of a document, for its pages. */
  readonly parent?: string;
  /** The tags it wears, all of them, without #. */
  readonly tags?: readonly string[];
}

/** What a plugin tells when a limit keeps it from sharing. */
export interface FullData {
  /** Which limit it is. */
  readonly kind: FullKind;
  /** The instant to try again, as 2026-12-21T18:08:00Z. */
  readonly untilAt?: string;
}

/** Which limit was reached. */
export type FullKind =
  /** What the person may share in a while. */
  | "quota"
  /** What the service holds. */
  | "full";

/** A path from where it starts, with /. It goes neither up nor elsewhere. */
export type Inside = string;

/** What comes with an invalid call. */
export interface InvalidData {
  /** The argument that is missing, unknown, or not what the method takes. */
  readonly field: string;
}

/** Whether a call would go through. */
export interface Lacking {
  /**
   * Whether the person lets AI assistants in Tisty: never which ones, nor how they are set. Null
   * when the plugin may not know, as it holds none of docs.read, docs.private, activity.read and
   * agents.read.
   */
  readonly assistants: boolean | null;
  /** What the call would lack now, or null when nothing. */
  readonly lacks: Lacks | null;
}

/** What a refused call lacks. Tisty asks for it, never the plugin. */
export interface Lacks {
  /** Whether it can still be given. */
  readonly ask: Ask;
  /** Whose yes is missing. */
  readonly by: By;
  /**
   * The permission as the manifest names it or one of four others: hosts, a site the person did not
   * approve for the plugin; gesture, a click or a key of the person or a command they ran, right
   * before the call; folders, the files outside Tisty the system keeps to the person; and
   * notifications, the notices of Tisty, turned off by the system or by the person.
   */
  readonly permission: string;
}

/** What comes with a call refused for something it lacks. */
export interface LacksData {
  /** What it lacks. */
  readonly lacks: Lacks;
}

/** What a plugin tells when it cannot share for now. */
export interface LaterData {
  /** The instant to try again, as 2026-12-21T18:08:00Z. */
  readonly untilAt?: string;
}

/** How one file of a question ended. */
export type LinkedAnswer =
  /** It was done, or a file the plugin wrote already says so. */
  | "done"
  /** The person said no, or left this one out. */
  | "declined"
  /** The person said yes, but the file or its document had moved while they looked. */
  | "changed"
  /** It could not be written, or not even be asked for. */
  | "failed"
  /**
   * It was not asked for: the document may not go there or holds a password or a key Tisty knows,
   * the plugin never wrote the file it would take away or settle, or something is wrong with the
   * file there, without saying what. Among others, also a file past the limit
   * eachFileTogetherBytes, 256 KB, which may still be asked for alone.
   */
  | "unfit"
  /**
   * It was not asked for: its document or copy is too large, or does not fit in the limit
   * togetherBytes, 4 MB, with those before it. The ones that fit are still asked for, and one left
   * out for that may be asked for alone.
   */
  | "too-big"
  /**
   * It was not asked for: the document or the copy is not there, or is out of the plugin's reach.
   */
  | "missing"
  /** It was not asked for: the system does not let Tisty through. */
  | "barred"
  /** It was not asked for: the plugin lacks the permission for what it would do there. */
  | "denied";

/** The names of files the plugin may use from now on. */
export interface LinkedApproved {
  /**
   * Failed when they said yes and Tisty could not keep it. Declined when the person said no to the
   * question, now or before, and also with nobody asked, when none is approved and none is left to
   * ask for: this computer may have no such place.
   */
  readonly answer: Answer;
  /** The approved ones, each as the manifest gives it. */
  readonly approved: readonly string[];
}

/** A copy Tisty kept of a file before it wrote over it. */
export interface LinkedBackup {
  /** How many bytes it holds. */
  readonly bytes: number;
  /** Its number, to put it back with linked.resolve. */
  readonly copy: number;
  /** Whether it is kept for good. */
  readonly pinned: boolean;
  /** When it was kept, or null when that is not known. */
  readonly savedAt: string | null;
}

/** How the files of a question ended. */
export interface LinkedChanged {
  /** How they ended, taken together. */
  readonly answer: LinkedOutcome;
  /** Each file, in the order the call gave them. */
  readonly items: readonly LinkedEnded[];
}

/** What to do with a file outside Tisty. */
export type LinkedDo =
  /** Writes the words of a document there. */
  | "write"
  /** Takes away a file the plugin wrote. */
  | "delete";

/** How one file ended. */
export interface LinkedEnded {
  /** How it ended. */
  readonly answer: LinkedAnswer;
  /** The file, as the call named it. */
  readonly path: string;
}

/** A file outside Tisty the person approved on this computer. */
export interface LinkedFile {
  /** How many bytes it holds. */
  readonly bytes: number;
  /** The file, from the base its name starts at. Never where it is on the disk. */
  readonly path: string;
}

/** Which side of a file that moved outside is kept. */
export type LinkedKeep =
  /** What the file says now goes into its document, which docs.write must reach. */
  | "file"
  /** One of the copies kept of it goes back over the file. */
  | "copy"
  /** The file is left as it is, and Tisty forgets the plugin wrote it. There is nothing to ask. */
  | "neither";

/** The files outside Tisty the plugin may read. */
export interface LinkedList {
  /** The files, by name. */
  readonly items: readonly LinkedFile[];
  /** Whether there are more than the ones it goes through. */
  readonly more: boolean;
  /**
   * The approved names the system keeps from Tisty, whole or in part: what they hold is missing
   * from items. It comes only when there is one.
   */
  readonly barred?: readonly string[];
}

/** One file to settle. */
export interface LinkedMove {
  /** Which side is kept. */
  readonly keep: LinkedKeep;
  /** The file, under a name the person approved. */
  readonly path: string;
  /**
   * The number of the copy, as linked.check tells it. Only to put one back, and then it is needed.
   */
  readonly copy?: number;
}

/** How the files of a question ended, taken together. */
export type LinkedOutcome =
  /** At least one of them was done. */
  | "done"
  /** None was done, and the person said no to at least one. */
  | "declined"
  /** None was done, and the person said no to none: each item tells why. */
  | "failed";

/** Where a file stands against what Tisty last wrote there for the plugin. */
export type LinkedState =
  /** The plugin never wrote it, whether or not there is one on the disk. */
  | {
      readonly kind: "unwritten";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** It says what its document says. */
  | {
      readonly kind: "synced";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** Its document changed, and the file has not been written since. */
  | {
      readonly kind: "pending";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** The file and its document both changed. */
  | {
      readonly kind: "both";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** The file changed outside Tisty. */
  | {
      /** Whether the file is gone. */
      readonly gone: boolean;
      readonly kind: "outside";
      /** Whether there is a file whose words can be taken into the document. */
      readonly mine: boolean;
      readonly why?: never;
    }
  /** It is a link now, or lies behind one, and Tisty follows none. */
  | {
      readonly kind: "linked";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** Tisty cannot read it. */
  | {
      readonly kind: "unreadable";
      /** Why not. */
      readonly why: LinkedWhy;
      readonly gone?: never;
      readonly mine?: never;
    };

/** How a file the plugin wrote stands. */
export interface LinkedStatus {
  /** The copies kept of it. */
  readonly copies: readonly LinkedBackup[];
  /** The id of the document it was written from, or null when the plugin never wrote it. */
  readonly doc: string | null;
  /** The file, as linked.list names it. */
  readonly path: string;
  /** Where it stands. */
  readonly state: LinkedState;
}

/** What a file outside Tisty says. */
export interface LinkedText {
  /** Its text. It always comes whole. */
  readonly body: Body;
  /** The file, as linked.list names it. */
  readonly path: string;
}

/** Why a file the plugin wrote cannot be read. */
export type LinkedWhy =
  /** The system does not let Tisty through. */
  | "barred"
  /** It is larger than Tisty takes. */
  | "too-big"
  /** It could not be read. */
  | "unreadable";

/** One file to write or to take away. */
export interface LinkedWrite {
  /** What to do with it. */
  readonly do: LinkedDo;
  /** The file, under a name the person approved. */
  readonly path: string;
  /** The id of the document whose words go there. Only to write, and then it is needed. */
  readonly doc?: string;
}

/** One page of a list that can be read to its end. */
export interface ListOfClockAlarm {
  /** What this page holds. */
  readonly items: readonly ClockAlarm[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfDeviceProgram {
  /** What this page holds. */
  readonly items: readonly DeviceProgram[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfKey {
  /** What this page holds. */
  readonly items: readonly string[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfLinkedStatus {
  /** What this page holds. */
  readonly items: readonly LinkedStatus[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfStoreCard {
  /** What this page holds. */
  readonly items: readonly StoreCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfWslDistro {
  /** What this page holds. */
  readonly items: readonly WslDistro[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** What comes with a change. */
export type LiveKind =
  /** The whole answer, in place of the one before. */
  | "whole"
  /**
   * Only the items that are new, or changed, since the one before. Only of what never loses nor
   * moves one. One with an id the page has takes its place.
   */
  | "more"
  /** Nothing more: it can no longer be read. The plugin need not drop it. */
  | "over";

/** Who did something. */
export interface MadeBy {
  /** Whose hand. */
  readonly kind: Maker;
  /** What the plugin or the agent is called, or null. */
  readonly name: string | null;
}

/** Whose hand did something. */
export type Maker =
  /** The person's. */
  | "person"
  /** A plugin's. */
  | "plugin"
  /** An agent's. */
  | "agent"
  /** It came from outside Tisty. */
  | "outside";

/**
 * One of the permissions a manifest may ask for more than once, told apart by the one field it
 * narrows it with. Empty, the
one it does not narrow.
 */
export interface Narrowed {
  /** What it hears of. */
  readonly event?: string;
  /** The folder of the person's. */
  readonly folder?: string;
  /** One of the sites. */
  readonly host?: string;
  /** The type of document, such as diary. */
  readonly kind?: string;
  /** The list of tasks. */
  readonly list?: string;
  /** The folder of Tisty's own. */
  readonly root?: string;
}

/** What a notice opens when it is pressed. */
export type NoticeKind =
  /** A task. It needs ui.open. */
  | "task"
  /** A document. It needs ui.open. */
  | "doc"
  /** One of the plugin's own views. It needs ui.views. */
  | "view";

/** Where a notice takes the person. */
export interface NoticeOpens {
  /** Its id, or that of the view in the manifest. */
  readonly id: string;
  /** What it opens. */
  readonly kind: NoticeKind;
}

/** How opening something of Tisty's ended. Never what the person saw there. */
export interface Opened {
  /** How it ended. */
  readonly answer: Outcome;
}

/** How a write or a question to the person ended. None of them is an error. */
export type Outcome =
  /** It is done. */
  | "done"
  /** It is kept, and nothing changes until the person decides. reviews.list tells it. */
  | "waiting"
  /** The person said no. */
  | "declined";

/** Which page of the plugin this is. */
export type PageKind =
  /** The one that runs out of sight and hears the commands. */
  | "main"
  /** A view of the sidebar. */
  | "view"
  /** A block inside a document. */
  | "block"
  /** The window of its own of a block. */
  | "block-window"
  /** A block drawn as an image, out of sight. */
  | "block-picture"
  /** A document of a type the plugin shows whole. */
  | "sheet"
  /** A card over a document of the AGENTS folder, and over no other. */
  | "card"
  /** What shows on opening a folder of Tisty's own that the plugin keeps. */
  | "folder";

/** What to record. */
export type Recorded =
  /** Sound, from the microphone. */
  | "sound"
  /** One photo, from the camera. */
  | "photo";

/** Why a call was refused. None of them counts against the plugin. */
export type Refusal =
  /** The message is not JSON. Tisty lets the page go. */
  | "unreadable"
  /** The message is JSON, but no call: it has no method, or no id that serves. */
  | "malformed"
  /** Tisty has no such method, or this page may not call it. */
  | "unknown"
  /** The arguments are not what the method takes. */
  | "invalid"
  /** Tisty could not do it. */
  | "failed"
  /** A permission is missing, or a click of the person is: data.lacks tells which. */
  | "denied"
  /** Too many calls of the plugin are running, or it asks again too soon. */
  | "busy"
  /** The call took longer than its limit. */
  | "timeout"
  /**
   * The call was let go before its answer came: its page, its plugin or a permission it ran on is
   * gone.
   */
  | "stopped"
  /** The person turned assistants off in Settings, Agents, so no plugin writes tasks either. */
  | "agents-off"
  /** What the plugin may keep, or do in a day, is at its limit. */
  | "full"
  /** The person has not approved that file outside Tisty. */
  | "unapproved"
  /**
   * What it names is not there, or is out of the reach of the plugin, which Tisty never tells
   * apart.
   */
  | "missing"
  /** It is larger than Tisty takes, or the whole message is. */
  | "too-big"
  /** What it names is in reach and does not admit it: data.cause tells why. */
  | "unfit"
  /** It changed meanwhile, so nothing was written over it. */
  | "changed"
  /** It is locked, put away or closed. */
  | "locked"
  /** Another computer may hold something newer, or the text has not come down from it yet. */
  | "behind"
  /** The system does not let Tisty through. */
  | "barred"
  /** This system has no such thing. */
  | "absent"
  /** What it names is not running, and Tisty does not start it only to read it. */
  | "not-running"
  /**
   * The person turned off in Settings what this call needs. Only a call that names it among its own
   * refusals says it.
   */
  | "off"
  /** The person said no, so nothing was done. Do not ask again by yourself. */
  | "declined";

/** What came of a round of sync. */
export interface RoundRun {
  /** How it ended, never what moved. */
  readonly carried: Carried;
}

/** What comes with every refusal. */
export interface SaidData {
  /**
   * Tisty's own words for it, in the person's language, to be shown as they are. Decide on the
   * message, never on these: they change with the language and from one version to another.
   */
  readonly said: string;
}

/** How a page of the settings of Tisty stands. */
export interface SectionChecked {
  /** Its state, or null for a page with nothing to turn on or off. */
  readonly state: SectionState | null;
}

/** How what a page of the settings of Tisty turns on stands. */
export type SectionState =
  /** Something of it is on. */
  | "on"
  /** It waits for the person there. */
  | "asks"
  /** None of it is on. */
  | "off";

/** A page of the settings of Tisty. */
export type SettingsSection =
  /** What Tisty writes for the agents of this computer, and in whose folders. */
  | "agents"
  /** How Tisty looks, and its language. Since 1.1. */
  | "window"
  /** When and how Tisty tells the person of something. Since 1.1. */
  | "notices"
  /** How documents are written and signed. Since 1.1. */
  | "writing"
  /** What Tisty keeps on this computer, and how much it weighs. Since 1.1. */
  | "storage";

/** How a write ended. */
export interface Settled {
  /** How it ended. */
  readonly answer: Outcome;
  /**
   * Names what the one thing it wrote said once it was written, to send with the next write. Null
   * when there is none, or several.
   */
  readonly print: string | null;
  /** What reviews.open takes to show it, while it waits. Null otherwise. */
  readonly review: string | null;
  /** What it made or changed, once done. Empty otherwise. */
  readonly things: readonly Thing[];
}

/** What the plugin shared. */
export interface ShareMade {
  /**
   * An https address with no port and no user, on a host approved for network.fetch. Tisty refuses
   * any other.
   */
  readonly link: string;
  /** The plugin's own name for the share, which Tisty gives back in the other calls. */
  readonly share: string;
}

/** Where a share is now. */
export interface ShareRenewed {
  /** An address held to the same as the one of share.create. */
  readonly link: string;
}

/** How a share stands. */
export interface ShareStanding {
  /** Whether its link still opens the document. */
  readonly live: boolean;
}

/** The document a page is of. */
export interface SheetParent {
  /** The id of the document. */
  readonly id: string;
  /** Its title, or null when it has none. */
  readonly title: string | null;
}

/** Whether a notice went out. */
export interface Shown {
  /** False when the person is in focus mode: say it in the plugin's own page. */
  readonly shown: boolean;
}

/** Something the plugin keeps, with its name and its place. */
export interface StoreCard {
  /** The name it is kept under. */
  readonly key: string;
  /** What it hangs from, or null when it hangs from nothing. */
  readonly of: Thing | null;
  /** Whether it goes to the person's other computers. */
  readonly synced: boolean;
  /** What was kept. */
  readonly value: unknown;
}

/** What the plugin kept under a name. */
export interface Stored {
  /** What was kept, or null when there is nothing. */
  readonly value: unknown;
}

/** How this computer syncs. */
export type SyncMode =
  /** Through nothing. */
  | "off"
  /** Through a folder the person chose. */
  | "folder"
  /** Through the cloud. */
  | "cloud";

/** How this computer syncs, and when it last did. */
export interface SyncState {
  /** When it last did, or null when it never has or does not sync. */
  readonly lastAt: string | null;
  /** How it syncs. */
  readonly mode: SyncMode;
}

/** One task or one document that changed. */
export interface TaskChange {
  /** What became of it. */
  readonly change: Became;
  /** The id of the task or the document. */
  readonly id: string;
}

/** Words of the plugin, drawn. */
export interface TextDrawn {
  /** Its HTML, ready to put on the page. */
  readonly html: string;
}

/**
 * One thing of the person's or of the plugin's. A call that takes any of several kinds of thing
 * takes them this way, and says which; one that takes a single kind asks for its id alone. Naming
 * one gives no right over it: a call never hands over what the plugin could not read by itself.
 */
export type Thing =
  /** A document, or one entry of it. */
  | {
      /** The id of the document, as docs.list gives it. */
      readonly doc: string;
      /** One of its entries, as docs.listEntries names it. */
      readonly entry?: string;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** A task. */
  | {
      /** The id of the task, as tasks.list gives it. */
      readonly task: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** A folder of Tisty. */
  | {
      /** The id of the folder, as docs.listFolders gives it. */
      readonly folder: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** A place outside Tisty the person chose, or a file or a folder in it. */
  | {
      /** The place, as places.list names it. Never where it is. */
      readonly place: string;
      /**
       * The file or the folder in it, by its path from the place, with /. Left out, the place
       * itself.
       */
      readonly file?: Inside;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** A file kept inside Tisty. */
  | {
      /** The file, as files.list names it. */
      readonly attached: Inside;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** What the plugin keeps for itself. */
  | {
      /** Its key, as store.set took it. */
      readonly own: string;
      /** It as it was then, by the name history.list gives that version. */
      readonly version?: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** A conversation with an agent. */
  | {
      /** The conversation, by its id. */
      readonly talk: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly review?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** What waits for the person to decide: what is proposed, or a file of a mirror. */
  | {
      /** Which one, as reviews.list names it. */
      readonly review: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly script?: never;
      readonly text?: never;
    }
  /** A script of the plugin's own that the person approved. */
  | {
      /** Its name, as processes.keep took it. */
      readonly script: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly text?: never;
    }
  /** Loose words, which are nowhere yet. */
  | {
      /** The words. */
      readonly text: string;
      readonly doc?: never;
      readonly entry?: never;
      readonly version?: never;
      readonly task?: never;
      readonly folder?: never;
      readonly file?: never;
      readonly place?: never;
      readonly attached?: never;
      readonly own?: never;
      readonly talk?: never;
      readonly review?: never;
      readonly script?: never;
    };

/** What a plugin says with words it did not keep. */
export interface UnfitData {
  /**
   * Why, on one line of up to 200 characters. Only a plugin sends it, in answer to capture.keep.
   */
  readonly reason: string;
}

/** What the plugin watches from now on. */
export interface Watching {
  /** Its name, which live.changed says each time. */
  readonly watch: string;
}

/** A Linux the person has on Windows. */
export interface WslDistro {
  /** Its id, which stays when it is renamed. */
  readonly id: string;
  /** What it is called. */
  readonly name: string;
  /** Whether it is running now. Asking never starts it. */
  readonly running: boolean;
}
