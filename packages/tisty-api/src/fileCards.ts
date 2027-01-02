// Written by scripts/plugin-kit.mjs from what crates/tisty-plugin/src/calls declares: do not edit.
import type { Body, Filter, Inside, Outcome, Thing } from "./shapes";

/** The form network.fetch gives an answer in. */
export type AnswerForm =
  /** Its words as they are, however many: a long one comes in parts. */
  | "text"
  /** Its bytes, as of an image or any other file. */
  | "bytes"
  /**
   * Its words as Markdown, also from a page of HTML, when they are up to 8 MB: a long one comes in
   * parts.
   */
  | "markdown"
  /** What a calendar of up to 8 MB holds. */
  | "events"
  /**
   * Its values, from JSON, JSONL, TOML and XML of up to 8 MB: a tag of XML comes with its
   * attributes and what is inside.
   */
  | "data";

/** A piece of a file that is set aside on this computer. */
export interface AsideCard {
  /** What files.putBack takes to give it back. */
  readonly aside: string;
  /** When it was set aside, in UTC. */
  readonly asideAt: string;
  /** When it was set aside, in the person's language. */
  readonly asideSaid: string;
  /** The file it came from. */
  readonly of: Thing;
  /** Where it was looked for. */
  readonly part: AsidePart;
  /**
   * What it says, with its passwords and keys covered, or null when the plugin may not read that
   * place.
   */
  readonly says: string | null;
}

/** Which piece of a file can be set aside. */
export type AsideKind =
  /** One line of a text. */
  | "line"
  /** One item of a list in a JSON file. */
  | "item";

/** Where the piece is looked for. */
export interface AsidePart {
  /** Where it is: the path of the list, with dots, or what the line starts with. */
  readonly at: string;
  /** Which piece. */
  readonly kind: AsideKind;
}

/** What a server answered. */
export interface Fetched {
  /** What it said, as text. */
  readonly body: Body;
  /**
   * What it said, in the form asked for, and then body is empty. Null when no form was asked for,
   * or when the answer does not come in it, passes answerBytes, or passes the 8 MB that markdown,
   * events and data take: body tells then what it said.
   */
  readonly content: FileContent | null;
  /** Of its headers, only content-type, etag, last-modified, link, location and retry-after. */
  readonly headers: Readonly<Record<string, string>>;
  /**
   * What to send back as after for the part that follows, within five minutes of the first, or null
   * when this is the last.
   */
  readonly next: string | null;
  /**
   * The status it gave. One that says something went wrong there is an answer too, not an error.
   */
  readonly status: number;
  /**
   * How many passwords or keys went covered in the files it sent. Tisty looks for none in a file
   * that is no text, so that one counts none.
   */
  readonly veiled: number;
}

/** What came of keeping a file inside Tisty. */
export interface FileAdded {
  /** How it ended. */
  readonly answer: Outcome;
  /** The Markdown that shows it in a document, or null when it was not kept. */
  readonly cite: string | null;
  /**
   * The file, to name it in the other calls. What the plugin brought it may see with files.attached
   * though nothing uses it yet.
   */
  readonly things: readonly Thing[];
}

/** One file. */
export interface FileCard {
  /** How many bytes it holds. */
  readonly bytes: number;
  /** When it last changed, in UTC, or null when nothing on this computer tells. */
  readonly changedAt: string | null;
  /** When it last changed, in the person's language, or null. */
  readonly changedSaid: string | null;
  /** Its type, as image/png. */
  readonly media: string;
  /** Its type in the person's language. */
  readonly mediaSaid: string;
  /** What it is called, with its ending. */
  readonly name: string;
  /** The file, to name it in the other calls. */
  readonly of: Thing;
  /** Its size in the person's language. */
  readonly sizeSaid: string;
}

