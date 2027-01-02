// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { Answer, Body, FieldsRead, Filter, MadeBy, Outcome, Thing } from "./shapes";

/** Why nobody can tell whether a document meets a filter. */
export type ApartWhy =
  /** What it says cannot be read on this computer now. */
  | "unread"
  /** It says something beside does not name, or two things that cannot both be. */
  | "strange";

/** Who wrote something. Never the computer it came from. */
export type Author =
  /** The person. */
  | "person"
  /** An assistant. */
  | "agent"
  /** A plugin. */
  | "plugin";

/** One block of the plugin's own in a document it reads. */
export interface BlockFound {
  /** Whether its source was longer than fits. */
  readonly cut: boolean;
  /** The document it is in. */
  readonly doc: DocCard;
  /** The language it is written with, which may be mmd for mermaid. */
  readonly language: string;
  /** Its place among the document's blocks of that language, from 0. */
  readonly nth: number;
  /** The heading it sits under, or null when there is none but the document's own title. */
  readonly section: string | null;
  /** What the block holds. */
  readonly source: string;
}

/** Some days in a row. With neither end, any day. */
export interface DaySpan {
  /** The first one. */
  readonly from?: string;
  /** The last one, that day too. */
  readonly to?: string;
}

/** A line that says something was decided. */
export interface Decision {
  /** The line, from 1. */
  readonly line: number;
  /** Whether it is struck out. */
  readonly replaced: boolean;
  /** What it says. Past 100 characters it is cut and ends in … */
  readonly said: string;
}

/** The document another is a page of. */
export interface DocAbove {
  /** Its id. */
  readonly id: string;
  /** The language it is written in, or null when it says none. */
  readonly language: string | null;
  /** Its title, or null when it has none. */
  readonly title: string | null;
}

/** What became of a document the person may have to be shown before it is written. */
export interface DocAgreed {
  /**
   * Done once it was written, or once a try told it may be. Only a document for assistants may end
   * otherwise: waiting when it is left for the person, and declined when they said no.
   */
  readonly answer: Outcome;
  /** Always null in these two calls. */
  readonly entry: EntryNow | null;
  /** The id of the document. Empty when none was made, and when items was sent. */
  readonly id: string;
  /**
   * Names what it says now, to send to docs.update. Empty when nothing was written, and when items
   * was sent.
   */
  readonly print: string;
  /** The name of what waits, as reviews.list gives it, or null when nothing does. */
  readonly review: string | null;
  /**
   * With items, each document made, in the order they were asked for. With try, each file of its
   * own the document would go to, among those in places the plugin reads. Empty otherwise.
   */
  readonly things: readonly Thing[];
}

/** A document that may meet the filter, or may not. */
export interface DocApart {
  /** Its id. */
  readonly id: string;
  /** Why it is not told. */
  readonly why: ApartWhy;
}

/** A document, without its words. */
export interface DocCard {
  /** Whether it is archived, by itself or by what holds it. */
  readonly archived: boolean;
  /**
   * Who wrote the words it has now, or null when Tisty does not know. Of a proposal the person
   * approved, whoever proposed it. Another plugin is told of without its name.
   */
  readonly by: MadeBy | null;
  /** When it was last written, or null when that is not known. */
  readonly changedAt: string | null;
  /** When it was made, or null when that is not known. */
  readonly createdAt: string | null;
  /** Whether an assistant left a mark on it that waits for the person. */
  readonly flagged: boolean;
  /** The id of the folder it is in, or null when it is loose. */
  readonly folder: string | null;
  /** The id of the document, the same the links and the other calls name it by. */
  readonly id: string;
  /**
   * One of doc, diary and ideas, or the plugin's own type as it declared it. Another plugin's reads
   * doc.
   */
  readonly kind: string;
  /** The language it is written in, or null when it says none. */
  readonly language: string | null;
  /** Whether it is locked, by itself or by what holds it. */
  readonly locked: boolean;
  /**
   * The id of the document it is a page of, or null: it is none's, or the plugin may not read that
   * one.
   */
  readonly pageOf: string | null;
  /** Its tags. */
  readonly tags: readonly string[];
  /** Its title, or null when it has none. */
  readonly title: string | null;
}

/** Entries of a document, drawn as Tisty draws its Markdown. */
export interface DocDrawn {
  /** What this answer holds, in the order it was asked for. */
  readonly items: readonly DrawnEntry[];
  /**
   * What to send back as after, with the same entries, for what did not fit, or null when nothing
   * is left.
   */
  readonly next: string | null;
  /** What the whole document says now, in one mark, the same docs.get gives. */
  readonly print: string;
}

/** The entries of a document, in the order it has them. */
export interface DocEntries {
  /** What this page holds. */
  readonly items: readonly DocEntry[];
  /** What to send back as after for the entries that follow, or null when these are the last. */
  readonly next: string | null;
  /**
   * What the whole document says now, in one mark, the same docs.get gives. When it changes from
   * one page to the next, the document changed: start again.
   */
  readonly print: string;
}

/**
 * One entry of a document: a day in a type written by days, a note in the sheet of ideas or in a
 * document seen as notes, and in any other what goes from a heading to the next one, whatever their
 * levels.
 */
