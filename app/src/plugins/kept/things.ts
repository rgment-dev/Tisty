export const THINGS = ["task", "doc", "tag", "file", "history"] as const;

export interface Thing {
  readonly kind: (typeof THINGS)[number];
  readonly id: string;
  readonly inFolder?: boolean;
}

// What the window found for an id: the read Rust judges it by, how to open it and, for a task or a document, its link.
export interface Found {
  readonly read: readonly [method: string, id: string];
  open(): void;
  address?(): Promise<string>;
}
