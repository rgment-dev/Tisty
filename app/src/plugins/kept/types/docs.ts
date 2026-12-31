// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { EntryGoes } from "tisty-api";
import type { FieldsRead, Filter, Outcome, Thing } from "./shared";

export interface DocsAddEntryArgs extends Omit<Before.DocsAddEntryArgs, "kind"> {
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
}

export interface DocsCreateArgs extends Before.DocsCreateArgs {
  /**
   * For a document for assistants, whether to go on where a file it would reach already says
   * something else. That file is left as it is and waits for the person. Left out, the call answers
   * unfit.
   */
  readonly leaveTaken?: boolean;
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

export interface DocsDrawArgs extends Omit<Before.DocsDrawArgs, "print"> {
  /**
   * The print docs.listEntries gave: the entries are drawn only while it still names what the
   * document says. Left out, as they are now.
   */
  readonly print?: string;
}

export interface DocsListArgs extends Before.DocsListArgs {
  /** Only those that meet it. Left out, all of them. */
  readonly every?: Filter;
  /** Whether each comes with what its headers say. Left out, without it. */
  readonly fields?: boolean;
}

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

export interface DocsMoveEntryArgs extends Omit<Before.DocsMoveEntryArgs, "heading" | "kind"> {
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
}

export interface DocsRemoveEntriesArgs {
  /** What goes. All of them go, or none. */
  readonly entries: readonly EntryRead[];
  /** The id of the document, as docs.list gives it. */
  readonly id: string;
}

export interface DocsSearchArgs extends Before.DocsSearchArgs {
  /** Only those that meet it. One whose header cannot be read now is left out. */
  readonly every?: Filter;
  /** Where to look. Left out, in all they say. */
  readonly in?: SoughtIn;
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

export interface DocsUpdateEntryArgs extends Omit<Before.DocsUpdateEntryArgs, "text"> {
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

/** Why nobody can tell whether a document meets a filter. */
export type ApartWhy =
  /** What it says cannot be read on this computer now. */
  | "unread"
  /** It says something beside does not name, or two things that cannot both be. */
  | "strange";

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
  /** The id of the document. Empty when none was made. */
  readonly id: string;
  /** Names what it says now, to send to docs.update. Empty when nothing was written. */
  readonly print: string;
  /** The name of what waits, as reviews.list gives it, or null when nothing does. */
  readonly review: string | null;
  /**
   * With try, each file of its own the document would go to, among those in places the plugin
   * reads. Empty otherwise.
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

export interface DocDrawn extends Before.DocDrawn {
  /** What the whole document says now, in one mark, the same docs.get gives. */
  readonly print: string;
}

export interface DocEntries extends Omit<Before.DocEntries, "items"> {
  /** What this page holds. */
  readonly items: readonly DocEntry[];
}

export interface DocEntry extends Omit<Before.DocEntry, "pieces"> {
  /**
   * Names what this entry says, heading and all, whatever the rest of the document says. Null for a
   * plugin made for 1.0.
   */
  readonly print: string | null;
  /** What it holds, in order. An entry with nothing under its heading has none. */
  readonly pieces: readonly DocPiece[];
}

export interface DocFound extends Before.DocFound {
  /** The document it is a page of, or null: it is none's, or the plugin may not read that one. */
  readonly above: DocAbove | null;
}

/** A document of a list, with what its headers say when they are asked for. */
export interface DocListed {
  /** The document it is a page of, or null: it is none's, or the plugin may not read that one. */
  readonly above: DocAbove | null;
  /** Whether it is archived, by itself or by what holds it. */
  readonly archived: boolean;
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

export interface DocPiece extends Before.DocPiece {
  /** The colour a note names, or null. */
  readonly hue: NoteHue | null;
  /** The mark an assistant left on a note, waiting for the person, or null. */
  readonly mark: IdeaMark | null;
  /**
   * Names what this piece says, whatever the rest of the document says. Null for a plugin made for
   * 1.0.
   */
  readonly print: string | null;
  /**
   * What the first line of a note says when it names no date, colour or side, or null. For a plugin
   * made for 1.0 the text begins with it too.
   */
  readonly title: string | null;
}

export interface DocRead extends Omit<Before.DocRead, "ideasFlagged"> {
  /**
   * What the header of the document says, by the name of each field, as docs.setFields takes it. It
   * is empty when there is no header, and null when Tisty cannot read it.
   */
  readonly fields: FieldsRead | null;
  /**
   * What the header its words begin with says, under that of the document, or null when they begin
   * with none Tisty reads.
   */
  readonly wordsFields: FieldsRead | null;
  /** The ideas on it an assistant left a mark on, waiting for the person. */
  readonly ideasFlagged: readonly MarkedIdea[];
}

export interface DocWritten extends Before.DocWritten {
  /** The entry that was written, or null when the call names none by an id that lasts. */
  readonly entry: EntryNow | null;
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

export interface EntryMoved extends Before.EntryMoved {
  /** The entry in its new place, or null when it went elsewhere. */
  readonly entry: EntryNow | null;
  /** What the document it was on says now, in one mark, for the next call. */
  readonly print: string;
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

export interface FolderCard extends Before.FolderCard {
  /** Whose computer it is for, or null when it is not one of assistants. */
  readonly computer: FolderOf | null;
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

/** Which header of a document. */
export type Header =
  /** The one of the document, which is made when it has none. */
  | "document"
  /**
   * The one its words begin with, under that of the document. In a document for assistants it is
   * made when they begin with none that is read, and in any other it is never made.
   */
  | "words";

export interface IdeaInstead extends Before.IdeaInstead {
  /** Whether the plugin cannot find it: it is there no longer, or it is out of its reach. */
  readonly gone: boolean;
  /** What it is called, or null when it has no title or gone is true. */
  readonly title: string | null;
}

export interface IdeaMark extends Omit<Before.IdeaMark, "instead"> {
  /** What holds it now, for one that is duplicate, moved or superseded, or null. */
  readonly instead: IdeaInstead | null;
}

export interface ListOfFolderCard extends Omit<Before.ListOfFolderCard, "items"> {
  /** What this page holds. */
  readonly items: readonly FolderCard[];
}

export interface MarkedIdea extends Omit<Before.MarkedIdea, "mark"> {
  /** The mark on it. */
  readonly mark: IdeaMark;
}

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

export interface SomeOfDocFound extends Omit<Before.SomeOfDocFound, "items"> {
  /** What fits. */
  readonly items: readonly DocFound[];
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
