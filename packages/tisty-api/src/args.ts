// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type {
  AgentKeep,
  AgentLeaning,
  AgentWaits,
  AgentWhom,
  HookEvent,
  HookTools,
  MeterPeriod,
  ShortAnswer,
} from "./agentCards";
import type {
  DocNew,
  EntryGoes,
  EntryRead,
  FieldsOf,
  NodeFilter,
  NoteHue,
  Priority,
  SoughtIn,
  StepChange,
  TaskFilter,
  TaskStatus,
} from "./cards";
import type {
  AnswerForm,
  AsidePart,
  FileForm,
  MirrorAsked,
  PlaceKind,
  PlaceUse,
  SecretSent,
  SentPart,
  ShapeInto,
  Suggest,
  Verb,
} from "./fileCards";
import type {
  DraftFor,
  KeepWhen,
  ReviewKind,
  ReviewLeaning,
  ScriptAsked,
  WhenClosed,
} from "./historyCards";
import type { HookEntryDo, HookKind, HookSource } from "./hookCards";
import type {
  CardChangedArgs,
  FolderChangedArgs,
  LookChangedArgs,
  SheetChangedArgs,
} from "./pageArgs";
import type {
  ClockWhen,
  EventKind,
  Filter,
  LinkedMove,
  LinkedWrite,
  LiveKind,
  Narrowed,
  NoticeOpens,
  PageKind,
  Recorded,
  SettingsSection,
  TaskChange,
  Thing,
} from "./shapes";

export interface ActivityGetArgs {
  /**
   * What to tell the activity of, fifty at most: documents, tasks and scripts of the plugin's own.
   * As many things as asked for times as many days cannot be over 1550, which is fifty for the
   * thirty days it goes back by itself and today.
   */
  readonly of: readonly Thing[];
  /**
   * From when to count its runs, its score, its parts, its notes and its versions, instead of from
   * when the person set the count back: a day, all of it, or a day and a time, in the person's own
   * time. The days told are still those of from and to. One before what may be known counts as what
   * may be known, and one still to come counts as now. Left out, what the person set.
   */
  readonly countFrom?: string;
  /**
   * From when, in the person's own time: a day, all of it, or a day and a time. Left out, thirty
   * days back.
   */
  readonly from?: string;
  /**
   * Until when: a day, all of it, or a day and a time, and what came at that very time is left out.
   * Left out, now.
   */
  readonly to?: string;
}

export type AgentsAddLeadArgs = Record<string, never>;

export type AgentsCheckArgs = Record<string, never>;

export interface AgentsCopyRuleArgs {
  /** The id of the shared rule, as agents.list gives it. */
  readonly id: string;
  /** The id of the assistant, one of those copyTo tells in agents.get. */
  readonly to: string;
}

export interface AgentsCreateHookArgs {
  /** Whether it is made anew or brought. */
  readonly kind: HookSource;
  /** The ids of the assistants it is for. */
  readonly agents?: readonly string[];
  /** When it runs. */
  readonly event?: HookEvent;
  /** Whether it is for all the person's computers. */
  readonly everyone?: boolean;
  /**
   * What names the one to bring, as agents.listHooks gives it. Only with found, and then it is
   * needed.
   */
  readonly key?: string;
  /** Its name, as a file. Only with new, which needs it and every other but key. */
  readonly name?: string;
  /** How many seconds it may take. */
  readonly timeoutSeconds?: number;
  /** Which tools it runs around. */
  readonly tools?: HookTools;
}

export interface AgentsCreateRuleArgs {
  /** The id of an assistant, or global for all of them. */
  readonly to: string;
}

export interface AgentsCreateSkillArgs {
  /** What it does, on one line. */
  readonly about: string;
  /** Its name: lowercase letters, digits and dashes. */
  readonly name: string;
  /** Whom it is for. */
  readonly to: AgentWhom;
  /** Whether it is for all the person's computers. Left out, it is. */
  readonly everyone?: boolean;
}

export interface AgentsGetArgs {
  /** The id of the document, as agents.list or agents.listHooks gives it. */
  readonly id: string;
}

export interface AgentsGetChangesArgs {
  /** The id of the document, as agents.list gives it. */
  readonly id: string;
}

export interface AgentsGetCopyArgs {
  /** The id of the document, as agents.list or agents.listHooks gives it. */
  readonly id: string;
  /** The file, as path in AgentPlace names it. */
  readonly path: string;
  /** The number of a copy kept of it, as agents.get tells it. Left out, the file as it is now. */
  readonly copy?: number;
}

export interface AgentsGetDiffArgs {
  /** The id of the document, as agents.list or agents.listHooks gives it. */
  readonly id: string;
  /** The file, as path in AgentPlace names it. */
  readonly path: string;
}

export interface AgentsGetHookArgs {
  /** The id of its document. */
  readonly id: string;
  /**
   * The id of the WSL distribution to do it in, as platform.listWsl gives it. It takes
   * platform.wsl. Left out, this computer.
   */
  readonly distro?: string;
}

export interface AgentsGetMetersArgs {
  /**
   * Which calls of each hook count. Left out, the ones of the last 30 days. The skills are always
   * of those 30.
   */
  readonly period?: MeterPeriod;
}

export type AgentsGetReadersArgs = Record<string, never>;

export type AgentsGetWaitingArgs = Record<string, never>;

export interface AgentsKeepArgs {
  /** The id of the document, as agents.list or agents.listHooks gives it. */
  readonly id: string;
  /** Which side stays. */
  readonly keep: AgentKeep;
  /** The file, as path in AgentPlace names it. */
  readonly path: string;
  /**
   * The number of the copy, as agents.get tells it. Only to put one back, and then it is needed.
   */
  readonly copy?: number;
}