export interface DocEntry {
  /**
   * The day it is, as 2026-12-21, in a type written by days, or null. Two entries may be the same
   * day.
   */
  readonly day: string | null;
  /**
   * What names it. For a plugin made for 1.1 it goes on naming it when it moves, when it is changed
   * and when the rest of the document changes, and never names another. For one made for 1.0, only
   * while print stays the same.
   */
  readonly entry: string;
  /**
   * Its heading, or null for what the document says before the first one. The title of the document
   * is no heading.
   */
  readonly heading: string | null;
  /**
   * How deep its heading is, from 1 to 6, or null: it has none, or it is the first line of a note.
   */
  readonly level: number | null;
  /** What it holds, in order. An entry with nothing under its heading has none. */
  readonly pieces: readonly DocPiece[];
  /**
   * Names what this entry says, heading and all, whatever the rest of the document says. Null for a
   * plugin made for 1.0.
   */
  readonly print: string | null;
}

/** A document that holds the words. */
export interface DocFound {
  /** The document it is a page of, or null: it is none's, or the plugin may not read that one. */
  readonly above: DocAbove | null;
  /** Whether it is archived, by itself or by what holds it. */
  readonly archived: boolean;
  /**
   * Who wrote the words it has now, or null when Tisty does not know. Of a proposal the person
   * approved, whoever proposed it. Another plugin is told of without its name.
   */
  readonly by: MadeBy | null;
  /** When it was last written, or null when that is not known. */
  readonly changedAt: string | null;
  /** When it was made, or null when that is not known. */
  readonly createdAt: string | null;
  /** Whether an assistant left a mark on it that waits for the person. */
  readonly flagged: boolean;
  /** The id of the folder it is in, or null when it is loose. */
  readonly folder: string | null;
  /** The id of the document, the same the links and the other calls name it by. */
  readonly id: string;
  /**
   * One of doc, diary and ideas, or the plugin's own type as it declared it. Another plugin's reads
   * doc.
   */
  readonly kind: string;
  /** The language it is written in, or null when it says none. */
  readonly language: string | null;
  /**
   * A line that holds at least one of the words, or null when there is none to show, as when the
   * title holds them all.
   */
  readonly line: string | null;
  /** Whether it is locked, by itself or by what holds it. */
  readonly locked: boolean;
  /**
   * The id of the document it is a page of, or null: it is none's, or the plugin may not read that
   * one.
   */
  readonly pageOf: string | null;
  /** Its tags. */
  readonly tags: readonly string[];
  /** Its title, or null when it has none. */
  readonly title: string | null;
}

/** A document of a list, with what its headers say when they are asked for. */
export interface DocListed {
  /** The document it is a page of, or null: it is none's, or the plugin may not read that one. */
  readonly above: DocAbove | null;
  /** Whether it is archived, by itself or by what holds it. */
  readonly archived: boolean;
  /**
   * Who wrote the words it has now, or null when Tisty does not know. Of a proposal the person
   * approved, whoever proposed it. Another plugin is told of without its name.
   */
  readonly by: MadeBy | null;
  /** When it was last written, or null when that is not known. */
  readonly changedAt: string | null;
  /** When it was made, or null when that is not known. */
  readonly createdAt: string | null;
  /** What docs.get gives as fields, or null when they were not asked for or cannot be read now. */
  readonly fields: FieldsRead | null;
  /** Whether an assistant left a mark on it that waits for the person. */
  readonly flagged: boolean;
  /** The id of the folder it is in, or null when it is loose. */
  readonly folder: string | null;
  /** The id of the document, the same the links and the other calls name it by. */
  readonly id: string;
  /**
   * One of doc, diary and ideas, or the plugin's own type as it declared it. Another plugin's reads
   * doc.
   */
  readonly kind: string;
  /** The language it is written in, or null when it says none. */
  readonly language: string | null;
  /** Whether it is locked, by itself or by what holds it. */
  readonly locked: boolean;
  /**
   * The id of the document it is a page of, or null: it is none's, or the plugin may not read that
   * one.
   */
  readonly pageOf: string | null;
  /**
   * Where the person left it, from 0, among all the plugin reaches: of two in one folder, or two
   * pages of one document, the lower is first in the sidebar. It tells nothing else, and changes as
   * others move, come or go.
   */
  readonly position: number;
  /** Its tags. */
  readonly tags: readonly string[];
  /** Its title, or null when it has none. */
  readonly title: string | null;
  /** What docs.get gives as wordsFields, or null. */
  readonly wordsFields: FieldsRead | null;
}

/** One of several documents to make at once. */
export interface DocNew {
  /** What the document says, in Markdown. Its first heading is its title. */
  readonly text: string;
  /** The id of the folder it goes in. Left out, it is loose. */
  readonly folder?: string;
}

/** One piece of an entry. */
export interface DocPiece {
  /**
   * When it was written, as 2026-12-21 18:08 on the clock of whoever wrote it, in a signed piece or
   * a note that says so, or null.
   */
  readonly at: string | null;
  /**
   * What names it. For a plugin made for 1.1 it goes on naming it when it moves, when it is changed
   * and when the rest of the document changes, and never names another. For one made for 1.0, only
   * while print stays the same.
   */
  readonly entry: string;
  /** The colour a note names, or null. */
  readonly hue: NoteHue | null;
  /** What it is. */
  readonly kind: PieceKind;
  /** The mark an assistant left on a note, waiting for the person, or null. */
  readonly mark: IdeaMark | null;
  /**
   * Names what this piece says, whatever the rest of the document says. Null for a plugin made for
   * 1.0.
   */
  readonly print: string | null;
  /**
   * What it says, in Markdown. A signed piece starts with the line that signs it; a note comes
   * without the marks that make it one.
   */
  readonly text: Body;
  /**
   * What the first line of a note says when it names no date, colour or side, or null. For a plugin
   * made for 1.0 the text begins with it too.
   */
  readonly title: string | null;
  /** Who signed it, in a signed piece, or null. */
  readonly via: string | null;
}

