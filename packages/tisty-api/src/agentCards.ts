// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { Answer, Body } from "./shapes";

/** What a proposal over a hook is compared with. */
export type AgentAgainst =
  /** The script registered here. */
  | "registered"
  /** The words approved. */
  | "approved";

/** Words that wait for the person to approve them. What they say agents.getChanges tells. */
export interface AgentAgreeing {
  /** What was approved before. */
  readonly approved: AgentApproved;
  /** Whose hand wrote them. */
  readonly hand: AgentHand;
}

/** What the person approved before. */
export type AgentApproved =
  /** Nothing of it. */
  | "never"
  /** Other words, which Tisty keeps. */
  | "kept"
  /** Something, on another computer. */
  | "elsewhere";

/** A copy Tisty kept of a file before it wrote over it. */
export interface AgentBackup {
  /** How many bytes it holds. */
  readonly bytes: number;
  /** Its number, as agents.getCopy and agents.keep take it. */
  readonly copy: number;
  /** Whether it is kept for good. */
  readonly pinned: boolean;
  /** When it was kept, or null when that is not known. */
  readonly savedAt: string | null;
}

/** What waits for a yes of the person in a document. */
export interface AgentChanges {
  /** The change an assistant proposed, or null. */
  readonly proposal: AgentWords | null;
  /** The words the person has not approved, or null. */
  readonly unagreed: AgentWords | null;
}

/**
 * An assistant that worked on a task. Two sessions of one client on one computer are told as one.
 */
export interface AgentClient {
  /** When it first wrote there. */
  readonly firstAt: string;
  /** When it last did. */
  readonly lastAt: string;
  /** Its name, or null when it said none. */
  readonly name: string | null;
  /** How many notes it left. */
  readonly notes: number;
  /** How many records it filed. */
  readonly records: number;
}

/** What a file, or a copy kept of it, says. */
export interface AgentCopy {
  /** Its text. It always comes whole. */
  readonly body: Body;
}

/**
 * How a document of Agents stands on this computer. It never says what a file outside Tisty says.
 */
export interface AgentDoc {
  /** The names of the ones it is for that are not on this computer. */
  readonly absent: readonly string[];
  /** Words that wait for the person to approve them, or null. */
  readonly agreeing: AgentAgreeing | null;
  /** The document itself. */
  readonly called: AgentNamed;
  /** Whether an assistant takes the rule only copied by hand, as Tisty writes no file for it. */
  readonly clipboard: boolean;
  /** Whether it reads as code. */
  readonly code: boolean;
  /** The ids of the assistants a rule can be copied to with agents.copyRule. */
  readonly copyTo: readonly string[];
  /**
   * Whether the person turned Agents off as a whole here, so no assistant can be turned on alone.
   */
  readonly folderOff: boolean;
  /** Whether this computer writes it. */
  readonly here: AgentHere;
  /** What it carries. */
  readonly kind: AgentKind;
  /** The name to show for it. */
  readonly label: string;
  /**
   * Whom it is for: global for all of them, shared for a skill of the folder several read, or the
   * id of an assistant.
   */
  readonly level: string;
  /** The name of whom it is for, or null when its level is global or shared. */
  readonly levelName: string | null;
  /** The names of the assistants on this computer that do not get it. */
  readonly missed: readonly string[];
  /** The name its file has. */
  readonly name: string;
  /** The properties its file opens with. */
  readonly own: AgentFront;
  /** The files it is written to. */
  readonly places: readonly AgentPlace[];
  /** What names the words it was read from. */
  readonly print: string;
  /** A change of an assistant that waits, or null. */
  readonly proposal: AgentProposal | null;
  /** The documents that would write the same file here. */
  readonly rivals: readonly AgentNamed[];
  /** The names of the ones the person has not decided on. */
  readonly unasked: readonly string[];
  /** Who wrote its side when the file changed too, or null. */
  readonly wrote: AgentWrote | null;
}

/**
 * A rule, a skill, a hook or a memory an assistant proposed, with no document until the person
 * approves it.
 */
export interface AgentDraft {
  /** When it was proposed. */
  readonly at: string;
  /** Its id. */
  readonly id: string;
  /** What it would be. */
  readonly kind: AgentKind;
  /** The name the assistant gave it. */
  readonly name: string;
  /** What it says now: agents.resolveDraft asks for it. */
  readonly print: string;
  /** Who proposed it, or null when nobody can tell. */
  readonly via: string | null;
}