export interface AgentsListArgs {
  /** The ids of the documents to tell. Left out, all of them. */
  readonly only?: readonly string[];
}

export type AgentsListDraftsArgs = Record<string, never>;

export interface AgentsListHooksArgs {
  /** Which hooks to list. */
  readonly kind: HookKind;
}

export interface AgentsListSessionsArgs {
  /** The id of the task. */
  readonly task: string;
}

export interface AgentsMoveSkillArgs {
  /** The id of one document of the skill. One skill for each call. */
  readonly id: string;
  /** Whom it is for from now on. */
  readonly to: AgentWhom;
}

export interface AgentsOpenImportArgs {
  /**
   * Whether Tisty looks at the files of the assistants again first, and only what is new comes
   * marked. Left out, nothing comes marked.
   */
  readonly again?: boolean;
}

export interface AgentsPlanSkillArgs {
  /** The name of the skill. */
  readonly name: string;
  /** Whom it would be for. */
  readonly to: AgentWhom;
  /** Whom it is for now. Left out, it is a new one. */
  readonly from?: AgentWhom;
}

export interface AgentsResolveChangeArgs {
  /** The id of the document, as agents.list gives it. */
  readonly id: string;
  /** What the person is asked about. */
  readonly kind: AgentWaits;
  /**
   * What names the words: print of what agents.getChanges gave, or print of agents.get for apart.
   */
  readonly print: string;
  /** The button the person pressed, which stands out in the window of Tisty. It answers nothing. */
  readonly leaning?: AgentLeaning;
}

export interface AgentsResolveDraftArgs {
  /** The id of the draft, as agents.listDrafts gives it. */
  readonly id: string;
  /** The print agents.listDrafts gave with it. */
  readonly print: string;
  /** The button the person pressed, which stands out in the window of Tisty. It answers nothing. */
  readonly leaning?: AgentLeaning;
}

export interface AgentsResolveShortArgs {
  /** What to do with them. */
  readonly answer: ShortAnswer;
  /** The ids of the skills, as agents.getReaders gives them in short, each once. */
  readonly ids: readonly string[];
}

export interface AgentsRunHookArgs {
  /** The id of its document. */
  readonly id: string;
  /**
   * The id of the WSL distribution to do it in, as platform.listWsl gives it. It takes
   * platform.wsl. Left out, this computer.
   */
  readonly distro?: string;
}

export type AgentsRunSyncArgs = Record<string, never>;

export interface AgentsSetHeaderArgs {
  /** The id of the document, as agents.list or agents.listHooks gives it. */
  readonly id: string;
  /** What names its words, as print of agents.get. */
  readonly print: string;
  /** What a skill is for. It is written on one line. */
  readonly about?: string;
  /** The ids of the assistants a hook is for. */
  readonly agents?: readonly string[];
  /** When a hook runs. */
  readonly event?: HookEvent;
  /** The name of a skill: lowercase letters, digits and dashes. */
  readonly name?: string;
  /** How many seconds a hook may take. */
  readonly timeoutSeconds?: number;
  /** Which tools a hook runs around. Only any when it runs around none. */
  readonly tools?: HookTools;
}

export interface AgentsSetHereArgs {
  /** Whether it applies on this computer. */
  readonly here: boolean;
  /** The id of the document, as agents.list or agents.listHooks gives it. */
  readonly id: string;
}

export interface AgentsSetHookArgs {
  /** The id of its document. */
  readonly id: string;
  /** Whether it is registered. */
  readonly on: boolean;
  /**
   * The id of the WSL distribution to do it in, as platform.listWsl gives it. It takes
   * platform.wsl. Left out, this computer.
   */
  readonly distro?: string;
}

export interface AgentsSetHookEntryArgs {
  /** The id of the assistant, as agents.getHook tells it. */
  readonly agent: string;
  /** What to do with the entry. */
  readonly do: HookEntryDo;
  /** The id of the document of the hook. */
  readonly id: string;
  /** The file, as agents.getHook tells it. */
  readonly path: string;
}

export interface AgentsSetMeterMarkArgs {
  /** The id of its document, as doc in HookMeter tells it. */
  readonly id: string;
  /** With true it counts from now on, and with false all its calls again. */
  readonly on: boolean;
}

export interface AgentsSetSyncArgs {
  /** Whether it syncs. With false it is paused. */
  readonly on: boolean;
  /** The id of an assistant, as agents.check gives it. Left out, the whole folder. */
  readonly agent?: string;
}

export interface CaptureKeepArgs {
  /** The id of the mode, as captures names it in the manifest. */
  readonly capture: string;
  /** What the person wrote. */
  readonly text: string;
}

export type ClockListArgs = Record<string, never>;

export interface ClockRangArgs {
  /** Which one, as clock.set named it. */
  readonly alarm: string;
  /** When it was for, in the person's own time. */
  readonly at: string;
  /**
   * Whether it comes over a minute after its time: Tisty was closed, or the computer slept. However
   * many passed, it comes once.
   */
  readonly late: boolean;
}

export interface ClockSetArgs {
  /**
   * What the plugin calls it, as the person reads it in Settings. Asked for again, it takes the
   * place of the one before.
   */
  readonly alarm: string;
  /** When to wake, or null to stop. */
  readonly when: ClockWhen | null;
}

export interface DeviceFindProgramsArgs {
  /** The bare names of the programs, each among those its permission names in the manifest. */
  readonly names: readonly string[];
}

export interface DeviceRecordArgs {
  /** What to record. */
  readonly kind: Recorded;
  /** The most seconds of sound. Left out, until the person stops it, up to an hour. */
  readonly seconds?: number;
}