/** A document with its words. */
export interface DocRead {
  /** Whether it is archived, by itself or by what holds it. */
  readonly archived: boolean;
  /** What the document says, in Markdown. */
  readonly body: Body;
  /**
   * Who wrote the words it has now, or null when Tisty does not know. Of a proposal the person
   * approved, whoever proposed it. Another plugin is told of without its name.
   */
  readonly by: MadeBy | null;
  /** When it was last written, or null when that is not known. */
  readonly changedAt: string | null;
  /** When it was made, or null when that is not known. */
  readonly createdAt: string | null;
  /**
   * What the header of the document says, by the name of each field, as docs.setFields takes it. It
   * is empty when there is no header, and null when Tisty cannot read it.
   */
  readonly fields: FieldsRead | null;
  /** Whether an assistant left a mark on it that waits for the person. */
  readonly flagged: boolean;
  /** The id of the folder it is in, or null when it is loose. */
  readonly folder: string | null;
  /** The id of the document, the same the links and the other calls name it by. */
  readonly id: string;
  /** The ideas on it an assistant left a mark on, waiting for the person. */
  readonly ideasFlagged: readonly MarkedIdea[];
  /**
   * One of doc, diary and ideas, or the plugin's own type as it declared it. Another plugin's reads
   * doc.
   */
  readonly kind: string;
  /** The language it is written in, or null when it says none. */
  readonly language: string | null;
  /** Whether it is locked, by itself or by what holds it. */
  readonly locked: boolean;
  /** What to send as after for the words that follow, or null when there are no more. */
  readonly next: string | null;
  /**
   * The id of the document it is a page of, or null: it is none's, or the plugin may not read that
   * one.
   */
  readonly pageOf: string | null;
  /**
   * Names these exact words, for docs.update to change them only while they stand. Null when they
   * are not the whole document.
   */
  readonly print: string | null;
  /** Its tags. */
  readonly tags: readonly string[];
  /** Its title, or null when it has none. */
  readonly title: string | null;
  /**
   * What the header its words begin with says, under that of the document, or null when they begin
   * with none Tisty reads.
   */
  readonly wordsFields: FieldsRead | null;
}

/** A document that was written. */
export interface DocWritten {
  /** The entry that was written, or null when the call names none by an id that lasts. */
  readonly entry: EntryNow | null;
  /** The id of the document. */
  readonly id: string;
  /** Names what it says now, to send to docs.update. */
  readonly print: string;
}

/** One page of the documents. */
export interface DocsListed {
  /** Those of this page nobody can tell yet if every takes in. They have not left it. */
  readonly apart: readonly DocApart[];
  /** What this page holds. */
  readonly items: readonly DocListed[];
  /** What to send back as after for the page that follows, or null when this is the last. */
  readonly next: string | null;
}

/** One entry, or one piece of it, drawn. */
export interface DrawnEntry {
  /** The entry or the piece, as it was asked for. */
  readonly entry: string;
  /**
   * Each of its pieces in a section that names it in data-entry, without the heading. Still, with
   * its pictures inside: no scripts, no addresses, and a number in data-link on each link.
   */
  readonly html: string;
}

/** How the days of an open task stand today. */
export type Due =
  /** They are still to come. */
  | "ahead"
  /** It is for today. */
  | "today"
  /** Its day passed and it has no deadline. */
  | "late"
  /** Its day came and its deadline is still far. */
  | "underway"
  /** Its deadline is near. */
  | "due-soon"
  /** Its deadline passed. */
  | "overdue";

/** How it ended when the person was asked to take an entry out. */
export interface EntryDeleted {
  /** Whether the entry went. */
  readonly answer: Answer;
  /**
   * The print that names the document now, for the next call. The one asked with when nothing went.
   */
  readonly print: string;
}

/** What an entry becomes when it is moved. */
export type EntryGoes =
  /** A task. */
  | "task"
  /** A note at the end of another document. */
  | "doc"
  /** A note under today in the diary. */
  | "diary";

/** Where an entry went. */
export interface EntryMoved {
  /** The entry in its new place, or null when it went elsewhere. */
  readonly entry: EntryNow | null;
  /** The id of the task or of the document that has it now. */
  readonly id: string;
  /** What the document it was on says now, in one mark, for the next call. */
  readonly print: string;
  /**
   * Whether it was taken off where it was. When false, that document changed or was being written
   * meanwhile, and the entry is in both: do not move it again.
   */
  readonly removed: boolean;
  /**
   * The title of the task it became, once Tisty read the days and tags in its words, or null when
   * it went elsewhere.
   */
  readonly title: string | null;
}

/** An entry as it is after a write. */
export interface EntryNow {
  /** What names it, as docs.listEntries does. */
  readonly entry: string;
  /** Names what it says now. */
  readonly print: string;
}

