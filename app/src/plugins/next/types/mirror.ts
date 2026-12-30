// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { Inside, Outcome, Thing } from "./shared";

export interface MirrorDropArgs {
  /** The mirror, by its name. */
  readonly mirror: string;
  /**
   * One thing alone, with the files it left behind. The mirror stays, and that thing is paused in
   * each place it still goes to. Only with remove.
   */
  readonly of?: Thing;
  /** One of its places alone. The mirror stays, and is paused there. Only with remove. */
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
  /** One thing, or a folder for all in it. Left out, all. */
  readonly of?: Thing;
  /**
   * Whether to tell too the files of its places that no mirror keeps. It needs mirror.in and
   * files.read.
   */
  readonly unjoined?: boolean;
}

export interface MirrorPauseArgs {
  /** True to pause, false to go on. On this computer alone. */
  readonly paused: boolean;
  /** One mirror, by its name. Left out, all the plugin keeps. */
  readonly mirror?: string;
  /** One thing alone. Left out, all. */
  readonly of?: Thing;
  /** One of its places alone. Left out, all. */
  readonly place?: string;
}

export interface MirrorRunArgs {
  /** One mirror, by its name. Left out, all the plugin keeps. */
  readonly mirror?: string;
  /** One thing alone. Left out, all. */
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

/**
 * A piece of a file, when the rest of it is not the mirror's. A file of another format, as TOML or
 * YAML, answers unfit to it, and can only be kept whole.
 */
export interface FilePart {
  /**
   * Where it is: the path of the key or of the list, with dots, the heading, or what the line
   * starts with.
   */
  readonly at: string;
  /** Which piece. */
  readonly kind: PartKind;
}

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
   * The fields that tell which document goes before the others of its group. It leaves none out.
   */
  readonly head?: Readonly<Record<string, string | readonly string[]>>;
  /**
   * Any of these types, as the manifest that declares each names it, or diary, ideas and doc for
   * Tisty's own.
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
  /** In which way to ask the person every time. Left out, in none, but for what always waits. */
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
   * Whether the plugin turns the files into Markdown and back, with mirror.shape. Left out, Tisty
   * does.
   */
  readonly shaped?: boolean;
  /**
   * Where, one or several. Left out, what is not a document yet comes to Tisty as one, in the
   * folder the person chooses in the same question. That takes mirror.in alone, and the plugin is
   * not told the folder.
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

/** One thing a mirror keeps in step, or the mirror itself while it has none. */
export interface MirrorCard {
  /** Each file it is kept in. */
  readonly ends: readonly MirrorEnd[];
  /** What can be done. */
  readonly may: readonly MirrorMay[];
  /** The name of the mirror. */
  readonly mirror: string;
  /** Whether it is a file no mirror keeps that came since the last time they were asked for. */
  readonly new: boolean;
  /**
   * What it keeps. Null when it is only outside, and when the mirror has nothing to keep yet, which
   * has no ends either.
   */
  readonly of: Thing | null;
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
  /** The file. */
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
  /** The other documents that go to the same file. Empty when it goes alone. */
  readonly rivals: readonly Thing[];
  /** How it stands and why, in the person's language. */
  readonly said: string;
  /** How it stands. */
  readonly state: MirrorState;
  /** The file. */
  readonly to: Thing;
}

/**
 * What a mirror keeps in step. Several things, or all that meet a filter: what meets it later joins
 * by itself, and what no longer does leaves.
 */
export type MirrorFrom =
  /** These things. */
  | {
      /** Each document, folder, file, own data or conversation. A conversation only comes in. */
      readonly things: readonly Thing[];
      /** Whether they all go in one file, one after another. Only outwards. */
      readonly joined?: boolean;
      readonly every?: never;
    }
  /** Whatever meets a filter. */
  | {
      /** The filter. */
      readonly every: Filter;
      /** Whether they all go in one file, one after another. Only outwards. */
      readonly joined?: boolean;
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
  /** Undo it, with mirror.drop. */
  | "drop";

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
  /** The person paused it. */
  | "paused"
  /**
   * Tisty has not written it yet, or the plugin may not know: with neither mirror.in nor files.read
   * in that place, it is told this whatever the file says.
   */
  | "to-write"
  /** It waits for the person's yes. */
  | "waiting"
  /** The file changed. */
  | "changed-outside"
  /** Both sides changed. */
  | "changed-both"
  /** The file is not there. */
  | "missing"
  /** One side was left with no words, and Tisty does not empty the other. */
  | "blank"
  /** Another document goes to the same file, and the person has not chosen which. */
  | "shared"
  /** Its document goes to another file now, or left the mirror, and this one stayed. */
  | "behind"
  /** It is in the place and no mirror keeps it. */
  | "unjoined"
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
   * Words that open every file, above those of the document, just as they are sent: the last line
   * needs its \n. They are taken off on the way back.
   */
  readonly head?: string;
  /** The piece of that file, when it is not all of it. */
  readonly part?: FilePart;
  /**
   * The file in it. It may name {title}, {id}, the parts the filter took and any field, as
   * {status}/{title}.md. A part takes no /, unless it is asked for as {name...}. A thing that does
   * not say that field, or says several things in it, waits. Left out, each keeps its name.
   */
  readonly path?: Inside;
  /** What of each document goes to the file. Left out, all of it. */
  readonly takes?: MirrorTakes;
  /**
   * What the fields of a thing say for it to go here. Several values are any of them. Left out, all
   * go.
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
   * What changed, or what would. With try, a file no mirror keeps yet is told only to who has
   * files.read, and more says that there are others.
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

/** Which piece of a file. */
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

/** What a piece is to be turned into. */
export type ShapeInto =
  /** What a file says, into Markdown. */
  | "markdown"
  /** What Tisty holds, into what the file says. */
  | "file";

/** What a piece turned into. */
export interface Shaped {
  /** Each one, in order. Those with the same key are put together. Into a file, one alone. */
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