export interface DocsAddEntryArgs {
  /** What the entry says. */
  readonly text: string;
  /**
   * The entry of that document it goes right before, by the id that lasts, or null for the end.
   * Left out, the end.
   */
  readonly before?: string | null;
  /** The id of the document that takes it, as docs.list gives it, in place of kind. */
  readonly doc?: string;
  /**
   * What goes over it in that document: the heading of a section, which always has one, or the
   * title of a note. A note with none says when it was added, as those Tisty adds.
   */
  readonly heading?: string;
  /**
   * The colour of the note. Left out, one Tisty picks when the note says when it was added, and
   * none otherwise.
   */
  readonly hue?: NoteHue;
  /** The type that takes the entry. Left out, doc says where it goes. */
  readonly kind?: string;
  /**
   * In a type written by days, whether it is a short note stuck beside the day and not words of the
   * day.
   */
  readonly note?: boolean;
  /**
   * How to name the document of a type written by entries, if there is none yet. Such a type always
   * asks for it.
   */
  readonly title?: string;
}

export interface DocsAppendArgs {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** What to add at its end, in Markdown. */
  readonly text: string;
}

export interface DocsCreateArgs {
  /** The id of the folder it goes in. Left out, it is loose. */
  readonly folder?: string;
  /**
   * Up to 50 documents in place of text and folder, as many as fit in one message of 1,000,000
   * characters. All of them are made, or none.
   */
  readonly items?: readonly DocNew[];
  /**
   * For a document for assistants, whether to go on where a file it would reach already says
   * something else. That file is left as it is and waits for the person. Left out, the call answers
   * unfit.
   */
  readonly leaveTaken?: boolean;
  /**
   * What the document says, in Markdown. Its first heading is its title. Left out only when items
   * is sent.
   */
  readonly text?: string;
  /**
   * Whether only to tell if these words may be made a document and where they would go, with
   * nothing made and nobody asked. It never tells of a file or a document already there, so the
   * call itself may still answer unfit.
   */
  readonly try?: boolean;
}

export interface DocsCreateFolderArgs {
  /** What it is called. */
  readonly name: string;
  /** The id of the folder it goes in. Left out, it is in none. */
  readonly folder?: string;
  /** One of the hues Tisty has for a folder. */
  readonly hue?: string;
  /** One of the icons Tisty draws for a folder. */
  readonly icon?: string;
}

export interface DocsDeleteEntryArgs {
  /** The entry or the piece, as docs.listEntries names it. */
  readonly entry: string;
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /**
   * The print of the entry, or that of the document, as docs.listEntries or the last write gave it:
   * the entry goes only while it still names what it says.
   */
  readonly print: string;
  /**
   * Whether the heading and the notes of a whole entry stay, and only its words go. Left out, they
   * go too. A piece takes none.
   */
  readonly keepNotes?: boolean;
}

export interface DocsDrawArgs {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** What next said, with the same entries, for what did not fit. */
  readonly after?: string;
  /** Which entries or pieces, as docs.listEntries names them, or nothing for every entry. */
  readonly entries?: readonly string[];
  /**
   * The print docs.listEntries gave: the entries are drawn only while it still names what the
   * document says. Left out, as they are now.
   */
  readonly print?: string;
}

export interface DocsGetArgs {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** What next said, to go on from where the last answer was cut. */
  readonly after?: string;
}

export interface DocsListArgs {
  /** What next said, for the page that follows. */
  readonly after?: string;
  /** Only those that meet it. Left out, all of them. */
  readonly every?: Filter;
  /** Whether each comes with what its headers say. Left out, without it. */
  readonly fields?: boolean;
  /** The id of a folder, for the documents in it and in those below it. */
  readonly folder?: string;
}

export interface DocsListBlocksArgs {
  /** One of the plugin's own languages. Left out, all those its manifest declares. */
  readonly language?: string;
}

export interface DocsListEntriesArgs {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** What next said, for the entries that follow. */
  readonly after?: string;
}

export type DocsListFoldersArgs = Record<string, never>;

export interface DocsMoveArgs {
  /** The ids of the documents, as docs.list gives them. */
  readonly ids: readonly string[];
  /** Whether to put them away in the archive, or take them out of it. Left out, neither. */
  readonly archived?: boolean;
  /**
   * The id of the document they go right before, in the order the person sees. Left out, they keep
   * their order.
   */
  readonly before?: string;
  /** The id of the folder they go in, or null for none. Left out, they stay where they are. */
  readonly folder?: string | null;
}

export interface DocsMoveEntryArgs {
  /** The id of the document the entry is on, as docs.list gives it. */
  readonly doc: string;
  /**
   * The print docs.get or the last write gave, or that of the entry when entry names it: the entry
   * goes only while it still names what it says.
   */
  readonly print: string;
  /**
   * With no kind, the entry it goes right before, by the id that lasts, or null for the end: of the
   * document, or of its entry for a note among the words of one. Left out, the end.
   */
  readonly before?: string | null;
  /**
   * The entry or the note, by the id that lasts docs.listEntries gives, in place of heading and
   * text.
   */
  readonly entry?: string;
  /** The heading of the entry, as the document writes it. Left out, entry names it. */
  readonly heading?: string;
  /** What it becomes. Left out, it stays in its document and changes its place there. */
  readonly kind?: EntryGoes;
  /**
   * What the entry says, to tell which one when several have that heading. Not needed when it is
   * the only one.
   */
  readonly text?: string;
  /**
   * The id of the document it goes to, which kind doc always asks for, or of the list a task goes
   * in. For the diary, the day it goes to, as 2026-12-21, or nothing for today.
   */
  readonly to?: string;
}