/** One entry, as it was when the plugin read it. */
export interface EntryRead {
  /** The entry or the piece, as docs.listEntries names it. */
  readonly entry: string;
  /**
   * Its print, or that of the document, as docs.listEntries or the last write gave it: it goes only
   * while it still names what it says.
   */
  readonly print: string;
}

/** What changes in one document. */
export interface FieldsOf {
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
  /** The tags to put on it, without #. */
  readonly addTags?: readonly string[];
  /** What each field is to say, by its name, or null to take it out. Those left out stay. */
  readonly fields?: Readonly<Record<string, string | number | boolean | readonly string[] | null>>;
  /**
   * The id of the folder it goes in, or null for none. Left out, it stays where it is, save a
   * document for an assistant that stands in the folder of that assistant on this computer: when
   * its header names another one, it goes to the folder of that other one, unless another document
   * for an assistant that the call does not name would go along. A document for assistants goes
   * only in a folder of theirs for the computer its header says, or for all of them.
   */
  readonly folder?: string | null;
  /** Which header the fields are in. Left out, that of the document. */
  readonly header?: Header;
  /**
   * The print docs.get or the last write gave: it changes only while it still names what the
   * document says. Left out, whatever it says now.
   */
  readonly print?: string;
  /**
   * The tags to take off it, without #. One written in its words cannot be taken off, and naming it
   * refuses the whole call.
   */
  readonly removeTags?: readonly string[];
}

/** What Tisty knows of a file. */
export interface FileFacts {
  /** How many bytes it has. */
  readonly bytes: number;
  /** When it last changed, or null when it is not on this computer. */
  readonly changedAt: string | null;
}

/** A folder of documents. */
export interface FolderCard {
  /** The name of its colour, or null. */
  readonly color: string | null;
  /** Whose computer it is for, or null when it is not one of assistants. */
  readonly computer: FolderOf | null;
  /** The name of its icon, or null. */
  readonly icon: string | null;
  /** The id of the folder. */
  readonly id: string;
  /** Its name, as the person sees it. */
  readonly name: string;
  /** The id of the folder it is in, or null: it is in none, or in one out of reach. */
  readonly parent: string | null;
  /** Whether the person has the plugin show this very folder. What is under it goes with it. */
  readonly shown: boolean;
}

/** Whose computer what a folder of assistants holds is for. */
export type FolderOf =
  /** This one. */
  | "this"
  /** Another of the person's, which is never named. What it holds is only read here. */
  | "other"
  /** None in particular. */
  | "everyone";

/** Two nodes Tisty guesses go together, though nobody linked them. */
export interface Guess {
  /** The place of one of them in nodes. */
  readonly from: number;
  /** How sure the guess is, from 0 to 1. */
  readonly score: number;
  /** The words they share. */
  readonly shared: readonly string[];
  /** The place of the other in nodes. */
  readonly to: number;
}

/** Something Tisty guesses goes with it. */
export interface Guessed {
  /**
   * The id of the node: that of its task, its document or its file, or the name of its tag after a
   * #.
   */
  readonly id: string;
  /** What it is. */
  readonly kind: NodeKind;
  /** What made Tisty guess it. */
  readonly method: GuessedBy;
  /** How sure the guess is, from 0 to 1. */
  readonly score: number;
  /** The words they share. */
  readonly shared: readonly string[];
  /** How it stands, or null. */
  readonly state: NodeState | null;
  /** Its title, or its name for a tag or a file. */
  readonly title: string;
}

/** What made Tisty guess that two things go together. */
export type GuessedBy =
  /** Words they share. */
  | "words"
  /** Words they share, one of them misspelt. */
  | "typo"
  /** Words that mean the same. */
  | "dictionary";

/** Which header of a document. */
export type Header =
  /** The one of the document, which is made when it has none. */
  | "document"
  /**
   * The one its words begin with, under that of the document. In a document for assistants it is
   * made when they begin with none that is read, and in any other it is never made.
   */
  | "words";

/** What holds now what an idea said. */
export interface IdeaInstead {
  /** Whether the plugin cannot find it: it is there no longer, or it is out of its reach. */
  readonly gone: boolean;
  /** The heading of the idea in that document, or null for all of it. */
  readonly heading: string | null;
  /** Its id, as tasks.get or docs.get takes it. It may be gone, or out of reach. */
  readonly id: string;
  /** What it is. */
  readonly kind: InsteadKind;
  /** What it is called, or null when it has no title or gone is true. */
  readonly title: string | null;
}

/** Why an assistant left a mark, waiting for the person. */
export interface IdeaMark {
  /** When it was left. */
  readonly at: string;
  /** What holds it now, for one that is duplicate, moved or superseded, or null. */
  readonly instead: IdeaInstead | null;
  /** Why it should go, or null when the assistant did not say. */
  readonly reason: IdeaReason | null;
  /** What the assistant said. */
  readonly said: string;
  /** The name of the assistant that left it, as the person reads it, or null. */
  readonly via: string | null;
}

/** Why an idea should go. */
export type IdeaReason =
  /** It says the same as another. */
  | "duplicate"
  /** It is somewhere else now. */
  | "moved"
  /** Another took its place. */
  | "superseded"
  /** What it says is not so. */
  | "wrong"
  /** Its time has passed. */
  | "obsolete"
  /** It was only a jotting. */
  | "scratch";