/** A property a file of an assistant opens with. */
export interface AgentField {
  /** Its name. */
  readonly name: string;
  /** What it says. */
  readonly value: string;
}

/** An assistant found on this computer. */
export interface AgentFound {
  /** Its id. */
  readonly id: string;
  /** Its name. */
  readonly name: string;
  /** Whether Tisty writes its files. */
  readonly on: boolean;
}

/** The properties a file of an assistant opens with. */
export interface AgentFront {
  /** What it is for, or null. */
  readonly about: string | null;
  /** The rest. */
  readonly fields: readonly AgentField[];
  /** The lines as they are when Tisty cannot tell them apart, or null. */
  readonly raw: string | null;
}

/** Whose hand wrote something. */
export type AgentHand =
  /** It was written on this computer. */
  | "here"
  /** It was written on another one. */
  | "elsewhere"
  /** An assistant or a plugin wrote it. */
  | "agent"
  /** An earlier version of it came back. */
  | "earlier"
  /** It changed outside Tisty. */
  | "outside";

/** Whether this computer writes a document of Agents, and if not, why. */
export type AgentHere =
  /** This computer writes it. */
  | "applied"
  /** It came from another computer and waits for the person. */
  | "waiting"
  /** They approved its words, and it still waits to apply here. */
  | "approved-waiting"
  /** They chose not to apply it here. */
  | "declined"
  /** It has words they have not approved. */
  | "not-agreed"
  /** An assistant put it there, so none reads it until the person moves it. */
  | "placed-by-agent"
  /** It is a memory of another computer. */
  | "other-memory"
  /** It belongs to another computer. */
  | "other-computer"
  /** It sits in the folder of one computer, and its text names another. */
  | "apart"
  /** What wrote its file here is gone or is another document, so they have to choose. */
  | "contested"
  /** Another document writes that file here. */
  | "aside"
  /** Agents does not carry it. */
  | "away"
  /** A hook that is not registered as it reads now. */
  | "hook-waiting"
  /** It is a hook registered here. */
  | "hook-registered"
  /** It is for an assistant this Tisty does not know. */
  | "newer";

/** Which side stays. */
export type AgentKeep =
  /** The document takes what the file says. */
  | "file"
  /** The file takes what the document says. */
  | "tisty"
  /** A copy kept of the file goes back over it. */
  | "copy"
  /** The skill the assistant already had there stays, and Tisty writes none over it. */
  | "theirs";

/** What a document of Agents carries. */
export type AgentKind = "rule" | "skill" | "memory" | "hook";

/** The last session that led a task, known on this computer alone and for a week. */
export interface AgentLead {
  /** When it last wrote the state of the task. */
  readonly at: string;
  /** Whether it still counts as leading. */
  readonly leading: boolean;
  /** Whether it is still open. */
  readonly open: boolean;
}

/** The button of the plugin the person pressed. */
export type AgentLeaning =
  /** The one to approve. */
  | "approve"
  /** The one to discard. */
  | "discard";

/** A line of a file set beside its document. */
export interface AgentLine {
  /** Which side it is on. */
  readonly side: AgentSide;
  /** The line. */
  readonly text: string;
}

/** How making something of Agents ended. */
export interface AgentMade {
  /**
   * Done when the person said yes and it was made, declined when they said no, and failed when they
   * said yes and it could not be made.
   */
  readonly answer: Answer;
  /**
   * The id of the document it went into. Null when nothing was made, or when docs.read does not
   * reach it.
   */
  readonly id: string | null;
}

/** A document by its title and whose it is, so two of the same title still read apart. */
export interface AgentNamed {
  /** Whose it is. */
  readonly of: AgentOf;
  /** Its title. */
  readonly title: string;
}

/** Whose a document of Agents is. */
export type AgentOf =
  /** All the person's computers. */
  | {
      readonly kind: "everyone";
      readonly name?: never;
    }
  /** This computer. */
  | {
      readonly kind: "mine";
      readonly name?: never;
    }
  /** Another computer. */
  | {
      readonly kind: "other";
      /** Its name. */
      readonly name: string;
    };

