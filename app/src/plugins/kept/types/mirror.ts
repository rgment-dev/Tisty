// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Filter, Inside, Outcome, Thing } from "./shared";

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

/** A piece of a file, when the rest of it is not the mirror's. */
export interface FilePart {
  /**
   * Where it is: the path of the key or of the list, with dots, the heading, or what the line
   * starts with.
   */
  readonly at: string;
  /** Which piece. */
  readonly kind: PartKind;
}

/** How a program of Windows is given a line to run. */
export type LineFor =
  /** For cmd. */
  | "cmd"
  /** For PowerShell. */
  | "powershell"
  /** For a shell as those of Linux, as bash. */
  | "sh";

/** One page of a list that can be read to its end. */
export interface ListOfMirrorCard {
  /** What this page holds. */
  readonly items: readonly MirrorCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One mirror to keep. */
export interface MirrorAsked {
  /** What it keeps in step. */
  readonly from: MirrorFrom;
  /** Which way it goes. */
  readonly way: MirrorWay;
  /**
   * In which way to ask the person every time. Left out, in none, but for what always waits, as
   * each change of a file that another program runs.
   */
  readonly asks?: MirrorAsks;
  /** How a new file is. */
  readonly born?: MirrorBorn;
  /** Where a long file may be cut. Only with shaped. */
  readonly cut?: MirrorCut;
  /**
   * Whether what the person approved on another computer waits for their yes before it first goes
   * out on this one. After that it goes on by itself, but for what says it is for one computer,
   * which waits each time.
   */
  readonly elsewhere?: boolean;
  /**
   * Whether each thing waits for the person's yes before it first goes out, on each computer. That
   * yes is for all the places of the mirror, and after it the thing goes on by itself.
   */
  readonly first?: boolean;
  /**
   * The name the plugin gives it, with letters, digits, dots, dashes or underscores. The one it
   * already keeps by that name is changed. Left out, it is a new one and Tisty names it.
   */
  readonly mirror?: string;
  /**
   * Whether a new file of that place becomes a document of the folder of Tisty it is kept with,
   * which goes both ways from then on. Left out, it does not. Only with way both, one folder of
   * Tisty in from, alone or with fields, and one place in to. A file whose document would not go
   * back to that same file waits, and one whose document the person took away is not brought again.
   */
  readonly new?: boolean;
  /**
   * Whether the plugin turns the files into Markdown and back, with mirror.shape. Left out, Tisty
   * does. One that is shaped asks in no way each time, keeps no own data, and says no born, no
   * part, no head and no takes but whole.
   */
  readonly shaped?: boolean;
  /**
   * Where, one or several. Left out, what is not a document yet comes to Tisty as one, in the
   * folder the person chooses in the same question. That takes mirror.in alone, and the plugin is
   * not told the folder. Of the rest only asks.in counts then, with shaped and cut.
   */
  readonly to?: readonly MirrorTo[];
}

/** Each way on its own. */
export interface MirrorAsks {
  /** Before anything in the files comes to Tisty. */
  readonly in: boolean;
  /** Before anything goes to the files. */
  readonly out: boolean;
}

/**
 * How a document says what its file is like, when there is none yet: words the plugin picks, among
 * the values of one of its fields. Left out, and in what it does not say, a file ends its lines
 * with \n and has no byte order mark.
 */
export interface MirrorBorn {
  /** The field. */
  readonly field: string;
  /** The word for lines that end one by one as those of the document do. */
  readonly asIs?: string;
  /** The word for a file with a byte order mark. */
  readonly bom?: string;
  /** The word for lines that end with \r\n. */
  readonly crlf?: string;
  /** The word for a file whose last line ends with nothing. */
  readonly openEnd?: string;
}

/** A script the person approved, named in a piece. */
export interface MirrorCall {
  /**
   * A text the plugin picks. Wherever the piece has a value that is this text and nothing else, the
   * file gets the line that calls the script on that computer.
   */
  readonly instead: string;
  /** The script, as processes.keep named it. Only one of the plugin's own. */
  readonly script: string;
  /** Which of its lines. Left out, the only one of a script with no names for them. */
  readonly line?: string;
  /**
   * For what the line is written in a folder of Windows. Left out, sh. In any other folder it is
   * always sh.
   */
  readonly windows?: LineFor;
}

/** One thing a mirror keeps in step, or the mirror itself while it has none. */
export interface MirrorCard {
  /** Each file it is kept in. Without docs.read, each place once. */
  readonly ends: readonly MirrorEnd[];
  /** What can be done. */
  readonly may: readonly MirrorMay[];
  /** The name of the mirror. */
  readonly mirror: string;
  /**
   * What it keeps. Null when it is only outside, when the mirror has nothing to keep yet, and when
   * it chooses by what they say and the plugin has no docs.read. Those two have no ends either, but
   * for the places that wait for the person.
   */
  readonly of: Thing | null;
  /** Each pause that holds it, or a part of it. Empty when none does. */
  readonly paused: readonly MirrorPaused[];
  /** What reviews.open takes to show it, or null when nothing waits. */
  readonly review: string | null;
  /** How it stands and why, in the person's language. */
  readonly said: string;
  /** The worst of how its files stand. */
  readonly state: MirrorState;
  /** Which way it goes. */
  readonly way: MirrorWay;
}

/** One change of a mirror. */
export interface MirrorChange {
  /** What it does to it. */
  readonly does: MirrorDoes;
  /** What in Tisty, or null when it is not there yet. */
  readonly of: Thing | null;
  /** The file. Without docs.read only its place, as the name may say what is in the document. */
  readonly to: Thing;
}

/** Where a long file may be cut, so each piece is handed over whole. */
export type MirrorCut =
  /** At the end of any line. */
  | {
      /** Always true. */
      readonly lines: boolean;
      readonly separator?: never;
    }
  /** Where some words are, alone on a line. */
  | {
      /** The words. */
      readonly separator: string;
      readonly lines?: never;
    };

/** What a mirror does to one file or one thing. */
export type MirrorDoes =
  /** Makes it. */
  | "create"
  /** Changes what it says. */
  | "change"
  /** Takes it as it is, with nothing written. */
  | "adopt"
  /** Takes it away, with a copy kept. */
  | "remove"
  /** Leaves it for the person to decide. */
  | "wait";

/** One of the files a thing is kept in. */
export interface MirrorEnd {
  /** What else holds that piece, or null. */
  readonly against: PartAgainst | null;
  /**
   * When the file last changed, in UTC. Null when there is none, or when the plugin may not know.
   */
  readonly changedAt: string | null;
  /** The piece of it, or null when it is all of it. */
  readonly part: FilePart | null;
  /**
   * The other documents that go to the same file. Empty when it goes alone, and without docs.read.
   */
  readonly rivals: readonly Thing[];
  /** How it stands and why, in the person's language. */
  readonly said: string;
  /** How it stands. */
  readonly state: MirrorState;
  /**
   * The way that is stopped while the other goes on, as the person took back what it needs: a
   * permission, or what the plugin may do in that place. Null when none is.
   */
  readonly stopped: MirrorWay | null;
  /** The file. Without docs.read only its place, as the name may say what is in the document. */
  readonly to: Thing;
}

/**
 * What a mirror keeps in step. Several things, or all that meet a filter: what meets it later joins
 * by itself, and what no longer does leaves.
 */
export type MirrorFrom =
  /** These things. */
  | {
      /**
       * Documents and own data, together if need be; or one folder of Tisty, by itself; or places
       * given as folders, with files and folders in them, to bring what is there. Own data only
       * goes out: words as they are, anything else as JSON. Any other thing is refused, and so is a
       * version or an entry of one.
       */
      readonly things: readonly Thing[];
      readonly every?: never;
    }
  /** Whatever meets a filter. */
  | {
      /** The filter. One that looks at types, at tags or at what a header says needs docs.read. */
      readonly every: Filter;
      readonly things?: never;
    };

/** What can be done with something in a mirror. */
export type MirrorMay =
  /** Bring it up to date, with mirror.run. */
  | "run"
  /** Pause it or go on, with mirror.pause. */
  | "pause"
  /** Let the person decide, with reviews.open. */
  | "review"
  /** Ask where it goes here, with places.ask. */
  | "place"
  /** Ask for the yes it lacks here, with mirror.set and the same it was set with. */
  | "set"
  /** Undo it, with mirror.drop. */
  | "drop";

/** One pause, as mirror.pause takes it to let it go on. */
export interface MirrorPaused {
  /** Who said it. */
  readonly by: PausedBy;
  /** The thing alone that stands still, or null when it is all the mirror keeps. */
  readonly of: Thing | null;
  /** The place alone where it does, or null when it is in all of them. */
  readonly place: string | null;
}

/** What a round of the mirrors did. */
export interface MirrorRan {
  /** Waiting when something is left for the person to decide. */
  readonly answer: Outcome;
  /** What changed. */
  readonly changes: readonly MirrorChange[];
  /** Whether more changed than is told. */
  readonly more: boolean;
}

/** How something stands in a mirror. */
export type MirrorState =
  /** Both sides say the same. */
  | "in-step"
  /**
   * The person or the plugin paused it, or the person put it away or said that it does not go on
   * this computer.
   */
  | "paused"
  /** Tisty has yet to bring it up to date. */
  | "to-write"
  /**
   * The plugin may not know how it stands: it lacks docs.read, or both mirror.in and files.read for
   * that file. It is told this whatever is there, also when Tisty waits for the person.
   */
  | "unknown"
  /** It waits for the person's yes. */
  | "waiting"
  /**
   * It names a script the person has not approved on this computer, or that is no longer as they
   * did. It takes processes.keep.
   */
  | "unapproved"
  /** The file changed. */
  | "changed-outside"
  /** Both sides changed. */
  | "changed-both"
  /** The file is not there, or its folder lost all it had. */
  | "missing"
  /** One side was left with no words, and Tisty does not empty the other. */
  | "blank"
  /** Another document goes to the same file, so neither is written. */
  | "shared"
  /** Its document goes to another file now, or left the mirror, and this one stayed. */
  | "behind"
  /** Its place is not here now, as a disk that is away. */
  | "no-place"
  /** The person has yet to say where its place is on this computer, or to choose it again. */
  | "unplaced"
  /** It cannot be done. */
  | "cannot";

/** What of a document goes to its file. */
export type MirrorTakes =
  /** All of it, its header too. */
  | "whole"
  /** All but its header. */
  | "body"
  /** What its only block of code holds. */
  | "code"
  /** The body for a file of Markdown, and the code for any other. */
  | "by-extension";

/** Where a mirror keeps the files. */
export interface MirrorTo {
  /** The place, as places.list names it. */
  readonly place: string;
  /**
   * The approved scripts that the piece names, for a key or an item. Each computer writes its own
   * line and only the names go to the others. Where the person has not approved one, or it is no
   * longer as they did, the piece waits as unapproved and is not written; what was there stays. One
   * the person paused or stopped is still approved: its line stays, and calling it runs nothing. It
   * needs mirror.runnable and a place given for that, whatever the file is, and each change waits
   * for the person. Left out, it names none.
   */
  readonly calls?: readonly MirrorCall[];
  /**
   * Words that open every file, above those of the document, just as they are sent: the last line
   * needs its \n. They are taken off on the way back. They may not connect a program over MCP nor
   * have one run something: nothing in a header that runs one, and no !`command`.
   */
  readonly head?: string;
  /**
   * The piece of that file, when it is not all of it. Only outwards, and with no head. Each
   * document has an item of its own in a list, and any other piece is of one alone.
   */
  readonly part?: FilePart;
  /**
   * The file in it. It may name {title}, {id}, the parts the filter took and any field, as
   * {status}/{title}.md. A part takes no /, unless it is asked for as {name...}. A thing that does
   * not say that field, or says several things in it, waits. One that connects a program to an
   * agent over MCP, by its name or by what it says, is never kept, whatever the permission. Left
   * out, each keeps its name.
   */
  readonly path?: Inside;
  /** What of each document goes to the file. Left out, all of it. */
  readonly takes?: MirrorTakes;
  /**
   * What the fields of a thing say for it to go here. Several values are any of them. Left out, all
   * go. It needs docs.read.
   */
  readonly when?: Readonly<Record<string, string | number | boolean | readonly string[]>>;
}

/** Which way a mirror goes. */
export type MirrorWay =
  /** What is in Tisty goes to the files. It needs mirror.out. */
  | "out"
  /**
   * What is in the files comes to Tisty: nothing before the person says yes to the mirror, and with
   * asks.in nothing without their yes each time. It needs mirror.in.
   */
  | "in"
  /** Each side takes what changes in the other. It needs both. */
  | "both";

/** What came of asking for some mirrors. */
export interface MirrorsSet {
  /** How it ended. Done too when it only tried. */
  readonly answer: Outcome;
  /**
   * What changed, or what would. Without docs.read each is told once in each place, as wait,
   * whatever comes of it. With try, a file no mirror keeps yet is told only to who has files.read,
   * and more says that there are others.
   */
  readonly changes: readonly MirrorChange[];
  /** The names of the mirrors, in the order they were asked for. Empty when none is kept. */
  readonly mirrors: readonly string[];
  /** Whether more changes than are told. */
  readonly more: boolean;
}

/** What else holds a piece of a file. */
export type PartAgainst =
  /** It was there, and is not the mirror's. */
  | "foreign"
  /** It is there more than once. */
  | "repeated"
  /** Another one takes its place. */
  | "covered"
  /** It would take the place of another one. */
  | "covers";

/**
 * Which piece of a file. One of another format, as TOML or YAML, answers unfit to any of them, and
 * can only be kept whole.
 */
export type PartKind =
  /** What a key holds, in a JSON file. */
  | "key"
  /** One line, in a Markdown or a plain text file. */
  | "line"
  /** What goes under a heading, in a Markdown file. */
  | "section"
  /**
   * One item of a list, in a JSON file. Tisty knows its own, and never touches those of the person.
   */
  | "item";

/** Who said that something stands still. */
export type PausedBy =
  /** The person, and only they let it go on. */
  | "person"
  /** The plugin. */
  | "plugin";

/** What a piece is to be turned into. */
export type ShapeInto =
  /** What a file says, into Markdown. */
  | "markdown"
  /** What Tisty holds, into what the file says. */
  | "file";

/** What a piece turned into. */
export interface Shaped {
  /**
   * Each one, in order. Those with the same key are put together. Into a file, one alone, with no
   * key and no fields.
Empty when the piece has nothing to bring. A file with none in any piece
   * waits.
   */
  readonly items: readonly ShapedOne[];
}

/** One document a piece turns into. */
export interface ShapedOne {
  /** What its fields say, on top of those the text writes. */
  readonly fields: Readonly<Record<string, string | number | boolean | readonly string[]>>;
  /**
   * What tells it apart from the others of the same file, the same each time. Null when the file is
   * only one.
   */
  readonly key: string | null;
  /** What it says. */
  readonly text: string;
}
