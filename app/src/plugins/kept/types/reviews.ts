// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type { FieldsRead, MadeBy, Outcome, Thing } from "./shared";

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

/** One page of a list that can be read to its end. */
export interface ListOfReviewCard {
  /** What this page holds. */
  readonly items: readonly ReviewCard[];
  /**
   * What to send back as after for the page that follows, or null when this is the last. A call
   * that takes no after gives its whole list, and this is null. If one ever comes in pages, it will
   * be only for a plugin that asks for them.
   */
  readonly next: string | null;
}

/** One thing that waits for the person to decide. */
export interface ReviewCard {
  /** When it came, in UTC. For a clash, when the last of the two sides changed. */
  readonly at: string;
  /**
   * For a change, what it was proposed over, for history.compare to take: the document while it
   * still says that, or the version that said it. Null when that is not kept, when the plugin may
   * not read it, or for anything else.
   */
  readonly before: Thing | null;
  /** Who it comes from. */
  readonly by: MadeBy;
  /**
   * Which computer it was written on, or null when Tisty does not know, as for the file of a clash.
   */
  readonly computer: ReviewComputer | null;
  /**
   * What the document is or would be, as docs.list says it in kind. Null for one the plugin may not
   * read.
   */
  readonly docKind: string | null;
  /**
   * What docs.get would give as fields of the words that wait. Null when they have none, when it
   * was not asked for, when the plugin may not read those words, or when what waits is not a whole
   * document.
   */
  readonly fields: FieldsRead | null;
  /** What waits. */
  readonly kind: ReviewKind;
  /** Whether the plugin itself proposed it, so it may take it back. */
  readonly mine: boolean;
  /**
   * For a clash, the plugin's own mirror it waits in, by the name the plugin gave it. Null for the
   * others.
   */
  readonly mirror: string | null;
  /**
   * What the person should know before they decide, as that the document changed since. One line
   * each, in their language.
   */
  readonly notes: readonly string[];
  /** What it is about, or null when it is not there yet. */
  readonly of: Thing | null;
  /** For a clash, the place its file is in, by the name the plugin gave it. Null for the others. */
  readonly place: string | null;
  /** Names the words that wait, for reviews.open to show those very ones. */
  readonly print: string;
  /** Its name for the other calls. */
  readonly review: string;
  /** What it is, in the person's language. */
  readonly said: string;
  /**
   * What to look at with care in the words that wait: only what the change brings where before says
   * what there was, and otherwise all. In a document, what reaches the network or reads credentials
   * is looked for in its blocks of code alone. Empty when nothing was found, and null when Tisty
   * cannot tell the plugin, as when it may not read those words.
   */
  readonly signs: readonly ReviewSign[] | null;
  /** What it would be called, by the words that wait, or null when they give no title. */
  readonly title: string | null;
  /** Why, as who proposed it told the person, or null. */
  readonly why: string | null;
  /** What docs.get would give as wordsFields of the words that wait, or null. */
  readonly wordsFields: FieldsRead | null;
}

/** Which computer something was written on. */
export type ReviewComputer =
  /** The one the plugin runs on. */
  | "this"
  /** Another one of the person. */
  | "another";

/** What waits for the person. */
export type ReviewKind =
  /** Somebody proposes a change. */
  | "change"
  /** Somebody proposes something new. */
  | "new"
  /**
   * What is in Tisty and its file in a mirror of the plugin say something else, and the person
   * chooses.
   */
  | "clash";

/** What the window marks for the person to begin with. They decide. */
export type ReviewLeaning =
  /** Take what is proposed. */
  | "take"
  /** Leave it as it is in Tisty. */
  | "leave"
  /** Put both together. */
  | "merge";

/** How opening the window ended. */
export interface ReviewOpened {
  /** Done once it was opened, whatever they chose there. */
  readonly answer: Outcome;
  /**
   * The document made there, when it was a new one some plugin or agent proposed and this one may
   * read it.
   */
  readonly things: readonly Thing[];
}

/** How something the plugin proposed ended. */
export interface ReviewOutcome {
  /** Done when the person took it, declined when they left it, and waiting until they decide. */
  readonly answer: Outcome;
  /** The document made from it, when it proposed a new one and the plugin may read it. */
  readonly things: readonly Thing[];
}

/**
 * Something in the words that wait for the person to look at with care. It is no verdict, and a
 * word in a script may give one by mistake.
 */
export type ReviewSign =
  /** They hold a password or a key that Tisty knows as such. */
  | "secret"
  /** They run what they download. */
  | "fetched"
  /** Their code reaches the network. */
  | "network"
  /** Their code reads credentials. */
  | "credentials";