/** A file a document is written to on this computer. */
export interface AgentPlace {
  /** The id of the assistant. */
  readonly agent: string;
  /** How many bytes it holds, or null when there is none. */
  readonly bytes: number | null;
  /** When the file last changed, or null when that is not known. */
  readonly changedAt: string | null;
  /** Whether it waits for the person to choose which document writes it. */
  readonly clash: boolean;
  /** The copies kept of it. */
  readonly copies: readonly AgentBackup[];
  /** The folder it is in, as it is shown. */
  readonly folder: string;
  /** The titles of the documents that hold it back. */
  readonly heldBy: readonly string[];
  /** Its name. */
  readonly name: string;
  /**
   * The file, from a folder with a name and with / between its parts, never its whole path: {home}/
   * for the person's own folder, {env:NAME}/ for the one that variable names, {wsl}/ for the one of
   * a Linux of WSL. When none holds it, {other}/, a mark that only tells its folder from another,
   * and its name.
   */
  readonly path: string;
  /** The names of the assistants that read it. */
  readonly readers: readonly string[];
  /** How many documents make up the file. */
  readonly shared: number;
  /** How it stands. */
  readonly state: AgentPlaceState;
  /** What the assistant had there of its own, or null. */
  readonly theirs: AgentTheirs | null;
}

