// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { NodeKind, NodeState } from "tisty-api";
import type { Filter, TaskFilter } from "./shared";

export interface LinksGetNetworkArgs extends Before.LinksGetNetworkArgs {
  /** Only the nodes that meet it, with the links between them. */
  readonly every?: NodeFilter;
}

export interface LinkCard extends Before.LinkCard {
  /**
   * All that ties it to something else, each with its name and its way. What Tisty only guesses is
   * not here.
   */
  readonly relations: readonly Relation[];
}

export interface LinkGroup extends Before.LinkGroup {
  /**
   * Whether Tisty keeps it for something of its own, so what is in it is not the person's everyday
   * notes.
   */
  readonly reserved: boolean;
}

export interface Network extends Omit<Before.Network, "groups"> {
  /** The folders and the lists the nodes are in. */
  readonly groups: readonly LinkGroup[];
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