/** What a file holds, in the form that was asked for. */
export type FileContent =
  /** Its words as they are. */
  | {
      readonly form: "text";
      /** The words. */
      readonly text: string;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** Its bytes. */
  | {
      /** The bytes, in base64. */
      readonly bytes: string;
      readonly form: "bytes";
      readonly text?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** A small image of it. */
  | {
      /** The image, in base64. */
      readonly bytes: string;
      readonly form: "preview";
      /** How tall it is, in pixels. */
      readonly height: number;
      /** Its type, as image/png. */
      readonly media: string;
      /** How wide it is, in pixels: 640 at most, as its height. */
      readonly width: number;
      readonly text?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** Its words as Markdown. */
  | {
      readonly form: "markdown";
      /** The Markdown. */
      readonly text: string;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** Its rows. */
  | {
      readonly form: "table";
      /** Each row, with the words of each cell. The first one names them when the file does. */
      readonly rows: readonly (readonly string[])[];
      readonly text?: never;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly items?: never;
      readonly value?: never;
    }
  /** What a calendar holds. */
  | {
      readonly form: "events";
      /**
       * Each event. One that repeats comes once for each day it falls on, from a year ago to a year
       * from now, and one whose repeat Tisty does not follow comes on its first day alone.
       */
      readonly items: readonly FileEvent[];
      readonly text?: never;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly value?: never;
    }
  /** Its values. */
  | {
      readonly form: "data";
      /** The value, as JSON would write it. */
      readonly value: unknown;
      readonly text?: never;
      readonly bytes?: never;
      readonly height?: never;
      readonly media?: never;
      readonly width?: never;
      readonly rows?: never;
      readonly items?: never;
    };

/** One event of a calendar. */
export interface FileEvent {
  /** The last day it takes, or the hour it ends, told the same way, or null. */
  readonly endsAt: string | null;
  /** What the calendar calls it, the same each time it is read. */
  readonly id: string;
  /** Where it is, or null. */
  readonly location: string | null;
  /** When it starts, as 2026-12-21 for a whole day or 2026-12-21T09:30 in the person's own time. */
  readonly startsAt: string;
  /** What else it says, or null. */
  readonly text: string | null;
  /** What it is. */
  readonly title: string;
}

/**
 * The form a file is given in. Tisty turns it into that form, so no plugin has to know the format.
 */
export type FileForm =
  /** Its words as they are. */
  | "text"
  /** Its bytes. */
  | "bytes"
  /** A small image of it. An SVG has none and is refused as unfit: it is read as text. */
  | "preview"
  /** Its words as Markdown, also from a docx and from HTML. */
  | "markdown"
  /** Its rows, from CSV and the like. */
  | "table"
  /** What a calendar holds, from an ics. */
  | "events"
  /**
   * Its values, from JSON, JSONL, TOML and XML: a tag of XML comes with its attributes and what is
   * inside.
   */
  | "data";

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

/** A file, read. */
export interface FileRead {
  /** What it holds. */
  readonly content: FileContent;
  /** What to send back as after for the part that follows, or null when this is the last. */
  readonly next: string | null;
  /** The file. */
  readonly of: Thing;
  /** Names what it holds, whichever the form. */
  readonly print: string;
  /** Whether Tisty could not look for passwords or keys in it, because it is no text. */
  readonly unchecked: boolean;
  /** How many passwords or keys are covered in it. */
  readonly veiled: number;
}

/** What came of setting a piece aside. */
export interface FileSetAside {
  /** How it ended. */
  readonly answer: Outcome;
  /** What files.putBack takes to give it back, or null when they said no. */
  readonly aside: string | null;
}

/** How a program of Windows is given a line to run. */
export type LineFor =
  /** For cmd. */
  | "cmd"
  /** For PowerShell. */
  | "powershell"
  /** For a shell as those of Linux, as bash. */
  | "sh";

/** One half of the line that calls a script, for a program that is started with no shell. */
export type LineHalf =
  /** The program to start, as a text. */
  | "program"
  /** What to start it with, as a list of texts. */
  | "args";

/** One page of a list that can be read to its end. */
export interface ListOfAsideCard {
  /** What this page holds. */
  readonly items: readonly AsideCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One page of a list that can be read to its end. */
export interface ListOfFileCard {
  /** What this page holds. */
  readonly items: readonly FileCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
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

/** One page of a list that can be read to its end. */
export interface ListOfPlaceCard {
  /** What this page holds. */
  readonly items: readonly PlaceCard[];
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
   * A text the plugin picks. Wherever the piece has a value that is this text, the file gets the
   * line that calls the script on that computer.
   */
  readonly instead: string;
  /** The script, as processes.keep named it. Only one of the plugin's own. */
  readonly script: string;
  /**
   * Which half of the line goes there, for a file that keeps the program and its arguments apart.
   * It goes with neither windows nor within. Left out, the whole line as one text.
   */
  readonly gives?: LineHalf;
  /** Which of its lines. Left out, the only one of a script with no names for them. */
  readonly line?: string;
  /**
   * For what the line is written in a folder of Windows. Left out, sh. In any other folder it is
   * always sh.
   */
  readonly windows?: LineFor;
  /**
   * Whether the text may have more around it in its value, as in {line} || true. With words around
   * it, a PowerShell line does not end the shell, which by itself gives 1 for any code but 0: to
   * give the script's own, end the value with ; exit $LASTEXITCODE. Left out, the value is that
   * text and nothing else.
   */
  readonly within?: boolean;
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
   * The way it goes with the person's yes, or null when it lacks anything else, when they have to
   * choose a side, and when the plugin may not know.
   */
  readonly asks: MirrorWay | null;
  /**
   * When the file last changed, in UTC. Null when there is none, or when the plugin may not know.
   */
  readonly changedAt: string | null;
  /** The piece of it, or null when it is all of it. */
  readonly part: FilePart | null;
  /**
   * What waits for the person in this file, for reviews.open, or null. One about a password or a
   * key has none, as it is answered in Tisty alone.
   */
  readonly review: string | null;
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
  /** Why it stands so. */
  readonly why: MirrorWhy;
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

/**
 * Why something stands as it does in a mirror. A later Tisty may tell others: one a plugin does not
 * know goes by its state.
 */
export type MirrorWhy =
  /** Both sides say the same. */
  | "in-step"
  /** Tisty has yet to bring it up to date. */
  | "to-write"
  /** Its document is on another computer of the person and has yet to arrive. */
  | "arriving"
  /** The person paused it on this computer. */
  | "paused"
  /** The plugin paused it on this computer. */
  | "paused-by-it"
  /** Its document is archived. */
  | "archived"
  /** The person said that it does not go on this computer. */
  | "not-here"
  /** The plugin lacks docs.read. */
  | "no-docs"
  /** The plugin lacks both mirror.in and files.read for that file. */
  | "no-files"
  /** The plugin is off on this computer. */
  | "off"
  /** Some of its words are not the person's own. */
  | "others"
  /** It was changed on another computer of the person. */
  | "elsewhere"
  /** It has not gone out yet. */
  | "first"
  /** The person is asked each time. */
  | "asks"
  /** The file has the name of an earlier document, and would be a new one. */
  | "alike"
  /** Another program would run part of it as it reads it. */
  | "runs"
  /** It holds a password or a key. */
  | "keys"
  /** The file already has covered keys. */
  | "marked"
  /** The file holds a key that cannot be covered whole. */
  | "showing"
  /** The mirror lacks the person's yes on this computer. */
  | "unagreed"
  /** It names a script that is not approved on this computer. */
  | "unapproved"
  /** It changed in Tisty, and the mirror only brings what is in the file. */
  | "only-back"
  /** It changed in Tisty, and the plugin may not write in that place. */
  | "not-out"
  /** The file changed, and the plugin may not bring it. */
  | "not-back"
  /** The file changed, and the mirror only writes it. */
  | "outside"
  /** The file went back to something it said before. */
  | "older"
  /** The file was already there with other words. */
  | "stranger"
  /** That piece of the file was already there with other words. */
  | "stranger-piece"
  /** Both sides changed. */
  | "both"
  /** The file is not there any more. */
  | "gone"
  /** Its folder is there and lost all it had. */
  | "emptied"
  /** One side was left with no words. */
  | "blank"
  /** Another document goes to the same file. */
  | "two"
  /** Its document does not go to this file any more. */
  | "behind"
  /** Its folder is not here now. */
  | "no-place"
  /** The file is in the cloud and is not downloaded here. */
  | "away"
  /** The person has yet to choose its folder on this computer. */
  | "unplaced"
  /** Its folder leads somewhere else now, and the person has to choose it again. */
  | "moved"
  /** The system does not let Tisty into its folder. */
  | "shut"
  /** It holds a password or a key, and stays as it is. */
  | "secret"
  /** Its document has a covered key, whose mark would replace the real one. */
  | "covered"
  /** Its title or its fields make no name for a file. */
  | "astray"
  /** The same thing is in the file more than once. */
  | "repeated"
  /** It connects another program to a service. */
  | "connects"
  /** Tisty does not let it be kept in that file. */
  | "barred"
  /** It cannot be kept in that file for another reason. */
  | "cannot";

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

/** A place outside Tisty the person chose for the plugin. */
export interface PlaceCard {
  /** The Linux distribution it is in, or null. */
  readonly distro: string | null;
  /** Whether it is files or a folder. */
  readonly kind: PlaceKind;
  /** Whether it is for this time alone. */
  readonly once: boolean;
  /** Its name for the other calls. Never where it is. */
  readonly place: string;
  /** How it stands on this computer. */
  readonly state: PlaceState;
  /** The name the plugin suggested it by, or null when the person looked for it. */
  readonly suggested: string | null;
  /** What the person sees it called: of a file, its name with its ending. */
  readonly title: string;
  /** What the person lets the plugin do there. */
  readonly uses: readonly PlaceUse[];
}

/** Whether the person picks files or a folder. */
export type PlaceKind =
  /** Files, each by itself. */
  | "files"
  /** A folder, with all that is in it, what comes later too. */
  | "folder";

/** How a place stands on this computer. */
export type PlaceState =
  /** It is there. */
  | "ready"
  /** It was chosen, and it is not there now. */
  | "missing"
  /** Where it goes on this computer is not known, as when its Linux distribution is gone. */
  | "unset"
  /** The system does not let Tisty in. */
  | "barred"
  /**
   * What it was suggested by leads somewhere else now. It is read as before, and nothing is written
   * there until the person chooses again.
   */
  | "moved"
  /** It is in a Linux distribution that is not running. Tisty does not start it. */
  | "stopped";

/** What a plugin does in a place. */
export type PlaceUse =
  /** Reads what is there. It needs files.read, or files.pick when it is files for once. */
  | "read"
  /** Brings what is there into Tisty. It needs mirror.in. */
  | "in"
  /** Writes there. It needs mirror.out. */
  | "out"
  /** Writes there texts that another program reads and obeys. It needs mirror.obeyed. */
  | "obeyed"
  /** Writes there what another program runs, and its settings. It needs mirror.runnable. */
  | "runnable";

/** What the person chose. */
export interface PlacesChosen {
  /** How it ended. */
  readonly answer: Outcome;
  /** What they chose. Empty when they said no. */
  readonly items: readonly PlaceCard[];
}

/** A header that servers read a key from. In any other, one could tell it back. */
export type SecretHeader =
  | "authorization"
  | "api-key"
  | "dd-api-key"
  | "ocp-apim-subscription-key"
  | "private-token"
  | "x-access-token"
  | "x-api-key"
  | "x-auth-token"
  | "x-figma-token"
  | "x-goog-api-key"
  | "x-rapidapi-key"
  | "x-redmine-api-key"
  | "x-shopify-access-token"
  | "x-subscription-token"
  | "x-vault-token"
  | "xi-api-key";

/**
 * How Tisty sends a secret the person saved, in a header of its own. The plugin names it and never
 * sees it.
 */
export type SecretSent =
  /** In authorization, after the word Bearer. */
  | {
      readonly as: "bearer";
      /** The id of a secret in the manifest's settings. */
      readonly setting: string;
      readonly user?: never;
      readonly name?: never;
    }
  /** In authorization, as the password of a user, after the word Basic. */
  | {
      readonly as: "basic";
      /** The id of a secret in the manifest's settings. */
      readonly setting: string;
      /** Whose password it is, with no colon in it. */
      readonly user: string;
      readonly name?: never;
    }
  /** As the whole of a header. */
  | {
      readonly as: "header";
      readonly name: SecretHeader;
      /** The id of a secret in the manifest's settings. */
      readonly setting: string;
      readonly user?: never;
    };

/** One part of a form, with one of text, bytes and file. */
export interface SentPart {
  /** What the server calls the part. */
  readonly name: string;
  /** What it holds, in base64. */
  readonly bytes?: string;
  /** The file it holds, as files.list names it. */
  readonly file?: Thing;
  /**
   * What the file is called, with its ending, which also tells its type. Left out, one of file
   * keeps its own name, and text or bytes go as no file.
   */
  readonly fileName?: string;
  /** What it says, up to 500 KB of text. */
  readonly text?: string;
}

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

/** The account the person signed in to. */
export interface SignedIn {
  /** Its name for network.fetch, which puts the key by itself, or null when they said no. */
  readonly account: string | null;
  /** How it ended. */
  readonly answer: Outcome;
}

/** The site the person gave. */
export interface SiteGiven {
  /**
   * The address, for network.fetch, or null when they said no. Every page of its site is given with
   * it, on that very port.
   */
  readonly address: string | null;
  /** How it ended. */
  readonly answer: Outcome;
  /** Whether it is this computer or the person's own network. */
  readonly local: boolean;
}

/** A place a plugin suggests. */
export interface Suggest {
  /**
   * Where it is: {home}/notes, {env:NOTES_HOME|{home}/notes} for a folder a variable may move, or
   * {home}/notes-* for each whose name starts so.
   */
  readonly at: string;
  /**
   * What the plugin calls it: lowercase letters, digits and hyphens. It names the place on every
   * computer.
   */
  readonly place: string;
  /**
   * What the person sees it called, such as Notes, always with where it is. It takes no slashes.
   * Left out, or with a * in at, the name of its folder.
   */
  readonly title?: string;
}

/** What a request does. */
export type Verb = "GET" | "HEAD" | "POST" | "PUT" | "PATCH" | "DELETE";