/** What a mark points to. */
export type InsteadKind =
  /** A task. */
  | "task"
  /** A document. */
  | "doc";

/** How much did not fit. */
export interface LeftOut {
  /** How many links. */
  readonly edges: number;
  /** How many nodes. */
  readonly nodes: number;
}

/** A task or a document with what is beside it, naming only what the plugin reaches. */
export interface LinkCard {
  /**
   * The tisty:// link of a task, a document or a page, as Tisty copies it for the person. Null for
   * a tag or a file, and when it could not be known.
   */
  readonly address: string | null;
  /** The tasks made from it. */
  readonly born: readonly Near[];
  /** How many bytes a document has, or null. */
  readonly bytes: number | null;
  /** When a document was last written, or null. */
  readonly changedAt: string | null;
  /** What cites it. */
  readonly citedBy: readonly Near[];
  /** What it cites. */
  readonly cites: readonly Near[];
  /** When a document was made, or null. */
  readonly createdAt: string | null;
  /** The day a task is for, as 2026-12-21, or null. */
  readonly day: string | null;
  /** The day a task is due by, as 2026-12-21, or null. */
  readonly deadline: string | null;
  /** The lines of a document that say something was decided, up to 60. */
  readonly decisions: readonly Decision[];
  /** How many more of them there are. */
  readonly decisionsMore: number;
  /** The files it uses. */
  readonly files: readonly UsedFile[];
  /** What Tisty guesses goes with it. */
  readonly guessed: readonly Guessed[];
  /**
   * The id of the node: that of its task, its document or its file, or the name of its tag after a
   * #.
   */
  readonly id: string;
  /** What came from its ideas. */
  readonly ideas: readonly Near[];
  /** The sheet of ideas it came from, or null. */
  readonly ideasFrom: Near | null;
  /** What it is. */
  readonly kind: NodeKind;
  /** The language a document is written in, or null. */
  readonly language: string | null;
  /** The same document in other languages. */
  readonly languages: readonly Tongue[];
  /** How many lines a document has, or null. */
  readonly lines: number | null;
  /** The addresses a task keeps. */
  readonly links: readonly string[];
  /** What mentions it. */
  readonly mentionedBy: readonly Near[];
  /** What it mentions. */
  readonly mentions: readonly Near[];
  /** What a task was made from, or null. */
  readonly origin: Near | null;
  /** The document it is a page of, or null. */
  readonly pageOf: Near | null;
  /** Its pages. */
  readonly pages: readonly Near[];
  /** The task it is part of, or null. */
  readonly partOf: Near | null;
  /** The tasks that are part of it. */
  readonly parts: readonly Near[];
  /** The name of the folder or the list it is in, or null. */
  readonly place: string | null;
  /** How much a task asks of the person, or null. */
  readonly priority: Priority | null;
  /**
   * All that ties it to something else, each with its name and its way. What Tisty only guesses is
   * not here.
   */
  readonly relations: readonly Relation[];
  /** The headings of a document, in order. */
  readonly sections: readonly Section[];
  /** Where a task came from, or null. */
  readonly source: string | null;
  /**
   * How the days of a task stand today, or null for a document, a task with none and one that is
   * not open.
   */
  readonly standing: Due | null;
  /** How it stands. */
  readonly state: NodeState;
  /** How many steps a task has, or null when it has none. */
  readonly steps: StepsCount | null;
  /** Its tags. */
  readonly tags: readonly string[];
  /** Its title, or its name for a tag or a file. */
  readonly title: string;
  /** How many words a document has, or null. */
  readonly words: number | null;
}

/** A folder or a list some node is in. */
export interface LinkGroup {
  /** Whether it holds what assistants read of themselves. */
  readonly agents: boolean;
  /** The name of its colour, or null. */
  readonly color: string | null;
  /** The id of the folder or the list. */
  readonly id: string;
  /** Its name, as the person sees it. */
  readonly name: string;
  /**
   * Whether Tisty keeps it for something of its own, so what is in it is not the person's everyday
   * notes.
   */
  readonly reserved: boolean;
}

/** A list of tasks. */
export interface ListCard {
  /** Whether the person put it away. */
  readonly archived: boolean;
  /** Its color as Tisty names it, or null. */
  readonly color: string | null;
  /** The id of the list. */
  readonly id: string;
  /** Its name. */
  readonly name: string;
}