export interface DocsOpenLinkArgs {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** The number docs.draw gave the link, valid while print is. */
  readonly link: number;
  /**
   * The print docs.draw or docs.get gave: the link opens only while it still names what the
   * document says.
   */
  readonly print: string;
}

export interface DocsRemoveEntriesArgs {
  /** What goes. All of them go, or none. */
  readonly entries: readonly EntryRead[];
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
}

export interface DocsSearchArgs {
  /**
   * The words to find, every one of them, with a "quoted phrase" whole. Blank, it finds nothing,
   * except in titles alone, where it gives those changed last.
   */
  readonly query: string;
  /** Only those that meet it. One whose header cannot be read now is left out. */
  readonly every?: Filter;
  /** Where to look. Left out, in all they say. */
  readonly in?: SoughtIn;
  /** How many to tell at most. Left out, 20. */
  readonly limit?: number;
}

export interface DocsSetFieldsArgs {
  /** The documents and what changes in each. All of them change, or none. */
  readonly items: readonly FieldsOf[];
  /**
   * For a document for assistants, whether to go on where a file it would reach already says
   * something else. That file is left as it is and waits for the person. Left out, the call answers
   * unfit. A try does not tell.
   */
  readonly leaveTaken?: boolean;
  /** Whether only to tell if it can be done, with nothing written. */
  readonly try?: boolean;
}

export interface DocsUnflagArgs {
  /** The id of the document, as docs.list gives it. */
  readonly doc: string;
  /** The heading of the idea, as ideasFlagged gives it. */
  readonly heading: string;
  /** What the idea says, as ideasFlagged gives it. */
  readonly text: string;
}

export interface DocsUpdateArgs {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /**
   * The print docs.get or the last write gave: the text goes in only while it still names what the
   * document says.
   */
  readonly print: string;
  /** What the whole document is to say, in Markdown. */
  readonly text: string;
}

export interface DocsUpdateEntryArgs {
  /** The entry or the piece, as docs.listEntries names it. */
  readonly entry: string;
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /**
   * The print of the entry, or that of the document, as docs.listEntries or the last write gave it:
   * the entry changes only while it still names what it says.
   */
  readonly print: string;
  /** The colour of a note, or null for none. Left out, it stays. */
  readonly hue?: NoteHue | null;
  /** Null takes off the mark an assistant left on a note. Left out, it stays. */
  readonly mark?: null;
  /**
   * What it is to say, in Markdown, without its heading. Of a note, without its first line, and
   * only a note may be left empty. Left out, its words stay.
   */
  readonly text?: string;
}

export interface DraftsDropArgs {
  /** Which one, as drafts.hold named it. */
  readonly draft: string;
}

export interface DraftsGetArgs {
  /**
   * The document, for all that is held of it, of what is in it and of what is to go in it, or one
   * entry, for that one alone. Left out, all the plugin holds.
   */
  readonly of?: Thing;
}

export interface DraftsHoldArgs {
  /** What is written so far, whole. */
  readonly text: string;
  /** Where it goes once it is saved. */
  readonly to: DraftFor;
  /** One already held, by its name, to go on with it. Left out, it is a new one. */
  readonly draft?: string;
  /**
   * The print of the last text this page took: of what was there when the person began to write, or
   * of a draft it goes on with. Of an entry, its own or the one of its document. Typing does not
   * change it. Of what is not there yet, none.
   */
  readonly print?: string;
  /**
   * What was there when the person began to write, whole, instead of its print, for who kept the
   * words and not the print.
   */
  readonly was?: string;
  /**
   * What Tisty does with it once this page closes. Left out, save. With several pages, the most
   * careful of what they said.
   */
  readonly whenClosed?: WhenClosed;
  /**
   * True when half of these words and half of others would mean nothing, as in a drawing or a table
   * of data: Tisty never puts them together with what somebody else wrote. They are saved while
   * their place says what it did, and wait once it does not. Once a page says so, it holds for that
   * draft. A block is always so.
   */
  readonly whole?: boolean;
}

export interface DraftsSaveArgs {
  /** Which one, as drafts.hold named it. */
  readonly draft: string;
}

export interface EventsChangedArgs {
  /**
   * What changed, of what the plugin may read. With kind tasks they are tasks, and with kind docs,
   * documents, for a plugin made for 1.1; with any other kind it comes empty, and a later version
   * may name there what changed of that kind.
   */
  readonly items: readonly TaskChange[];
  /** What kind of thing changed. */
  readonly kind: EventKind;
  /** Whether more changed than is named: read again what you show. */
  readonly more: boolean;
}

export interface FilesAddArgs {
  /** What it is called, with its ending, which for a file of a place is the one it has there. */
  readonly name: string;
  /** What it holds, in base64. Left out, from says it. */
  readonly bytes?: string;
  /**
   * What it holds: loose words, or a file of a place the plugin may read. Left out, bytes says it.
   */
  readonly from?: Thing;
}

export interface FilesForgetAsideArgs {
  /** What files.setAside or files.listAside gave. */
  readonly aside: string;
}

export interface FilesListArgs {
  /**
   * Where to look: a place or a folder in it, a document, a task, or a folder of Tisty for the
   * files of its documents. A single file gives its own card.
   */
  readonly of: Thing;
  /** What next said, for the page that follows. */
  readonly after?: string;
  /** Whether to look in the folders below too. Left out, it does. */
  readonly deep?: boolean;
  /** The endings to list, without the dot. Left out, any. */
  readonly endings?: readonly string[];
}

export interface FilesListAsideArgs {
  /** What next said, for the page that follows. */
  readonly after?: string;
}

export interface FilesPutBackArgs {
  /** What files.setAside or files.listAside gave. */
  readonly aside: string;
}

