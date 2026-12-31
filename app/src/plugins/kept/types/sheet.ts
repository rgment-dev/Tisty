// Written by scripts/plugin-kit.mjs from the contract of the plugin API: do not edit.
import type * as Before from "tisty-api";

export interface SheetChangedArgs extends Before.SheetChangedArgs {
  /**
   * The day of the entry the person would write now, in the page that takes it of a document
   * written by days, whatever its kind. docs.listEntries gives it with that date once it is
   * written. Left out in any other document or page.
   */
  readonly current?: string;
  /** The document it is a page of. Left out when it is of none the plugin reads. */
  readonly parent?: SheetParent;
}

/** The document a page is of. */
export interface SheetParent {
  /** The id of the document. */
  readonly id: string;
  /** Its title, or null when it has none. */
  readonly title: string | null;
}
