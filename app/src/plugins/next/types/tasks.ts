// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";
import type { Priority } from "tisty-api";
import type { TaskFilter } from "./shared";

export interface TasksCloseArgs {
  /** The id of the task, as tasks.list gives it. */
  readonly id: string;
  /** Whether to open it again instead. Left out, it is closed as done. */
  readonly reopen?: boolean;
}

export interface TasksCreateArgs extends Before.TasksCreateArgs {
  /** How much it asks of the person. Left out, it has none. */
  readonly priority?: Priority;
  /**
   * When it is to ring, up to 10, each with its hour, in the person's own time. It needs
   * notices.show too.
   */
  readonly reminders?: readonly string[];
  /** Its tags, without #. */
  readonly tags?: readonly string[];
}

export interface TasksListArgs extends Before.TasksListArgs {
  /** Only those that meet it. It may say the status in place of status, never both. */
  readonly every?: TaskFilter;
}

export interface TasksSearchArgs extends Before.TasksSearchArgs {
  /** Only those that meet it. */
  readonly every?: TaskFilter;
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

export interface ListOfTaskRecord extends Omit<Before.ListOfTaskRecord, "items"> {
  /** What this page holds. */
  readonly items: readonly TaskRecord[];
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

export interface TaskRead extends Before.TaskRead {
  /**
   * What helps to understand it: pages, tickets, commits, and the tasks and documents the plugin
   * reads. A session of an assistant, a folder or a file of a computer and an address with a key in
   * it are never told.
   */
  readonly references: readonly TaskReference[];
  /** When it is to ring, soonest first, each written as day is. */
  readonly reminders: readonly string[];
}

export interface TaskRecord extends Before.TaskRecord {
  /** What it is, in a word: pr, issue or pending today, and others later. */
  readonly type: string;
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