export interface FilesReadArgs {
  /** The form to give it in. */
  readonly form: FileForm;
  /** The file, as files.list names it. */
  readonly of: Thing;
  /** What next said, for the part that follows. */
  readonly after?: string;
}

export interface FilesSetAsideArgs {
  /** The file, in a folder the person gave for good to write in. */
  readonly of: Thing;
  /** Where the piece is looked for. */
  readonly part: AsidePart;
  /**
   * The whole piece as files.read gives it, with its passwords and keys covered. An item is told by
   * what it says, whatever its blanks.
   */
  readonly says: string;
}

/**
 * What Tisty says once to a page as it loads, by postMessage, with the only port it ever gives.
 * Every call goes through that port, as a text in JSON-RPC 2.0.
 */
export interface Hello {
  /** The version of the API Tisty serves, as major.minor. */
  readonly api: string;
  /** It is always hello. */
  readonly kind: "hello";
  /** How Tisty looks now. look.changed tells the next one. */
  readonly look: LookChangedArgs;
  /** Which page of the plugin this is. */
  readonly page: PageKind;
  /** The permissions the person gave the plugin. */
  readonly permissions: readonly string[];
  /**
   * That the view stands beside what the person has open, under a bar of Tisty's own with its title
   * and the button that closes it. Only there.
   */
  readonly beside?: true;
  /** The document a card is over. Only in a card. */
  readonly card?: CardChangedArgs;
  /** The folder the page is of, and what to open at. Only in the page of a folder. */
  readonly folder?: FolderChangedArgs;
  /**
   * The task or the document the person had open, named as links.getCard takes it. Only in a view,
   * and only when the plugin may read it. One opened beside it hears of the next one with
   * view.changed.
   */
  readonly near?: string;
  /** The document a sheet shows. Only in a sheet. */
  readonly sheet?: SheetChangedArgs;
}

export interface HistoryCompareArgs {
  /** What it is, any of the same. */
  readonly now: Thing;
  /**
   * What it was: a document, a file of a place, a version of one, something that waits or loose
   * words.
   */
  readonly was: Thing;
  /** What next said, for the part that follows. */
  readonly after?: string;
}

export interface HistoryGetArgs {
  /** The document or the file, with the version. */
  readonly of: Thing;
  /** What next said, for the part that follows. */
  readonly after?: string;
}

export interface HistoryKeepArgs {
  /**
   * The document, or the file of a place, to keep a version of, or one of its versions to give it a
   * name.
   */
  readonly of: Thing;
  /** What to call it, for the person to find it later. Only for now. */
  readonly name?: string;
  /** When. Left out, now. */
  readonly when?: KeepWhen;
}

export interface HistoryListArgs {
  /** The document, or the file of a place, to list the versions of. */
  readonly of: Thing;
  /** What next said, for the page that follows. */
  readonly after?: string;
}

export interface HistoryRestoreArgs {
  /** The document or the file, with the version to go back to. */
  readonly of: Thing;
}

export interface LinkedAskArgs {
  /** The names to ask for, each as the manifest gives it. Left out, all of them. */
  readonly patterns?: readonly string[];
}

export interface LinkedCheckArgs {
  /** The one file to look at. Left out, every file the plugin wrote. */
  readonly path?: string;
}

export interface LinkedGetArgs {
  /** The file, as linked.list names it. */
  readonly path: string;
}

export type LinkedListArgs = Record<string, never>;

export interface LinkedProposeArgs {
  /** The files, each named once. */
  readonly changes: readonly LinkedWrite[];
}

export interface LinkedResolveArgs {
  /** The files, each named once. */
  readonly changes: readonly LinkedMove[];
}

export interface LinksGetCardArgs {
  /** The id of a task or a document, as the network gives it. */
  readonly id: string;
}

export interface LinksGetFileArgs {
  /** The id of the file, as the network gives it. */
  readonly id: string;
}

export interface LinksGetNetworkArgs {
  /** Only the nodes that meet it, with the links between them. */
  readonly every?: NodeFilter;
  /** The id of the node to start beside. Left out, it is what was touched last. */
  readonly near?: string;
}

export interface LinksGetPreviewArgs {
  /** The id of the file, as the network gives it. */
  readonly id: string;
}

export interface LiveChangedArgs {
  /** What comes with it. */
  readonly kind: LiveKind;
  /**
   * What the call answers now, every page of it in one. With more, its items are only those that
   * are new or changed. Null when it is over.
   */
  readonly value: unknown;
  /** Which one, as live.watch named it. */
  readonly watch: string;
}

export interface LiveDropArgs {
  /** Which one, as live.watch named it. */
  readonly watch: string;
}

export interface LiveWatchArgs {
  /** The name of a call that reads what Tisty holds, as tasks.list. */
  readonly method: string;
  /** What to send it, as when calling it, but for after: every page of it comes at once. */
  readonly args?: Readonly<Record<string, unknown>>;
}

export interface MirrorDropArgs {
  /** The mirror, by its name. */
  readonly mirror: string;
  /**
   * One document alone, or several, fifty at most. The mirror stays. With remove, the files they
   * left behind go, all of them or none, and each document is paused on this computer in every
   * place it still goes to. Without it, each leaves the mirror on all the person's computers, with
   * its file and its document as they are, until the person lets it back in.
   */
  readonly of?: Thing | readonly Thing[];
  /**
   * One of its places alone. The mirror stays, and is paused there. Only with remove, or with of.
   */
  readonly place?: string;
  /**
   * Whether to take its files away too, which Tisty asks the person and keeps a copy of. Left out,
   * they stay as they are.
   */
  readonly remove?: boolean;
}

export interface MirrorListArgs {
  /** What next said, for the page that follows. */
  readonly after?: string;
  /** One mirror, by its name. Left out, all the plugin keeps. */
  readonly mirror?: string;
  /** One document, one key of its own data, or a folder of Tisty for all in it. Left out, all. */
  readonly of?: Thing;
}