/** How a file stands against the document it is written from. */
export type AgentPlaceState =
  /** The file says what its document says. */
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
  /** The line the assistant reads the shared rules through is missing. */
  | {
      readonly kind: "unled";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /**
   * A document in this file changed or left without the approval of the person, so the file stays
   * as it was.
   */
  | {
      readonly kind: "held";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /**
   * An earlier Tisty wrote the file without noting which documents it came from, so it stays as it
   * is until the person chooses.
   */
  | {
      readonly kind: "unproven";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** The file changed outside Tisty. */
  | {
      /** Whether the file is gone. */
      readonly gone: boolean;
      readonly kind: "outside";
      /** Whether its words can be taken into the document. */
      readonly mine: boolean;
      readonly why?: never;
    }
  /** The file and its document both changed. */
  | {
      readonly kind: "both";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** The person turned the assistant off here. */
  | {
      readonly kind: "off";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** The person has not said yes to Agents on this computer. */
  | {
      readonly kind: "no-consent";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** The document says nothing yet, so there is no file. */
  | {
      readonly kind: "empty";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** It lies behind a link, and Tisty follows none. */
  | {
      readonly kind: "linked";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** The document cannot be written as a file. */
  | {
      readonly kind: "broken";
      /** Why. */
      readonly why: AgentPlaceWhy;
      readonly gone?: never;
      readonly mine?: never;
    }
  /** The document opens with properties the file of this assistant cannot carry. */
  | {
      readonly kind: "fronted";
      readonly gone?: never;
      readonly mine?: never;
      readonly why?: never;
    }
  /** Tisty cannot read the file. */
  | {
      readonly kind: "unreadable";
      /** Why. */
      readonly why: AgentPlaceWhy;
      readonly gone?: never;
      readonly mine?: never;
    };

/** Why a file cannot be written or read. */
export type AgentPlaceWhy =
  /** Its name or its level cannot be written as an address of the assistant. */
  | "name"
  /** The document says nothing of an assistant any more. */
  | "no-card"
  /** The block of code that holds the file is no longer whole. */
  | "broken-fence"
  /** The file is not text. */
  | "not-text"
  /** It is larger than a document may be. */
  | "too-big"
  /** It reads as if it held a password or a key. */
  | "secret"
  /** It is a link, and Tisty follows none. */
  | "linked"
  /** Tisty did not write the file, so it leaves it as it is. */
  | "foreign"
  /** Any other reason, such as one of the disk. */
  | "failed";

/** A change of an assistant that waits for the person. What it says agents.getChanges tells. */
export interface AgentProposal {
  /** On a hook, what it would change. Null on any other document. */
  readonly against: AgentAgainst | null;
  /** When it was made. */
  readonly at: string;
  /** What names its words. */
  readonly print: string;
  /** On a hook whose trigger it changes, when it ran and when it would run. Null otherwise. */
  readonly retimed: AgentRetimed | null;
  /** Whether the document changed since. */
  readonly stale: boolean;
  /** Why it can no longer be approved, or null. */
  readonly unfit: AgentUnfit | null;
  /** The assistant by its name, or a plugin by its id. Null when it said none. */
  readonly via: string | null;
}

/** What a proposal changes of when a hook runs. */
export interface AgentRetimed {
  /** The lines that say it now, as approved. */
  readonly from: string;
  /** The lines the proposal says it with. */
  readonly to: string;
}

/**
 * A document of the AGENTS folder that carries something of an agent, read from its first lines.
 */
export interface AgentRow {
  /** Whether it is for all the person's computers: outside the folder of any one of them. */
  readonly everyone: boolean;
  /** The id of the document. */
  readonly id: string;
  /** What it carries. */
  readonly kind: AgentKind;
  /** The name to show for it. */
  readonly label: string;
  /**
   * Whom it is for: global for all of them, shared for a skill of the folder several read, or the
   * id of an assistant.
   */
  readonly level: string;
  /** The name its file has. */
  readonly name: string;
  /** The skill it is a file of, or null when it is not one. */
  readonly skill: string | null;
}

/** The assistants that worked on a task. Nothing names a session. */
export interface AgentSessions {
  /** The assistants. */
  readonly items: readonly AgentClient[];
  /** The last session that led it, or null when none is known. */
  readonly lead: AgentLead | null;
  /** Where to go on when there are more, or null. */
  readonly next: string | null;
}

/** Which side a line is on. */
export type AgentSide =
  /** Both say it. */
  | "same"
  /** Only the document does. */
  | "tisty"
  /** Only the file does. */
  | "file";

/** What the assistant already had where a skill would go. */
export interface AgentTheirs {
  /** Whether the person chose to keep it. */
  readonly kept: boolean;
  /** The file or the folder, named as path in AgentPlace. */
  readonly unit: string;
}

/** Why a proposal can no longer be approved. */
export type AgentUnfit =
  /** It was made when the document was for another assistant. */
  | "retargeted"
  /** It no longer fits what the document says. */
  | "unfit";

/** What waits for a yes of the person. */
export type AgentWaits =
  /** The change an assistant proposed, as proposal of agents.getChanges tells it. */
  | "proposal"
  /**
   * The words the person has not approved, as unagreed of agents.getChanges tells them. They
   * approve them or close the window.
   */
  | "unagreed"
  /**
   * A document that sits in the folder of another computer than the one it names, when here of
   * agents.get is apart. They leave it to the folder it is in or close the window.
   */
  | "apart";

/** Whom a skill is for. */
export type AgentWhom =
  /** Every assistant. */
  | "global"
  /** Claude Code alone. */
  | "claude"
  /** The ones that read the folder skills are shared in. */
  | "shared";

/** Words that wait for the person, beside the ones they are read against. */
export interface AgentWords {
  /** On a proposal over a hook, what it is compared with. Null otherwise. */
  readonly against: AgentAgainst | null;
  /**
   * The lines of both, tisty for the ones before and file for the ones that wait. A line that holds
   * a password or a key Tisty knows comes veiled.
   */
  readonly lines: readonly AgentLine[];
  /** Whether either is longer than the lines compared. */
  readonly more: boolean;
  /** What names them. */
  readonly print: string;
  /**
   * On a hook, what its script would start doing that is worth a look. An empty list does not say
   * it is safe.
   */
  readonly signals: readonly MeterSignal[];
}

/** Who wrote the side of the document when the file changed too. */
export interface AgentWrote {
  /** When, or null when that is not known. */
  readonly at: string | null;
  /** Whose hand it was. */
  readonly hand: AgentHand;
  /** The assistant by its name, or a plugin by its id. Null when it was neither. */
  readonly via: string | null;
}

/** How bringing in what the assistants already had ended. */
export interface AgentsImported {
  /**
   * Done when something came in, however the dialog was closed, and failed when they chose
   * something and none of it came in.
   */
  readonly answer: Answer;
  /** How many documents came in. */
  readonly brought: number;
}

/** How often each hook and each skill ran in the last month. */
export interface AgentsMeters {
  /** False when the person turned the count of skills off. */
  readonly countsSkills: boolean;
  /** The hooks. */
  readonly hooks: readonly HookMeter[];
  /** The skills. */
  readonly skills: readonly SkillMeter[];
}

/** Who reads the skills that are for all. */
export interface AgentsReaders {
  /** The assistants the person decides on. */
  readonly readers: readonly SkillReader[];
  /** The skills that fall short. */
  readonly short: readonly SkillShort[];
}

/** Whether Agents is on in this computer, and which assistants it found. */
export interface AgentsState {
  /** The assistants found. */
  readonly agents: readonly AgentFound[];
  /** Whether Agents is on for the assistants as a whole. */
  readonly allOn: boolean;
  /** Whether the person said yes to Agents on this computer. */
  readonly consented: boolean;
  /**
   * Whether the person lets AI assistants in Tisty. While it is false no hook runs, even a
   * registered one.
   */
  readonly doorOpen: boolean;
  /** The id of the AGENTS folder, or null when there is none. */
  readonly folder: string | null;
  /** How many documents that folder holds. */
  readonly held: number;
  /** The id of this computer's own folder in there, or null until something of its own is made. */
  readonly home: string | null;
  /** The assistants that run hooks, found here or not. */
  readonly hookAgents: readonly HookAgent[];
  /**
   * How the skills and the hooks of Tisty itself stand on this computer, or null when there is
   * nothing to show of them.
   * @deprecated Since 1.1: use settings.check, with agents as section.
   */
  readonly own: OwnState | null;
}

/** What could still come into the AGENTS folder. */
export interface AgentsWaiting {
  /**
   * The files of the assistants that could be brought, each named as path in AgentPlace. Null until
   * they say yes to Agents on this computer.
   */
  readonly files: readonly string[] | null;
  /**
   * How many of files are new since the person last looked, on this computer. agents.openImport
   * with again counts as looking.
   */
  readonly fresh: number;
  /** The ids of the folders of AGENTS whose memories have not been brought. */
  readonly memories: readonly string[];
}

/** An assistant that runs hooks. */
export interface HookAgent {
  /**
   * Whether it is connected to Tisty on this computer. Always false until the person says yes to
   * Agents here.
   */
  readonly connected: boolean;
  /** Its id, as agents of a hook names it. */
  readonly id: string;
  /** Its name. */
  readonly name: string;
}

/** When a hook runs. */
export type HookEvent =
  /** When a session starts. */
  | "start"
  /** When the person sends something. */
  | "prompt"
  /** Before the assistant uses a tool. */
  | "before-tool"
  /** After it did. */
  | "after-tool"
  /** When it finishes its turn. */
  | "stop";

/** How often a hook ran in the last month, and how it went. */
export interface HookMeter {
  /** How many times it stopped a call or sent a turn back. */
  readonly acted: number;
  /** How many times it was called. */
  readonly calls: number;
  /** How the calls that did not just run ended. */
  readonly counts: MeterCounts;
  /** Each day it was called. */
  readonly days: readonly MeterDay[];
  /** The id of its document. */
  readonly doc: string | null;
  /** When the first call counted was. With none, from when they count. */
  readonly firstAt: string;
  /**
   * When the last one was. With none counted, the last one before, so it may be earlier than
   * firstAt.
   */
  readonly lastAt: string;
  /** From when the person chose to count it, or null. No call before it is in any figure. */
  readonly markedAt: string | null;
  /** Its name. */
  readonly name: string;
  /** How many ran. */
  readonly ran: number;
  /**
   * How good it is, or null when it has none. It is of the version that runs now, whatever the
   * period.
   */
  readonly score: MeterScore | null;
  /** Its calls in each WSL distribution. Empty without platform.wsl. */
  readonly seats: readonly MeterPart[];
  /** How long the slow ones take, or null with none timed. */
  readonly slowMs: number | null;
  /** What part of its time limit the slow ones take, or null when that is not known. */
  readonly slowShare: number | null;
  /** Its slowest calls. */
  readonly slowest: readonly MeterSlow[];
  /** How many of them have a time. */
  readonly timed: number;
  /** How many seconds it may take, or null when that is not known. */
  readonly timeoutSeconds: number | null;
  /** Its calls around each tool. */
  readonly tools: readonly MeterTool[];
  /** The tools left out, or null. */
  readonly toolsRest: MeterRest | null;
  /** How long all of them took together. */
  readonly totalMs: number;
  /** How long half of them take at most, or null with none timed. */
  readonly typicalMs: number | null;
  /** How many went through unchecked. */
  readonly unchecked: number;
  /** What names the version the last call ran under, or null. */
  readonly version: string | null;
  /** Its calls under each version. Empty with one, or with none known. */
  readonly versions: readonly MeterPart[];
  /** What is amiss, or null. */
  readonly warning: MeterWarning | null;
}

/** Which tools a hook runs around. Other than any, only with the two moments around a tool. */
export type HookTools =
  /** Every tool, or a moment that is around none. */
  | "any"
  /** The ones that run commands. */
  | "shell"
  /** The ones that write files. */
  | "write"
  /** The ones of an MCP server. */
  | "mcp";

/** One page of a list that can be read to its end. */
export interface ListOfAgentDraft {
  /** What this page holds. */
  readonly items: readonly AgentDraft[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfAgentRow {
  /** What this page holds. */
  readonly items: readonly AgentRow[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfSkillFolder {
  /** What this page holds. */
  readonly items: readonly SkillFolder[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** What the person could do about it. */
export type MeterAdvice =
  /** See to an assistant that does not run it as it is registered. */
  | "verify"
  /** Have it run around fewer tools: to names which. */
  | "narrow"
  /** Make the script faster. */
  | "faster"
  /** Give it more seconds, or make the script faster. */
  | "deadline"
  /** Have it say why when it stops something. */
  | "reason"
  /** Take the hook out, if it guards nothing they need: it never did anything. */
  | "leave";

/** What keeps a grade down. */
export type MeterCap =
  /** It holds a password or a key Tisty knows. */
  | "secret"
  /** It runs what it downloads. */
  | "fetched"
  /** Its weakest part. */
  | "weakest";

/** How many calls of a hook ended in each way other than running. */
export interface MeterCounts {
  /** Found the script changed since it was registered. */
  readonly changed: number;
  /** Were stopped by the assistant. */
  readonly cutByAgent: number;
  /** Could not read the distribution. */
  readonly distroUnread: number;
  /** Failed. */
  readonly failed: number;
  /** Found nothing that runs its kind of script. */
  readonly noInterpreter: number;
  /** Came from an assistant without the yes of the person. */
  readonly notAllowed: number;
  /** Did not start. */
  readonly notStarted: number;
  /** Went through unchecked and published something. */
  readonly published: number;
  /** Took too long. */
  readonly timedOut: number;
  /** Came with assistants off. */
  readonly turnedOff: number;
  /** Found the hook unregistered. */
  readonly unregistered: number;
}

/** The calls of a hook in one day. */
export interface MeterDay {
  /** How many times it stopped a call or sent a turn back. */
  readonly acted: number;
  /** How many. */
  readonly calls: number;
  /** The day, as 2026-12-21. */
  readonly day: string;
  /** How many went through unchecked. */
  readonly unchecked: number;
}

/** The grade of one version of a hook. */
export interface MeterGraded {
  /** From 1 to 5, or null when it cannot be told. */
  readonly grade: number | null;
  /** What names the version. */
  readonly version: string;
}

/** How much it matters. */
export type MeterLevel = "critical" | "high" | "medium";

/** How a call of a hook ended. */
export type MeterOutcome =
  /** It ran to its end. */
  | "ran"
  /** It ended with an error. */
  | "failed"
  /** It passed its time, and Tisty ended it. */
  | "timed-out"
  /** The assistant stopped it. */
  | "cut-by-agent"
  /** Its script changed since it was registered. */
  | "changed"
  /** It is no longer registered. */
  | "unregistered"
  /** It came from an assistant without the yes of the person. */
  | "not-allowed"
  /** Nothing there runs its kind of script. */
  | "no-interpreter"
  /** It could not be started. */
  | "not-started"
  /** Tisty could not read the distribution. */
  | "distro-unread"
  /** The person had assistants off. */
  | "turned-off";

/** The calls of a hook in one distribution or under one version. */
export interface MeterPart {
  /** How many times it was called. */
  readonly calls: number;
  /** Its name, or null when that is not known. */
  readonly name: string | null;
  /** How long the slow ones take, or null with none timed. */
  readonly slowMs: number | null;
  /** What part of its time limit the slow ones take, or null when that is not known. */
  readonly slowShare: number | null;
  /** How many of them have a time. */
  readonly timed: number;
  /** How many seconds it may take, or null when that is not known. */
  readonly timeoutSeconds: number | null;
  /** How long half of them take at most, or null with none timed. */
  readonly typicalMs: number | null;
  /** How many went through unchecked. */
  readonly unchecked: number;
}

/** What a part of the grade looks at. */
export type MeterPartKind =
  /** Whether it runs to its end. */
  | "reliable"
  /** Whether it does something. */
  | "effect"
  /** Whether it is quick. */
  | "fast"
  /** Whether it runs only where it is needed. */
  | "fits";

/** Which calls of a hook count. */
export type MeterPeriod =
  /** The ones since it was last registered with a change, in the last month. */
  | "change"
  /** The ones of the last 7 days. */
  | "week"
  /** The ones of the last 30 days. */
  | "month";

/** The calls around the tools left out of the list. */
export interface MeterRest {
  /** How many calls. */
  readonly calls: number;
  /** How many tools. */
  readonly tools: number;
  /** How long all of them took together. */
  readonly totalMs: number;
}

/** How good a hook is. */
export interface MeterScore {
  /** The grade of the version before, or null. */
  readonly before: number | null;
  /** What keeps the grade down, or null. */
  readonly cap: MeterCap | null;
  /** From 1 to 5, or null while it waits. */
  readonly grade: number | null;
  /** The parts of the grade. */
  readonly parts: readonly MeterScorePart[];
  /** What its script does that is worth a look, or null when nobody looked. */
  readonly signals: readonly MeterSignal[] | null;
  /** When the calls it looks at start, or null when it looks at all. */
  readonly sinceAt: string | null;
  /** Each version, the latest called first. Empty with fewer than two. */
  readonly versions: readonly MeterGraded[];
  /** What it still lacks, or null when it has a grade. */
  readonly wait: MeterWait | null;
}

/** A part of the grade of a hook. */
export interface MeterScorePart {
  /** What the person could do, or null. */
  readonly advice: MeterAdvice | null;
  /** From 1 to 5, or null when it cannot be told. */
  readonly grade: number | null;
  /** What it looks at. */
  readonly kind: MeterPartKind;
  /** Why. */
  readonly why: MeterWhy;
  /** How many calls it is about. It comes only when the reason counts them. */
  readonly count?: number;
  /** The tool or the assistant it is about. It comes only when there is one. */
  readonly name?: string;
  /** Out of how many. It comes only with count. */
  readonly of?: number;
  /** What part of the time limit it takes. It comes only when the reason is about that. */
  readonly share?: number;
  /** The tools it could be narrowed to. It comes only with that advice. */
  readonly to?: string;
}

/** Something a script does that is worth a look. */
export interface MeterSignal {
  /** What it does. */
  readonly kind: MeterSignalKind;
  /** How much it matters. */
  readonly level: MeterLevel;
}

/** What a script does that is worth a look. */
export type MeterSignalKind =
  /** It holds a password or a key Tisty knows. */
  | "secret"
  /** It runs what it downloads. */
  | "fetched"
  /** It reaches the network. */
  | "network"
  /** It reads credentials. */
  | "credentials"
  /** Somebody else wrote it. */
  | "third-party";

/** One of the slowest calls of a hook. */
export interface MeterSlow {
  /** Whether it stopped the call or sent the turn back. */
  readonly acted: boolean;
  /** When it was. */
  readonly at: string;
  /** How long it took. */
  readonly tookMs: number;
  /** The tool it ran around, or null. */
  readonly tool: string | null;
}

/** The calls of a hook around one tool. */
export interface MeterTool {
  /** How many times it stopped a call or sent a turn back. */
  readonly acted: number;
  /** How many times it was called. */
  readonly calls: number;
  /** Its name, or null when that is not known. */
  readonly name: string | null;
  /** How many ran. */
  readonly ran: number;
  /** How long the slow ones take, or null with none timed. */
  readonly slowMs: number | null;
  /** What part of its time limit the slow ones take, or null when that is not known. */
  readonly slowShare: number | null;
  /** How many of them have a time. */
  readonly timed: number;
  /** How many seconds it may take, or null when that is not known. */
  readonly timeoutSeconds: number | null;
  /** How long all of them took together. */
  readonly totalMs: number;
  /** How long half of them take at most, or null with none timed. */
  readonly typicalMs: number | null;
  /** How many went through unchecked. */
  readonly unchecked: number;
}

/** What a hook still lacks before it has a grade. */
export interface MeterWait {
  /** The calls it has. */
  readonly calls: number;
  /** The hours it has been in use. */
  readonly hours: number;
  /** The calls it takes. */
  readonly ofCalls: number;
  /** The hours it takes. */
  readonly ofHours: number;
}

/** What is amiss with a hook. */
export interface MeterWarning {
  /** When the last of them was, or null. */
  readonly lastAt: string | null;
  /** How most of those ended, or null. */
  readonly most: MeterOutcome | null;
  /** Whether it is slow. */
  readonly slow: boolean;
  /** How many calls went through unchecked. */
  readonly unchecked: number;
}

/** Why a part of the grade is what it is. */
export type MeterWhy =
  /** Nothing is wrong: every call was checked, or it runs as it declares. */
  | "all"
  /** Some calls went through unchecked. count and of say how many. */
  | "some"
  /** Some unchecked calls published to a remote. count says how many. */
  | "published"
  /**
   * It stopped calls or sent turns back. count says how many, name on what tool when all were on
   * one, and share what part of its calls are on tools where it never acted.
   */
  | "on"
  /** It acted, but part of its calls are on tools where it never did. share says what part. */
  | "spread"
  /** It ran and never changed anything. count says how many times. */
  | "never"
  /** It has not stopped anything yet, and it is too soon to tell. */
  | "early"
  /** At that moment Tisty sees that it runs, and not what it does. */
  | "unseen"
  /** It is about its times, which the meter tells. */
  | "said"
  /** There are too few calls to tell. */
  | "few"
  /** It declares any tool and has only acted on one kind. name says which. */
  | "narrow"
  /** An assistant on its list never called it. name says which. */
  | "silent"
  /** An assistant calls it without the person's yes. name says which. */
  | "unasked"
  /** It ended with 2 where that changes nothing. count says how many times. */
  | "deaf"
  /** It stopped calls and gave no reason. count says how many. */
  | "mute"
  /** It seems to answer with what it prints, which Tisty does not read. */
  | "speaks"
  /** It looks for files next to it, and Tisty runs a copy kept in another folder. */
  | "beside";

/** How the skills and the hooks of Tisty itself stand. */
export type OwnState =
  /** Some of them are on. */
  | "on"
  /** Some assistant waits for the person in Settings. */
  | "asks"
  /** None of them is on. */
  | "off";

/** What to do with the skills that fall short. */
export type ShortAnswer =
  /** Gives them to every assistant. */
  | "give"
  /** Leaves them as they are, on this computer. */
  | "leave";

/** What happens to a folder of a skill. */
export type SkillChange =
  /** It gets a new copy. */
  | "add"
  /** The copy there stays. */
  | "keep"
  /** It is no longer written, and its files stay. */
  | "leave";

/** A folder a skill is written to. */
export interface SkillFolder {
  /** What happens to it. */
  readonly change: SkillChange;
  /** The folder, named as path in AgentPlace. */
  readonly folder: string;
  /** The names of the assistants that read it. */
  readonly readers: readonly string[];
}

/** How often a skill was used in the last month. */
export interface SkillMeter {
  /** About how many tokens it takes in every session. */
  readonly alwaysTokens: number;
  /** How many the assistant chose it. */
  readonly byAgent: number;
  /** How many the person asked for it. */
  readonly byPerson: number;
  /** When the last use was, or null. */
  readonly lastAt: string | null;
  /** Its name. */
  readonly name: string;
  /** About how many more when it is used. */
  readonly onUseTokens: number;
  /** The ids of the assistants whose use Tisty cannot see. */
  readonly unseenIn: readonly string[];
  /** On how many days. */
  readonly usedDays: number;
  /** How many times. */
  readonly uses: number;
}

/**
 * An assistant with a folder of skills of its own, which takes the skills of all only if the person
 * says so.
 */
export interface SkillReader {
  /** The skills it has there by the name of one of Tisty's, which Tisty does not write over. */
  readonly clashes: readonly string[];
  /** Its folder of skills, named as path in AgentPlace. */
  readonly folder: string;
  /** Its id. */
  readonly id: string;
  /** Its name. */
  readonly name: string;
  /** What the person said. */
  readonly said: SkillReaderSaid;
}

/** What the person said about an assistant reading the skills of all. */
export type SkillReaderSaid =
  /** Nobody asked them yet. */
  | "unasked"
  /** It reads them. */
  | "yes"
  /** They left it for later. */
  | "not-now";

/** A skill for every assistant that only some of those found here read. */
export interface SkillShort {
  /** The id of its document. */
  readonly id: string;
  /** Whether the person chose on this computer to leave it as it is, with agents.resolveShort. */
  readonly left: boolean;
  /** Its name. */
  readonly name: string;
  /** The names of the ones that read it. */
  readonly readers: readonly string[];
}

/** What fits of a list that is not read to its end. */
export interface SomeOfAgentLine {
  /** What fits. */
  readonly items: readonly AgentLine[];
  /** Whether there was more than fits; never how much. */
  readonly more: boolean;
}