/** One page of a list that can be read to its end. */
export interface ListOfFolderCard {
  /** What this page holds. */
  readonly items: readonly FolderCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfListCard {
  /** What this page holds. */
  readonly items: readonly ListCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfTaskCard {
  /** What this page holds. */
  readonly items: readonly TaskCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfTaskNote {
  /** What this page holds. */
  readonly items: readonly TaskNote[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfTaskRecord {
  /** What this page holds. */
  readonly items: readonly TaskRecord[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** An idea with a mark on it. */
export interface MarkedIdea {
  /** The heading of the idea. */
  readonly heading: string;
  /** The mark on it. */
  readonly mark: IdeaMark;
  /** What the idea says. */
  readonly text: string;
}

/** Something beside a task or a document. */
export interface Near {
  /**
   * The id of the node: that of its task, its document or its file, or the name of its tag after a
   * #.
   */
  readonly id: string;
  /** What it is. */
  readonly kind: NodeKind;
  /** How it stands, or null for a tag or a file. */
  readonly state: NodeState | null;
  /** Its title, or its name for a tag or a file. */
  readonly title: string;
}

/** The links between what the plugin reaches. */
export interface Network {
  /**
   * The links, each as numbers. The first three are the places in nodes of what links and of what
   * is linked, and the kind, which is 0 for a citation, 1 for a mention, 2 for what holds what, 3
   * for a tag and 4 for a file it uses. More numbers may follow them in a later version, and a kind
   * you do not know may come: leave them.
   */
  readonly edges: readonly (readonly [number, number, number, ...number[]])[];
  /** The folders and the lists the nodes are in. */
  readonly groups: readonly LinkGroup[];
  /** What Tisty guesses goes together. */
  readonly guessed: readonly Guess[];
  /** How much did not fit, or null when all did. */
  readonly leftOut: LeftOut | null;
  /** The place in nodes of the one to start beside, or null. */
  readonly near: number | null;
  /** What is linked. */
  readonly nodes: readonly Node[];
}

/** A node of the links. */
export interface Node {
  /** The day it was last touched, as 2026-12-21, or null when that is not known. */
  readonly day: string | null;
  /** The id of the folder or the list it is in, or null. */
  readonly group: string | null;
  /**
   * The id of the node: that of its task, its document or its file, or the name of its tag after a
   * #.
   */
  readonly id: string;
  /** What it is. */
  readonly kind: NodeKind;
  /** How it stands, or null for a tag or a file. */
  readonly state: NodeState | null;
  /** Its title, or its name for a tag or a file. */
  readonly title: string;
}

/** Which nodes of the links. What it leaves out is not told, nor counted. */
export interface NodeFilter {
  /** Of the documents, only those that meet it. One whose header cannot be read now is left out. */
  readonly docs?: Filter;
  /**
   * Any of these kinds. Left out or empty, all of them. A tag or a file comes only beside a task or
   * a document that comes.
   */
  readonly kinds?: readonly NodeKind[];
  /** Of the tasks, only those that meet it. */
  readonly tasks?: TaskFilter;
}

/** What a node of the links is. */
export type NodeKind =
  /** A document. */
  | "doc"
  /** A page of a document. */
  | "page"
  /** A task. */
  | "task"
  /** A tag. */
  | "tag"
  /** A file kept in Tisty. */
  | "file";

/** How a task or a document stands. */
export type NodeState =
  /** A task still to do, or a document in use. */
  | "open"
  /** A task an assistant says is done, waiting for the person. */
  | "said-done"
  /** A task an assistant says is not to be done, waiting for the person. */
  | "said-dropped"
  /** A task that was done. */
  | "done"
  /** A task that was dropped. */
  | "dropped"
  /** A document that was archived. */
  | "archived";

/** The colour of the paper of a note. */
export type NoteHue =
  | "pink"
  | "coral"
  | "orange"
  | "yellow"
  | "lime"
  | "green"
  | "teal"
  | "cyan"
  | "blue"
  | "lavender"
  | "violet"
  | "magenta";

/** The note that was written. */
export interface NoteWritten {
  /** The id of the note. */
  readonly id: string;
}

/** Whose task it is. */
export type Owner =
  /** The person's. */
  | "person"
  /** An assistant's. */
  | "agent";

/** What a piece of an entry is. */
export type PieceKind =
  /** Words of the document. */
  | "words"
  /**
   * Words an assistant or a plugin signed, in a type written by days. They go on to the next one
   * signed, the next note or the end of the day.
   */
  | "signed"
  /** A short note. */
  | "note";

/** A small picture of a file. */
export interface Preview {
  /** The picture as a data: address, made anew and no wider than 640 pixels. */
  readonly image: string;
}

/** How much a task asks of the person. */
export type Priority =
  /** Do it first. */
  | "do"
  /** Plan when to do it. */
  | "decide"
  /** Let someone else do it. */
  | "delegate"
  /** It can wait. */
  | "minor";

/** What a record keeps. */
export type RecordKind =
  /** A pull request. With no url, a branch that has none yet. */
  | "pr"
  /** An issue. */
  | "issue"
  /** Something left to do. */
  | "pending";

/** Where a record stands. */
export type RecordStage =
  /** It is under way. */
  | "open"
  /** A check or a review failed. */
  | "failed"
  /** What failed was fixed. */
  | "fixed"
  /** It was merged. */
  | "merged"
  /** It was solved. */
  | "solved"
  /** It was given up. */
  | "discarded";

/** Something tied to a task or a document. */
export interface Relation {
  /** The id of the node at the other end. */
  readonly id: string;
  /** What it is. */
  readonly kind: NodeKind;
  /** What ties them. */
  readonly name: RelationName;
  /** How it stands, or null for a tag, a file or a translation. */
  readonly state: NodeState | null;
  /** Its title, or its name for a tag or a file. Null for a translation. */
  readonly title: string | null;
  /** Which way it goes. */
  readonly way: RelationWay;
}

/** What ties two things. */
export type RelationName =
  /** The one it leaves from is a part of the other, both tasks. */
  | "part-of"
  /** The one it leaves from is a page of the other, both documents. */
  | "page-of"
  /** The one it leaves from is a task made from the other. */
  | "made-from"
  /** The one it leaves from came out of a note of the other. */
  | "taken-from"
  /** Both are the same document, each in its language. */
  | "translation"
  /** The one it leaves from cites the other with a link. */
  | "cites"
  /** The one it leaves from says the other's name. */
  | "mentions"
  /** The one it leaves from shows or links the other, a file. */
  | "uses"
  /** The one it leaves from wears the other, a tag. */
  | "tagged";

/** Which way a relation goes. */
export type RelationWay =
  /** It leaves from what was asked for. */
  | "out"
  /** It comes to what was asked for. */
  | "in"
  /** Both ways alike. */
  | "both";

/** A heading and what is under it. */
export interface Section {
  /** Its first byte, and the one past its last. */
  readonly bytes: Span;
  /** How deep it is, from 1. */
  readonly level: number;
  /** Its first and its last line, from 1. */
  readonly lines: Span;
  /** What the heading says. */
  readonly title: string;
}

/** What fits of a list that is not read to its end. */
export interface SomeOfBlockFound {
  /** What fits. */
  readonly items: readonly BlockFound[];
  /** Whether there was more than fits; never how much. */
  readonly more: boolean;
}

/** What fits of a list that is not read to its end. */
export interface SomeOfDocFound {
  /** What fits. */
  readonly items: readonly DocFound[];
  /** Whether there was more than fits; never how much. */
  readonly more: boolean;
}

/** What fits of a list that is not read to its end. */
export interface SomeOfTaskFound {
  /** What fits. */
  readonly items: readonly TaskFound[];
  /** Whether there was more than fits; never how much. */
  readonly more: boolean;
}

/** Where words are looked for. */
export type SoughtIn =
  /** In their titles and in what they say. */
  | "all"
  /**
   * In their titles and in that of the document each is a page of. It opens no document, so it may
   * be asked at every key. Blank, it gives those changed last.
   */
  | "titles";

/** From one place to another. */
export interface Span {
  /** Where it begins. */
  readonly from: number;
  /** Where it ends. */
  readonly to: number;
}

/** A step of a task. */
export interface StepCard {
  /** Whether it is ticked. */
  readonly done: boolean;
  /** The id of the step. */
  readonly id: string;
  /** What the step says. */
  readonly text: string;
}

/** One step to add, change or take out. */
export interface StepChange {
  /** Whether it is ticked. */
  readonly done?: boolean;
  /** The id of the step, as tasks.get gives it. Left out, it is a new one, and text is needed. */
  readonly id?: string;
  /** Whether to take it out. */
  readonly remove?: boolean;
  /** What it is to say. */
  readonly text?: string;
}

/** How many steps a task has. */
export interface StepsCount {
  /** How many are done. */
  readonly done: number;
  /** How many an assistant says are done, waiting for the person. */
  readonly saidDone: number;
  /** How many there are. */
  readonly total: number;
}

/** A task, without what it holds. */
export interface TaskCard {
  /** Whether it is done. */
  readonly closed: boolean;
  /** When it was done, or null while it is open. */
  readonly closedAt: string | null;
  /**
   * The day it counts for once done, as from and to of tasks.list read it, or null while it is
   * open. It is the day it was done on, or the one it was for when the person marked a past turn of
   * a task that repeats.
   */
  readonly closedOn: string | null;
  /** The day it is for, or null. With an hour, it is in this computer's zone. */
  readonly day: string | null;
  /** The day it is due by, or null, written as day is. */
  readonly deadline: string | null;
  /** The id of the task. */
  readonly id: string;
  /** The id of its list, or null when it is in none. */
  readonly list: string | null;
  /** Whose task it is. */
  readonly owner: Owner;
  /**
   * The id of the task it is a part of, or null. Null too when the plugin does not reach that one.
   */
  readonly partOf: string | null;
  /** Its priority, or null when the person gave it none. */
  readonly priority: Priority | null;
  /** Its tags, without their #. */
  readonly tags: readonly string[];
  /** What the task says. */
  readonly title: string;
}

/** Which tasks: those that meet all of what it says. An empty list asks for nothing. */
export interface TaskFilter {
  /** The day it is for. One with no day is left out. */
  readonly day?: DaySpan;
  /** The day it is due by. One with no deadline is left out. */
  readonly deadline?: DaySpan;
  /** The ids of some lists, for the tasks in any of them. */
  readonly lists?: readonly string[];
  /** Whose it is. */
  readonly owner?: Owner;
  /** The id of a task, for its parts. */
  readonly partOf?: string;
  /** Any of these priorities. */
  readonly priorities?: readonly Priority[];
  /** Whether they are still to do or done. */
  readonly status?: TaskStatus;
  /** The tags it wears, all of them, without #. */
  readonly tags?: readonly string[];
}

/** A task that holds the words. */
export interface TaskFound {
  /** Whether it is done. */
  readonly closed: boolean;
  /** When it was done, or null while it is open. */
  readonly closedAt: string | null;
  /**
   * The day it counts for once done, as from and to of tasks.list read it, or null while it is
   * open. It is the day it was done on, or the one it was for when the person marked a past turn of
   * a task that repeats.
   */
  readonly closedOn: string | null;
  /** The day it is for, or null. With an hour, it is in this computer's zone. */
  readonly day: string | null;
  /** The day it is due by, or null, written as day is. */
  readonly deadline: string | null;
  /** The id of the task. */
  readonly id: string;
  /**
   * A line that holds at least one of the words, or null when there is none to show, as when the
   * title holds them all.
   */
  readonly line: string | null;
  /** The id of its list, or null when it is in none. */
  readonly list: string | null;
  /** Whose task it is. */
  readonly owner: Owner;
  /**
   * The id of the task it is a part of, or null. Null too when the plugin does not reach that one.
   */
  readonly partOf: string | null;
  /** Its priority, or null when the person gave it none. */
  readonly priority: Priority | null;
  /** Its tags, without their #. */
  readonly tags: readonly string[];
  /** What the task says. */
  readonly title: string;
}

/** A note in a task's journal. */
export interface TaskNote {
  /** When it was written. */
  readonly at: string;
  /** What the note says. A secret Tisty knows by its shape comes cut out. */
  readonly body: Body;
  /** Who wrote it. */
  readonly by: Author;
  /** The id of the note. */
  readonly id: string;
  /** The id of the note that took its place, or null. */
  readonly replacedBy: string | null;
  /** The id of the step it is about, or null when it is about the whole task. */
  readonly step: string | null;
  /**
   * The assistant's name or the plugin's id, or null when it is not known or the person wrote it.
   */
  readonly via: string | null;
}

/** A task with what it holds. */
export interface TaskRead {
  /** Whether it is done. */
  readonly closed: boolean;
  /** When it was done, or null while it is open. */
  readonly closedAt: string | null;
  /**
   * The day it counts for once done, as from and to of tasks.list read it, or null while it is
   * open. It is the day it was done on, or the one it was for when the person marked a past turn of
   * a task that repeats.
   */
  readonly closedOn: string | null;
  /** The day it is for, or null. With an hour, it is in this computer's zone. */
  readonly day: string | null;
  /** The day it is due by, or null, written as day is. */
  readonly deadline: string | null;
  /** What was written to describe it, or null. */
  readonly description: string | null;
  /** The id of the task. */
  readonly id: string;
  /** The id of its list, or null when it is in none. */
  readonly list: string | null;
  /** Whose task it is. */
  readonly owner: Owner;
  /**
   * What its page says, or null when it has none. Null too when docs.read does not reach it, which
   * a plugin kept to one folder never does.
   */
  readonly page: Body | null;
  /**
   * The id of the task it is a part of, or null. Null too when the plugin does not reach that one.
   */
  readonly partOf: string | null;
  /** Its priority, or null when the person gave it none. */
  readonly priority: Priority | null;
  /**
   * What helps to understand it: pages, tickets, commits, and the tasks and documents the plugin
   * reads. A session of an assistant, a folder or a file of a computer and an address with a key in
   * it are never told.
   */
  readonly references: readonly TaskReference[];
  /** When it is to ring, soonest first, each written as day is. */
  readonly reminders: readonly string[];
  /** Its steps, in order. */
  readonly steps: readonly StepCard[];
  /** Its tags, without their #. */
  readonly tags: readonly string[];
  /** What the task says. */
  readonly title: string;
}

/** A pull request, an issue or something pending, filed on a task. */
export interface TaskRecord {
  /** When it was written. */
  readonly at: string;
  /** Its branch, or null. */
  readonly branch: string | null;
  /** Who wrote it. */
  readonly by: Author;
  /** Its last commit, or null. */
  readonly commit: string | null;
  /** The id of the record. */
  readonly id: string;
  /** What it is. */
  readonly kind: RecordKind;
  /** Its repository, or null. */
  readonly repo: string | null;
  /** Where it stands. */
  readonly stage: RecordStage;
  /** The id of the step it is about, or null when it is about the whole task. */
  readonly step: string | null;
  /** Its title. */
  readonly title: string;
  /** What it is, in a word: pr, issue or pending today, and others later. */
  readonly type: string;
  /** Its address, or null. */
  readonly url: string | null;
  /**
   * The assistant's name or the plugin's id, or null when it is not known or the person wrote it.
   */
  readonly via: string | null;
  /** Why it stands where it does, or null. */
  readonly why: string | null;
}

/** Something that helps to understand a task or one of its steps. */
export interface TaskReference {
  /** Its id. */
  readonly id: string;
  /**
   * What it points at, such as pr, issue, ticket, commit, branch, page, web, doc or task. A later
   * version may name others.
   */
  readonly kind: string;
  /** The repository of a commit or a branch, or null. */
  readonly repo: string | null;
  /** The id of the step it is about, or null when it is about the whole task. */
  readonly step: string | null;
  /**
   * Its address, the id of a document or a task, the hash of a commit or the name of a branch, or
   * null.
   */
  readonly target: string | null;
  /** Its title, or null. */
  readonly title: string | null;
}

/** Which tasks to list. */
export type TaskStatus =
  /** Those still to do. */
  | "open"
  /** Those done. One that was dropped is never told. */
  | "closed";

/** The task that was written, or the one its source already had. */
export interface TaskWritten {
  /** Whether it was written now. Always true without source. */
  readonly created: boolean;
  /**
   * The id of the task, or null when there is one already that the plugin does not reach, or that
   * the person let go.
   */
  readonly id: string | null;
}

/** The same document in another language. */
export interface Tongue {
  /** The id of that document. */
  readonly doc: string;
  /** The language. */
  readonly language: string;
}

/** A file it uses. */
export interface UsedFile {
  /** The id of the file. */
  readonly id: string;
  /** The words that show it, or null. */
  readonly shows: string | null;
}