export interface MirrorPauseArgs {
  /** True to pause, false to go on. On this computer alone. */
  readonly paused: boolean;
  /** One mirror, by its name. Left out, all the plugin keeps. */
  readonly mirror?: string;
  /** One document or one key of its own data alone. Left out, all. */
  readonly of?: Thing;
  /** One of its places alone. Left out, all. */
  readonly place?: string;
}

export interface MirrorRunArgs {
  /** One mirror, by its name. Left out, all the plugin keeps. */
  readonly mirror?: string;
  /** One document or one key of its own data alone. Left out, all. */
  readonly of?: Thing;
}

export interface MirrorSetArgs {
  /** The mirrors, in one question to the person. All of them are kept, or none. */
  readonly mirrors: readonly MirrorAsked[];
  /** Whether only to tell what would change, with nothing asked and nothing written. */
  readonly try?: boolean;
}

export interface MirrorShapeArgs {
  /** What to turn it into. */
  readonly into: ShapeInto;
  /** The name of the mirror. */
  readonly mirror: string;
  /** What it is a piece of. */
  readonly of: Thing;
  /** The piece, never cut but where the mirror said. */
  readonly text: string;
}

export interface NetworkAskSiteArgs {
  /** What the plugin wants it for, on one line. The person reads it. */
  readonly why: string;
  /** The address to propose. Left out, the person writes it. */
  readonly address?: string;
}

export interface NetworkFetchArgs {
  /**
   * An https address, on its own port and with no user in it, of a host the person approved, or any
   * address of a site they gave with network.askSite.
   */
  readonly url: string;
  /**
   * The account to send it with, as network.signIn named it. With the permission network.signIn
   * alone. Its key goes in authorization, only to the hosts of that account in the manifest, and
   * never beside a secret. Any redirect is the answer.
   */
  readonly account?: string;
  /**
   * What next said, for the part that follows, beside the same url, account and secret and nothing
   * else. Nothing is sent again: Tisty kept the answer.
   */
  readonly after?: string;
  /** What to send, up to 500 KB of text. GET and HEAD take none. */
  readonly body?: string;
  /**
   * What to send in place of body, in base64, as an image or any other file. The plugin says its
   * type in content-type.
   */
  readonly bytes?: string;
  /**
   * A file to send in place of body, as files.list names it: of a place, or kept inside Tisty. The
   * plugin needs what files.read needs for it. Its type goes in content-type, unless the plugin
   * says one.
   */
  readonly file?: Thing;
  /** The form to give the answer in, as content. Left out, it comes only as body. */
  readonly form?: AnswerForm;
  /**
   * Up to 32 headers. Cookies, the host, the origin, the user agent and how the body travels are
   * Tisty's to say, never the plugin's. Beside a secret, neither are Range and If-Range.
   */
  readonly headers?: Readonly<Record<string, string>>;
  /** What the request does. Left out, it is GET. */
  readonly method?: Verb;
  /**
   * The parts of a form to send in place of body, as a page sends one with files. Tisty says its
   * content-type.
   */
  readonly parts?: readonly SentPart[];
  /**
   * A secret of the plugin's settings to send with it. Only to the host that setting names, and a
   * redirect to another is not followed. Where the answer repeats one of 20 characters or more,
   * Tisty puts [secret] in its place.
   */
  readonly secret?: SecretSent;
  /** How long to wait for the whole answer, for a server that takes long. Left out, answerMs. */
  readonly waitSeconds?: number;
}

export interface NetworkSignInArgs {
  /** The name the service gave the author for the plugin. Never a secret. */
  readonly client: string;
  /** Which of the accounts in the manifest: its own signInAt. */
  readonly signInAt: string;
  /** What to ask the service for, in its own words. */
  readonly scopes?: readonly string[];
}

export interface NoticesShowArgs {
  /**
   * What it says, up to 120 characters and shown on one line. The heading is the plugin's name,
   * which Tisty writes.
   */
  readonly text: string;
  /** Where it takes the person when it is pressed. Left out, it brings Tisty to the front. */
  readonly open?: NoticeOpens;
}

export interface PermissionsAskArgs {
  /** The method the plugin wants to call. */
  readonly method: string;
  /**
   * For a linked method: a file as linked.list names it, or a name as it says it is barred. Left
   * out, it is enough that any approved place is within reach.
   */
  readonly path?: string;
  /**
   * Which of them, when the manifest asks for the same permission more than once, as the manifest
   * narrows it: one type alone is { "kind": "helpers/recipe" }, and one it does not narrow is {}.
   * Left out, any of them is enough.
   */
  readonly reach?: Narrowed;
}

export type PermissionsChangedArgs = Record<string, never>;

export interface PermissionsCheckArgs {
  /** The method to look at. */
  readonly method: string;
  /**
   * For a linked method: a file as linked.list names it, or a name as it says it is barred. Left
   * out, it is enough that any approved place is within reach.
   */
  readonly path?: string;
  /**
   * Which of them, when the manifest asks for the same permission more than once, as the manifest
   * narrows it: one type alone is { "kind": "helpers/recipe" }, and one it does not narrow is {}.
   * Left out, any of them is enough.
   */
  readonly reach?: Narrowed;
}

export type PingArgs = Record<string, never>;

