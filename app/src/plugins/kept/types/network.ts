// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { FileContent, Outcome, Thing } from "./shared";

export interface NetworkAskSiteArgs {
  /** What the plugin wants it for, on one line. The person reads it. */
  readonly why: string;
  /** The address to propose. Left out, the person writes it. */
  readonly address?: string;
}

export interface NetworkFetchArgs extends Before.NetworkFetchArgs {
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
   * The parts of a form to send in place of body, as a page sends one with files. Tisty says its
   * content-type.
   */
  readonly parts?: readonly SentPart[];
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

export interface Fetched extends Before.Fetched {
  /**
   * What it said, in the form asked for, and then body is empty. Null when no form was asked for,
   * or when the answer does not come in it, passes answerBytes, or passes the 8 MB that markdown,
   * events and data take: body tells then what it said.
   */
  readonly content: FileContent | null;
  /**
   * What to send back as after for the part that follows, within five minutes of the first, or null
   * when this is the last.
   */
  readonly next: string | null;
  /**
   * How many passwords or keys went covered in the files it sent. Tisty looks for none in a file
   * that is no text, so that one counts none.
   */
  readonly veiled: number;
}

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
