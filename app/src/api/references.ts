import { invoke } from "@tauri-apps/api/core";

export const REF_KINDS = [
  "pr",
  "issue",
  "discussion",
  "ticket",
  "commit",
  "branch",
  "worktree",
  "session",
  "run",
  "release",
  "design",
  "page",
  "web",
  "doc",
  "task",
  "file",
  "other",
] as const;

export type RefKind = (typeof REF_KINDS)[number];

export interface Reference {
  id: string;
  /** Kept on the task, or only written in its words, where it is taken off. */
  from: "reference" | "link";
  step?: string;
  kind: RefKind;
  target?: string;
  title?: string;
  repo?: string;
  branch?: string;
  commit?: string;
  agent?: string;
  session?: string;
  elsewhere?: string;
  resume?: { line: string; in_its_folder: boolean };
  gone?: boolean;
  away?: boolean;
  bytes?: number;
}

export interface PartReferences {
  part: string;
  kinds: Partial<Record<RefKind, number>>;
}

export interface References {
  own: Reference[];
  /** How many of each kind every part holds. */
  parts: PartReferences[];
  /** How each agent is called, by its id. */
  agents: Record<string, string>;
}

export interface TypedReference {
  text: string;
  kind?: RefKind;
  title?: string;
  agent?: string;
}

export interface ReadReference {
  kind: RefKind;
  title?: string;
  agent?: string;
  refused?: string;
}

export interface KeptReference {
  /** Its address had a key: whether it was taken out, or it is still in what was saved. */
  key?: "cut" | "left";
  raised?: boolean;
}

export const taskReferences = (id: string): Promise<References> =>
  invoke("task_references", { id });

/** What it would be if it were added, or the code of why not; nothing is written. */
export const taskReferenceRead = (
  id: string,
  step: string | undefined,
  typed: TypedReference,
): Promise<ReadReference> => invoke("task_reference_read", { id, step, typed });

export const taskReferencePut = (
  id: string,
  step: string | undefined,
  typed: TypedReference,
): Promise<KeptReference> => invoke("task_reference_put", { id, step, typed });

/** Words left empty stay as they were; an empty title takes it off. */
export const taskReferenceChange = (
  id: string,
  reference: string,
  typed: TypedReference,
): Promise<KeptReference> => invoke("task_reference_change", { id, reference, typed });

export const taskReferenceMove = (
  id: string,
  reference: string,
  to: string,
  step?: string,
): Promise<void> => invoke("task_reference_move", { id, reference, to, step });

export const taskReferenceRemove = (id: string, reference: string): Promise<void> =>
  invoke("task_reference_remove", { id, reference });