export interface PlacesAskArgs {
  /** Whether the person picks files or a folder. */
  readonly kind: PlaceKind;
  /** What the plugin will do there, all of it. The picker says so. */
  readonly uses: readonly PlaceUse[];
  /**
   * Whether to look for what it suggests in each Linux distribution of this computer too. It needs
   * platform.wsl.
   */
  readonly distros?: boolean;
  /**
   * The endings of the files it takes, without the dot. Left out, any. For files, the picker shows
   * those first. For a folder to bring from, the person is told them and no mirror brings any other
   * from there: their last yes counts, and a folder already given for any stays so.
   */
  readonly endings?: readonly string[];
  /**
   * Whether it is for this time alone: it is forgotten when the page closes. Left out, it is for
   * good.
   */
  readonly once?: boolean;
  /** A place the plugin already has, to do more there or to say where it goes on this computer. */
  readonly place?: string;
  /**
   * Where the person may want to look. Tisty shows them all of it, those that are not there yet
   * apart, and never tells the plugin which are. Not with place.
   */
  readonly suggest?: readonly Suggest[];
}

export interface PlacesChangedArgs {
  /** Which place, as places.list names it. */
  readonly place: string;
}

export type PlacesListArgs = Record<string, never>;

export type PlatformListWslArgs = Record<string, never>;

export interface ProcessesDropArgs {
  /** The script, by its name. */
  readonly script: string;
}

export interface ProcessesKeepArgs {
  /** The scripts, in one question for all of them. All are approved, or none. */
  readonly scripts: readonly ScriptAsked[];
}

export interface ProcessesListArgs {
  /** One script, by its name. Left out, all the plugin has approved. */
  readonly script?: string;
}

export interface ProcessesRunArgs {
  /**
   * The name of the script. It ends in .ps1, .sh, .py or .js, and that says what runs it. One of
   * Python names utf-8 as its encoding, or none.
   */
  readonly name: string;
  /** The script, whole, up to 64 KB of UTF-8. The person reads all of it before they say yes. */
  readonly script: string;
  /**
   * What the script reads from its standard input, up to 1 MB of UTF-8, as long as the whole call
   * fits in one message. The person may look at it before they say yes. Left out, it reads nothing.
   */
  readonly input?: string;
  /**
   * Whether what it writes to its standard output comes back. The person is told that the plugin
   * will read it. Left out, it is not kept.
   */
  readonly output?: boolean;
  /**
   * A folder the person gave for good, as places.list names it, for the script to work in. Whatever
   * it was given for, the script may write there. One inside a Linux distribution of WSL has the
   * script run in that distribution, and needs platform.wsl. Left out, it works in an empty folder
   * of its own.
   */
  readonly place?: string;
  /** How long it may run, from 1,000 to 600,000 milliseconds. Left out, it is 60,000. */
  readonly timeoutMs?: number;
  /**
   * The variables the script finds in its environment, up to 10, each a name and its text. A name
   * is TISTY_ and then capital letters, digits and underscores, 64 characters at most, and never
   * one that Tisty's own programs read, such as TISTY_DATA. A text is one line of 1 to 500
   * characters, with no control character and no space at either end. The person reads each name
   * and text before they say yes. Left out, it gets none.
   */
  readonly vars?: Readonly<Record<string, string>>;
}

export interface ReviewsDropArgs {
  /** Which one, as reviews.propose named it, or a write of the plugin that waits. */
  readonly review: string;
}

export interface ReviewsListArgs {
  /** What next said, for the page that follows. */
  readonly after?: string;
  /** Whether each comes with what the headers of the words that wait say. Left out, without it. */
  readonly fields?: boolean;
  /** Only these. Left out, all. */
  readonly kinds?: readonly ReviewKind[];
  /** The document it is about, or a folder for all in it. Left out, all. */
  readonly of?: Thing;
}

export interface ReviewsOpenArgs {
  /** Which one, as reviews.list, mirror.list or a write names it. */
  readonly review: string;
  /**
   * The print of the words the plugin saw waiting. When others wait there by now, it is refused and
   * not opened.
   */
  readonly print?: string;
  /**
   * What to mark to begin with. Left out, nothing, and so it is where what waits gives no such
   * choice.
   */
  readonly suggest?: ReviewLeaning;
}

export interface ReviewsOutcomeArgs {
  /** Which one, as reviews.propose named it, or a write of the plugin that waits. */
  readonly review: string;
}

export interface ReviewsProposeArgs {
  /** What it is to say, whole, in Markdown. */
  readonly text: string;
  /**
   * What it is about: a document to change, or the folder for a new document. Left out, a new
   * document with no folder.
   */
  readonly of?: Thing;
  /**
   * The print of what it said when the plugin read it. To change something it is needed, and for
   * something new it is refused. Only a plugin that may read it is told when it says something else
   * by now.
   */
  readonly print?: string;
  /** Why, on one line. The person reads it. */
  readonly why?: string;
}

export type SettingsChangedArgs = Record<string, never>;

export interface SettingsCheckArgs {
  /** Which page of the settings of Tisty, as ui.open names it. */
  readonly section: SettingsSection;
}

export type SettingsGetArgs = Record<string, never>;

export interface ShareCheckArgs {
  /** The share, as the plugin named it. */
  readonly share: string;
}

export interface ShareCreateArgs {
  /** The id of the document, as docs.list gives it. */
  readonly doc: string;
  /** The document as Markdown, not encrypted by Tisty. */
  readonly text: string;
  /** What the document is called. */
  readonly title: string;
  /** The share the plugin already holds of this document, which this one takes the place of. */
  readonly share?: string;
  /** How many days the person wants it to last. Left out, the plugin decides. */
  readonly ttlDays?: number;
}

export interface ShareDeleteArgs {
  /** The share, as the plugin named it. */
  readonly share: string;
}

export interface ShareRenewArgs {
  /** The share, as the plugin named it. */
  readonly share: string;
}

export interface StoreDeleteArgs {
  /** The name it was kept under. */
  readonly key: string;
  /** What it hangs from. Left out, what hangs from nothing. */
  readonly of?: Thing;
}

export interface StoreGetAllArgs {
  /** The next of the page before. Left out, from the start. */
  readonly after?: string;
  /** Only what is kept under this name, whatever it hangs from. Left out, all. */
  readonly key?: string;
}

export interface StoreGetArgs {
  /** The name it was kept under. */
  readonly key: string;
  /** What it hangs from. Left out, what hangs from nothing. */
  readonly of?: Thing;
}

export interface StoreListArgs {
  /** Only the names kept under this. Left out, those that hang from nothing. */
  readonly of?: Thing;
  /**
   * True for those that go to the person's other computers, false for those that stay on this one.
   * Left out, both.
   */
  readonly synced?: boolean;
}

export interface StoreSetArgs {
  /** A name the plugin chooses, with no control characters. It is never a path. */
  readonly key: string;
  /** Any JSON, up to 64 KB once written. */
  readonly value: unknown;
  /**
   * What it hangs from: a task, a document, an entry or a folder the plugin may read. It leaves
   * with it for good.
   */
  readonly of?: Thing;
  /**
   * Whether it goes to the person's other computers: true needs store.synced, false keeps it on
   * this one alone and takes it from the others. Left out, it stays where it was, and something new
   * stays on this computer, or goes to the others when the plugin has only store.synced.
   */
  readonly sync?: boolean;
}

export type SyncCheckArgs = Record<string, never>;

export type SyncRunArgs = Record<string, never>;

export interface TasksAddNoteArgs {
  /** The id of the task. */
  readonly task: string;
  /** What the note says. */
  readonly text: string;
}

export interface TasksCloseArgs {
  /** The id of the task, as tasks.list gives it. */
  readonly id: string;
  /** Whether to open it again instead. Left out, it is closed as done. */
  readonly reopen?: boolean;
}

export interface TasksCreateArgs {
  /** What the task says, in one line of up to 500 characters. */
  readonly title: string;
  /** The day it is for, as 2026-12-21, or 2026-12-21T09:30 with an hour in this computer's zone. */
  readonly day?: string;
  /** The day it is due by, written as day is. */
  readonly deadline?: string;
  /** The id of the list it goes in. Left out, the task goes in no list. */
  readonly list?: string;
  /** How much it asks of the person. Left out, it has none. */
  readonly priority?: Priority;
  /**
   * When it is to ring, up to 10, each with its hour, in the person's own time. It needs
   * notices.show too.
   */
  readonly reminders?: readonly string[];
  /**
   * The https:// page the task comes from, up to 2000 characters, with its host in ASCII as `new
   * URL()` writes it. A page makes one task: with one already, nothing is written and created is
   * false. Tisty takes away only what tracks, and takes GitHub's ways to write a page as one. The
   * rest is kept whole in the task, where the person reads it, so never send a page with a key in
   * it or a link that works once: one where Tisty sees a password or a key is refused.
   */
  readonly source?: string;
  /** Its first steps, in order: up to 50, each one line of up to 500 characters. */
  readonly steps?: readonly string[];
  /** Its tags, without #. */
  readonly tags?: readonly string[];
}

export interface TasksGetArgs {
  /** The id of the task. */
  readonly id: string;
}

export interface TasksListArgs {
  /** What next said, for the page that follows. */
  readonly after?: string;
  /** Only those that meet it. It may say the status in place of status, never both. */
  readonly every?: TaskFilter;
  /** With status closed, the first day they were done on, that day too. */
  readonly from?: string;
  /** The id of a list, for the tasks in it alone. */
  readonly list?: string;
  /** Which ones to list. Left out, the open ones. */
  readonly status?: TaskStatus;
  /** With status closed, the last day they were done on, that day too. */
  readonly to?: string;
}

export type TasksListListsArgs = Record<string, never>;

export interface TasksListNotesArgs {
  /** The id of the task. */
  readonly task: string;
  /** What next said, for the notes before those. */
  readonly after?: string;
}

export interface TasksListRecordsArgs {
  /** The id of the task. */
  readonly task: string;
}

export interface TasksSearchArgs {
  /**
   * The words to find, every one of them, with a "quoted phrase" whole. Blank, it finds nothing.
   */
  readonly query: string;
  /** Only those that meet it. */
  readonly every?: TaskFilter;
  /** How many to tell at most. Left out, 20. */
  readonly limit?: number;
}

export interface TasksUpdateArgs {
  /** The id of the task, as tasks.list gives it. What is left out stays as it is. */
  readonly id: string;
  /** The tags to put on it, without #. */
  readonly addTags?: readonly string[];
  /** The day it is for, or null for none. */
  readonly day?: string | null;
  /** The day it is due by, or null for none. */
  readonly deadline?: string | null;
  /** The id of the list it goes in, or null for none. */
  readonly list?: string | null;
  /** How it is put first, or null for no way. */
  readonly priority?: Priority | null;
  /**
   * When it is to ring, each with its hour, in the person's own time. These take the place of those
   * it had. A new one needs notices.show too.
   */
  readonly reminders?: readonly string[];
  /** The tags to take off it, without #. */
  readonly removeTags?: readonly string[];
  /** The steps to add, change or take out. The rest stay. */
  readonly steps?: readonly StepChange[];
  /**
   * What it is called. The reminders it has ring with this name, which needs no other permission.
   */
  readonly title?: string;
}

export interface TextsDrawArgs {
  /** The Markdown to draw, as a document of Tisty writes it. */
  readonly text: string;
}

export interface TextsOpenLinkArgs {
  /** The number texts.draw gave the link, in its data-link. */
  readonly link: number;
  /** The very text texts.draw was given. */
  readonly text: string;
}
